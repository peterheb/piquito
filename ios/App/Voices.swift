import AVFoundation
import Foundation
import UIKit

/// Speakers recognized across recordings (PKT-48), as the desktop's window
/// has them (ui/app.js, voices; src-tauri/src/voices.rs is the store, the
/// same on every platform). A speaker named by hand is a saved person; the
/// speakers of a new transcript are heard once it is kept (hear), and one
/// who is a saved person has that name, marked as recognized until it is
/// given by hand. No question is asked first: it is on, and Saved speakers'
/// switch turns it off. Nothing here leaves the device.
///
/// The store's reads and writes run on Speakers.keeper, in order with the
/// recent list's writes of a transcript's speakers.
@MainActor @Observable
final class Voices {
    static let shared = Voices()

    /// The transcript whose speakers are being heard (hear): its clips
    /// embedded and matched with the saved people, seconds after the
    /// transcript is shown, during which a rename waits its turn on the
    /// keeper. The screen says so ("the app just appears
    /// hung"). "" for none.
    var hearing = ""
    /// And the saved voices made ready for a new embedder first, once.
    var updating = false

    /// One voice of a person's (voices.rs, ListedVoice): whether its clip is
    /// there to play, and the file it was saved from, while that transcript
    /// is on the recent list.
    struct Voice: Decodable, Identifiable, Equatable {
        let id: String
        let audio: Bool
        let file: String
    }

    /// A saved person (voices.rs, Listed): the transcripts on the recent
    /// list they speak in, and their voices, the one saved first first.
    struct Person: Decodable, Identifiable, Equatable {
        let id: String
        let name: String
        let transcripts: Int
        let voices: [Voice]
    }

    /// Saved speakers as the core lists them (ios.rs, pkapp_voices).
    struct Listed: Decodable {
        /// whether this build recognizes speakers at all
        let offered: Bool
        let on: Bool
        let people: [Person]
    }

    /// A transcript's names as the voices changed them (voices.rs, Renamed):
    /// the whole list, and the speakers whose names were recognized.
    struct Renamed: Decodable {
        let recent: String
        let names: [String]
        let proposed: [Int]
    }

    private(set) var offered = false
    private(set) var on = true
    private(set) var people: [Person] = []
    /// Of the transcript on the screen: the speakers whose names were
    /// recognized, not given by hand, and those with a clip to play.
    private(set) var proposed: [Int] = []
    private(set) var heard: [Int] = []
    /// The line that says what the mark means was answered, Got it, once.
    private(set) var seen = UserDefaults.standard.bool(forKey: "recognizedSeen")
    /// Saved speakers is up (Root).
    var showing = false

    private init() {}

    /// Whether speaker n's name is a recognized one.
    func recognized(_ n: Int) -> Bool { proposed.contains(n) }

    /// Whether any speaker of present has a recognized name.
    func marks(_ present: [Int]) -> Bool { present.contains { proposed.contains($0) } }

    func gotIt() {
        seen = true
        UserDefaults.standard.set(true, forKey: "recognizedSeen")
    }

    /// The people, read again: at launch, when Saved speakers or a speaker's
    /// card opens, and after a change.
    func refresh() {
        Speakers.keeper.async {
            guard let l = try? Core.voices() else { return }
            Task { @MainActor in self.took(l) }
        }
    }

    private func took(_ l: Listed) {
        offered = l.offered
        on = l.on
        people = l.people
    }

    /// The transcript on the screen let go.
    func reset() {
        proposed = []
        heard = []
    }

    /// Transcript id on the screen again: which of its names were
    /// recognized, and whose clips there are to play; two of its speakers
    /// recognized as one person are joined, as they are when the names come.
    func opened(_ id: String) {
        guard !id.isEmpty else { return }
        Speakers.keeper.async {
            let h = Core.heard(id)
            Task { @MainActor in
                guard Transcriber.shared.id == id else { return }
                self.proposed = h.proposed
                self.heard = h.speakers
                Speakers.shared.joinRecognized(h.proposed)
            }
        }
    }

    /// Transcript id's speakers heard, once it is kept: its clips embedded
    /// and kept, which takes seconds, and each speaker recognized. The names
    /// come to the screen if it is still there. iOS is asked for the time to
    /// finish if the person leaves: the clips wait in memory, and are gone
    /// with the app.
    func hear(_ id: String) {
        guard !id.isEmpty else { return }
        let time = BackgroundTime("speakers " + id)
        hearing = id
        updating = false
        Speakers.keeper.async {
            let began = Date()
            if Core.voicesUpdating() {
                Task { @MainActor in if self.hearing == id { self.updating = true } }
            }
            var named: Renamed?
            do {
                named = try Core.hear(id)
            } catch {
                trace("hearing the speakers of \(id): \(error.localizedDescription)")
            }
            let h = Core.heard(id)
            let l = try? Core.voices()
            trace(
                String(
                    format: "speakers: heard %d, recognized %d, %.1f s", h.speakers.count,
                    named?.proposed.count ?? 0, Date().timeIntervalSince(began)))
            Task { @MainActor in
                time.end()
                if self.hearing == id { self.hearing = "" }
                if let l { self.took(l) }
                guard Transcriber.shared.id == id else { return }
                self.heard = h.speakers
                if let named { self.apply([named]) }
            }
        }
    }

    /// The names a change to the saved speakers gave the transcript on the
    /// screen (the desktop's "voices" event): shown, and two speakers
    /// recognized as one person joined.
    func apply(_ changed: [Renamed]) {
        let t = Transcriber.shared
        guard !t.id.isEmpty, t.transcript != nil,
            let r = changed.last(where: { $0.recent == t.id })
        else { return }
        t.respeak(t.segments, names: r.names, stretches: t.stretches)
        proposed = r.proposed
        Speakers.shared.joinRecognized(r.proposed)
    }

    /// Speaker n named by hand: the name is theirs now, not a recognized one.
    func named(_ n: Int) { proposed.removeAll { $0 == n } }

    /// A change to the store, off the main thread, then the people again
    /// and the screen's transcript with what it changed; failed hears why it
    /// could not.
    private func change(
        _ work: @escaping @Sendable () throws -> [Renamed],
        failed: @escaping @MainActor (String) -> Void = { _ in }
    ) {
        Speakers.keeper.async {
            do {
                let changed = try work()
                let l = try? Core.voices()
                Task { @MainActor in
                    if let l { self.took(l) }
                    self.apply(changed)
                }
            } catch {
                trace("saved speakers: \(error.localizedDescription)")
                let why = error.localizedDescription
                Task { @MainActor in failed(why) }
            }
        }
    }

    /// Recognizing turned on or off: off, no new transcript's speakers are
    /// heard or recognized, and the names and the people stay as they are;
    /// on again, the speakers heard before are recognized.
    func set(_ value: Bool) {
        on = value
        change { try Core.voicesOn(value) }
    }

    /// A person renamed; to another person's name, the two are one, with
    /// the voices of both.
    func rename(_ person: Person, _ name: String) {
        let name = name.trimmingCharacters(in: .whitespaces)
        guard !name.isEmpty, name != person.name else { return }
        change { try Core.voiceRename(person.id, name) }
    }

    func forget(_ person: Person) {
        Clips.shared.stop()
        change { try Core.voiceForget(person.id) }
    }

    /// One voice of a person's several let go: it was someone else's.
    func remove(_ voice: Voice, of person: Person) {
        Clips.shared.stop()
        change {
            try Core.voiceRemove(person.id, voice.id)
            return []
        }
    }

    /// Every saved voice forgotten, and each transcript's clips; the names
    /// stay in the transcripts, as text.
    func forgetAll() {
        Clips.shared.stop()
        let id = Transcriber.shared.id
        change {
            try Core.voicesDeleteAll()
            return []
        }
        if !id.isEmpty { opened(id) }
    }

    /// Names like the one being typed, for a name field (app.js, namesLike):
    /// those that begin with it, then those with a later word that does; a
    /// few, and none before a letter is typed, so that a field is a field
    /// and not a list.
    nonisolated static func like(_ typed: String, _ names: [String], most: Int = 4) -> [String] {
        let q = typed.trimmingCharacters(in: .whitespaces).lowercased()
        if q.isEmpty { return [] }
        var begins: [String] = []
        var word: [String] = []
        for name in names {
            let k = name.lowercased()
            if k == q { continue }
            if k.hasPrefix(q) {
                begins.append(name)
            } else if k.split(whereSeparator: \.isWhitespace).contains(where: { $0.hasPrefix(q) }) {
                word.append(name)
            }
        }
        return Array((begins + word).prefix(most))
    }

    /// The saved person called name, other than person: renaming person to
    /// it makes the two one.
    func other(_ name: String, than person: Person) -> Person? {
        let v = name.trimmingCharacters(in: .whitespaces)
        return people.first {
            $0.id != person.id && $0.name.caseInsensitiveCompare(v) == .orderedSame
        }
    }
}

/// A speaker's clip playing: a saved voice's, or a speaker's of the
/// transcript on the screen as they were heard in it (a few seconds, WAV),
/// one at a time, the recording's own player paused for it.
@MainActor @Observable
final class Clips: NSObject, AVAudioPlayerDelegate {
    static let shared = Clips()

    /// what plays, by its key ("voice 12", "heard 3"); nil while none does
    private(set) var playing: String?
    private var player: AVAudioPlayer?

    /// key's clip played, or stopped where it is the one playing; url reads
    /// where it is, off the main thread.
    func toggle(_ key: String, _ url: @escaping @Sendable () throws -> URL) {
        if playing == key {
            stop()
            return
        }
        stop()
        playing = key
        Speakers.keeper.async {
            let at = try? url()
            Task { @MainActor in
                guard self.playing == key else { return }
                guard let at, let p = try? AVAudioPlayer(contentsOf: at) else {
                    self.playing = nil
                    return
                }
                Player.shared.pause()
                try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .spokenAudio)
                try? AVAudioSession.sharedInstance().setActive(true)
                p.delegate = self
                self.player = p
                if !p.play() { self.stop() }
            }
        }
    }

    func stop() {
        player?.stop()
        player = nil
        playing = nil
    }

    nonisolated func audioPlayerDidFinishPlaying(_ player: AVAudioPlayer, successfully: Bool) {
        Task { @MainActor in self.stop() }
    }
}
