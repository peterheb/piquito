import Foundation
import PiquitoCore

/// A transcript on the recent list as the core keeps it (recent.rs, Item).
struct RecentItem: Codable, Identifiable, Hashable {
    let id: String
    /// the file transcribed, as it was found then
    let path: String
    let name: String
    let duration: Double
    /// when it finished, in seconds since 1970
    let finished: UInt64
    /// seconds it took, reading the audio included
    let took: Double
    var transcribed: Double = 0
    let model: String
    var fps: Double = 0
    /// the file as it was transcribed: its size and last change, 0 where not known
    var size: UInt64 = 0
    var modified: UInt64 = 0
}

/// A passage of a transcript a model heard again (recent.rs, Passage).
struct Passage: Decodable, Hashable {
    let start: Double
    let end: Double
    let model: String
}

/// An earlier version of a transcript, as the list gives it to choose
/// among (recent.rs, Shown): its model, the style it was asked ("clean",
/// "verbatim", nil for its model's own), when it was made, and the passages
/// another model heard again in it.
struct Earlier: Decodable, Hashable {
    let model: String
    var style: String?
    let finished: UInt64
    var passages: [Passage] = []

    enum Keys: String, CodingKey { case model, style, finished, passages }

    init(from d: Decoder) throws {
        let c = try d.container(keyedBy: Keys.self)
        model = try c.decode(String.self, forKey: .model)
        style = try c.decodeIfPresent(String.self, forKey: .style)
        finished = try c.decode(UInt64.self, forKey: .finished)
        passages = try c.decodeIfPresent([Passage].self, forKey: .passages) ?? []
    }

    /// written clean, as Transcript.clean tells the one shown
    var clean: Bool { style == "clean" }
}

/// A transcript of the list opened again: its item, its loudness and its
/// segments, and with speakers their names, stretches and the diarizer
/// that found them (recent.rs, Transcript); the passages where the model
/// likely failed and its words' language; and Transcribe again's: the
/// passages heard again in it, and its earlier versions (recent.rs, opened).
struct RecentTranscript: Decodable {
    let item: RecentItem
    let peaks: [UInt8]
    let segments: [Segment]
    let names: [String]
    let stretches: [Stretch]
    let diarizer: String
    let hidden: Bool
    let marks: [Unheard]
    let language: String
    let passages: [Passage]
    let earlier: [Earlier]
    /// what made it, for its JSON (Transcript's made)
    let made: JSONValue?

    enum Keys: String, CodingKey {
        case peaks, segments, names, stretches, diarizer, hidden, marks, language, passages,
            earlier, made
    }

    init(from d: Decoder) throws {
        item = try RecentItem(from: d)
        let c = try d.container(keyedBy: Keys.self)
        peaks = try c.decode([UInt8].self, forKey: .peaks)
        segments = try c.decode([Segment].self, forKey: .segments)
        names = try c.decodeIfPresent([String].self, forKey: .names) ?? []
        stretches = try c.decodeIfPresent([Stretch].self, forKey: .stretches) ?? []
        diarizer = try c.decodeIfPresent(String.self, forKey: .diarizer) ?? ""
        hidden = try c.decodeIfPresent(Bool.self, forKey: .hidden) ?? false
        marks = try c.decodeIfPresent([Unheard].self, forKey: .marks) ?? []
        language = try c.decodeIfPresent(String.self, forKey: .language) ?? ""
        passages = try c.decodeIfPresent([Passage].self, forKey: .passages) ?? []
        earlier = try c.decodeIfPresent([Earlier].self, forKey: .earlier) ?? []
        made = try c.decodeIfPresent(JSONValue.self, forKey: .made)
    }
}

private struct Listed: Decodable {
    let items: [RecentItem]
    /// true where the core could not read the list (ios.rs, listed)
    let unreadable: Bool?
}

/// The recent list, the desktop's (recent.rs) through the core (ios.rs):
/// the 50 latest finished transcripts, newest first, kept in Application
/// Support, so that the start screen opens each again and plays it from
/// its recording; in the backups, as the settings are (a transcript is
/// about 0.7 MB an hour of its recording, as recent.rs writes it, on the
/// desktop's list of 16). A file picked in Files is found again by a
/// bookmark of it, kept while its transcript is on the list; one sent to
/// Piquito from another app comes as a copy, which is held in incoming/
/// while it is transcribed and then kept in copies/ with its transcript,
/// as Android keeps one (Recents.kt). The copies stay out of the backups:
/// a recording can be hundreds of MB, and the app it came from has it; a
/// transcript back from a backup without its copy asks for it (Locate…).
@MainActor @Observable
final class Recents {
    static let shared = Recents()

    private(set) var items: [RecentItem] = []

    /// Whether the list could be read (refresh): where it could not, prune
    /// lets go of nothing for not being on it, which would be everything.
    private var readable = true

    nonisolated static let data: URL = {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[
            0]
        let dir = base.appendingPathComponent("recent-data", isDirectory: true)
        make(dir, backedUp: true)
        make(dir.appendingPathComponent("copies", isDirectory: true), backedUp: false)
        make(dir.appendingPathComponent("incoming", isDirectory: true), backedUp: false)
        return dir
    }()

    nonisolated static var bookmarks: URL {
        data.appendingPathComponent("bookmarks", isDirectory: true)
    }
    /// a transcript's recording sent to Piquito: copies/ID/its name
    nonisolated static var copies: URL { data.appendingPathComponent("copies", isDirectory: true) }
    /// a recording sent to Piquito, until its transcript is kept: incoming/a new name/its name
    nonisolated static var incoming: URL {
        data.appendingPathComponent("incoming", isDirectory: true)
    }

    /// folder, made where it isn't, in the backups or kept out of them
    nonisolated private static func make(_ folder: URL, backedUp: Bool) {
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        var v = URLResourceValues()
        v.isExcludedFromBackup = !backedUp
        var f = folder
        try? f.setResourceValues(v)
    }

    private init() {
        refresh()
        // what a run before held and never transcribed
        let fm = FileManager.default
        let old = Date().addingTimeInterval(-3600)
        for d
            in (try? fm.contentsOfDirectory(
                at: Recents.incoming, includingPropertiesForKeys: [.creationDateKey])) ?? []
        where ((try? d.resourceValues(forKeys: [.creationDateKey]).creationDate) ?? .distantPast)
            < old
        {
            try? fm.removeItem(at: d)
        }
    }

    /// A recording sent to Piquito from another app, which iOS gives as a
    /// copy in Documents/Inbox, moved out of the backups into incoming/ to
    /// be transcribed; nil where it can't be.
    nonisolated static func hold(_ url: URL) -> URL? {
        let fm = FileManager.default
        let dir = incoming.appendingPathComponent(UUID().uuidString, isDirectory: true)
        let dst = dir.appendingPathComponent(url.lastPathComponent)
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        do {
            try fm.createDirectory(at: dir, withIntermediateDirectories: true)
            // one iOS lent rather than gave can only be copied
            if (try? fm.moveItem(at: url, to: dst)) == nil { try fm.copyItem(at: url, to: dst) }
            return dst
        } catch {
            try? fm.removeItem(at: dir)
            return nil
        }
    }

    nonisolated static func held(_ url: URL) -> Bool {
        url.standardizedFileURL.path.hasPrefix(incoming.standardizedFileURL.path + "/")
    }

    /// The recordings held in incoming/ that nothing on the screen has.
    func letGoHeld(except: [URL?]) {
        let keep = Set(
            except.compactMap { $0 }.filter(Recents.held).map {
                $0.deletingLastPathComponent().lastPathComponent
            })
        for d
            in (try? FileManager.default.contentsOfDirectory(
                at: Recents.incoming, includingPropertiesForKeys: nil)) ?? []
        where !keep.contains(d.lastPathComponent) {
            try? FileManager.default.removeItem(at: d)
        }
    }

    func refresh() {
        let listed = try? JSONDecoder().decode(
            Listed.self, from: Recents.call { pkapp_recent($0) })
        items = listed?.items ?? []
        readable = listed != nil && listed?.unreadable != true
    }

    nonisolated private static func call(
        _ f: (UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>?
    ) -> Data {
        let s = data.path.withCString { f($0) }
        guard let s else { return Data() }
        defer { pkapp_free_string(s) }
        return Data(bytes: s, count: strlen(s))
    }

    /// What keeping a transcript gave: where the recording went, if it was
    /// a copy held for it, and its speakers with the names an earlier
    /// transcript of the file gave them by hand (ios.rs, pkapp_keep; voices.rs,
    /// carry), if it had any to give.
    struct Kept {
        var moved: URL?
        var carried: Carried?
        /// with again, the transcript as the list opens it, the one it took
        /// the place of kept in it as an earlier version
        var opened: RecentTranscript?
    }
    struct Carried: Decodable {
        let segments: [Segment]
        let names: [String]
        let stretches: [Stretch]
    }

    /// A finished transcript at the top of the list, in place of an earlier
    /// one of the same file; its recording kept with it: one sent to Piquito
    /// moved from incoming/ to copies/, else its bookmark. Off the main
    /// thread, where the transcription ends; where the recording is now, if
    /// it moved. With again (Transcribe again), the transcript it takes the
    /// place of is kept in it as an earlier version (ios.rs, pkapp_keep), and
    /// a copy the recording is goes to the new transcript's place in
    /// copies/: the old one's goes with it from the list (prune).
    nonisolated static func keep(
        _ item: RecentItem, transcript: Transcript, peaks: [UInt8], recording: URL,
        bookmark: Data?, again: Bool = false
    ) -> Kept {
        guard let itemJSON = try? JSONEncoder().encode(item),
            let tJSON = try? JSONEncoder().encode(transcript)
        else { return Kept() }
        let fm = FileManager.default
        var kept = Kept()
        if held(recording) {
            let dst = copies.appendingPathComponent(item.id, isDirectory: true)
            // made again where the list was cleared (clear), out of the backups
            make(copies, backedUp: false)
            if (try? fm.moveItem(at: recording.deletingLastPathComponent(), to: dst)) != nil {
                kept.moved = dst.appendingPathComponent(recording.lastPathComponent)
            }
        } else if again,
            recording.standardizedFileURL.path.hasPrefix(copies.standardizedFileURL.path + "/")
        {
            let dst = copies.appendingPathComponent(item.id, isDirectory: true)
            if (try? fm.moveItem(at: recording.deletingLastPathComponent(), to: dst)) != nil {
                kept.moved = dst.appendingPathComponent(recording.lastPathComponent)
            }
        } else if let bookmark {
            try? fm.createDirectory(at: bookmarks, withIntermediateDirectories: true)
            try? bookmark.write(to: bookmarks.appendingPathComponent(item.id))
        }
        let out = data.path.withCString { d in
            String(decoding: itemJSON, as: UTF8.self).withCString { i in
                String(decoding: tJSON, as: UTF8.self).withCString { t in
                    peaks.withUnsafeBufferPointer { p in
                        pkapp_keep(d, i, t, p.baseAddress, p.count, again)
                    }
                }
            }
        }
        if let out {
            struct Answer: Decodable {
                let carried: Carried?
                let opened: RecentTranscript?
            }
            let a = try? JSONDecoder().decode(
                Answer.self, from: Data(bytes: out, count: strlen(out)))
            kept.carried = a?.carried
            kept.opened = a?.opened
            pkapp_free_string(out)
        }
        Task { @MainActor in
            Recents.shared.refresh()
            Recents.shared.prune()
        }
        return kept
    }

    /// A transcript of the list, as recent.rs keeps it.
    func open(_ id: String) -> RecentTranscript? {
        let d = Recents.data.path.withCString { data in
            id.withCString { pkapp_open_recent(data, $0) }
        }
        guard let d else { return nil }
        defer { pkapp_free_string(d) }
        return try? JSONDecoder().decode(
            RecentTranscript.self, from: Data(bytes: d, count: strlen(d)))
    }

    /// One transcript off the list; the file it was made from stays.
    func forget(_ id: String) {
        let d = Recents.data.path.withCString { data in id.withCString { pkapp_forget(data, $0) } }
        if let d { pkapp_free_string(d) }
        try? FileManager.default.removeItem(at: Recents.bookmarks.appendingPathComponent(id))
        try? FileManager.default.removeItem(at: Recents.copies.appendingPathComponent(id))
        refresh()
    }

    /// A transcript deleted whose Undo is offered (Root's toast): off the
    /// list shown, and still in the data, its bookmark and copy kept (prune
    /// goes by items), until the toast goes (letGo) or the app does (Root,
    /// the scene in the background). A slip of a long press had nothing to
    /// take it back (Android's Recents.parting; the desktop's, app.js, forget).
    private(set) var parting: RecentItem?

    /// The list as the screen shows it: without the one parting.
    var shown: [RecentItem] {
        guard let p = parting else { return items }
        return items.filter { $0.id != p.id }
    }

    /// Transcript id deleted with an Undo, as long as an edit's (undoWait),
    /// and the one parting before it gone for good.
    func part(_ id: String) {
        letGo()
        guard let item = items.first(where: { $0.id == id }) else { return }
        parting = item
        Task {
            try? await Task.sleep(for: undoWait())
            if parting?.id == id { letGo() }
        }
    }

    /// The one parting back on the list: Undo.
    func keep() { parting = nil }

    /// The one parting, if one is, gone for good.
    func letGo() {
        guard let p = parting else { return }
        parting = nil
        forget(p.id)
    }

    /// The list emptied, once the person says so.
    func clear() {
        parting = nil
        Recents.data.path.withCString { pkapp_clear_recent($0) }
        try? FileManager.default.removeItem(at: Recents.bookmarks)
        try? FileManager.default.removeItem(at: Recents.copies)
        refresh()
    }

    /// The bookmarks and copies no transcript on the list has, nor the one
    /// on the screen.
    func prune() {
        guard readable else { return }
        let keep = Set(items.map(\.id) + [Transcriber.shared.id])
        for dir in [Recents.bookmarks, Recents.copies] {
            for f
                in (try? FileManager.default.contentsOfDirectory(
                    at: dir, includingPropertiesForKeys: nil)) ?? []
            where !keep.contains(f.lastPathComponent) {
                try? FileManager.default.removeItem(at: f)
            }
        }
    }

    /// A recording to play, or why there is none, in the screen's words, and
    /// whether Locate… can find it (Android's Recents.Source).
    struct Source {
        var url: URL?
        var why: String?
        var locate = false
    }

    /// Transcript item's recording, to play: its copy, if it was shared to
    /// Piquito, or the file its bookmark finds, if it is the one transcribed
    /// (recent.rs, Item.changed: by its size, then its last change, where
    /// both sides know them).
    func source(_ item: RecentItem) -> Source {
        guard let url = recording(item) else { return Source(why: L("play_moved"), locate: true) }
        if url.path.hasPrefix(Recents.copies.path) { return Source(url: url) }
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        guard let (size, modified) = Recents.stamp(url) else {
            return Source(why: L("play_moved"), locate: true)
        }
        let differ = { (a: UInt64, b: UInt64) in a != 0 && b != 0 && a != b }
        if differ(item.size, size) || differ(item.modified, modified) {
            return Source(why: L("play_changed"), locate: true)
        }
        return Source(url: url)
    }

    /// A file's size and last change, as the list keeps them; nil where it
    /// can't be read.
    nonisolated static func stamp(_ url: URL) -> (UInt64, UInt64)? {
        guard
            let v = try? url.resourceValues(forKeys: [.fileSizeKey, .contentModificationDateKey]),
            FileManager.default.isReadableFile(atPath: url.path)
        else { return nil }
        return (
            UInt64(v.fileSize ?? 0), UInt64(v.contentModificationDate?.timeIntervalSince1970 ?? 0)
        )
    }

    /// Transcript id's recording found again at url, picked by the person
    /// (Locate…): its bookmark kept, and its place on the list, if it is
    /// the one transcribed, by its size where both know it: true. False,
    /// and nothing kept, where it is another.
    func relink(_ id: String, _ url: URL) -> Bool {
        guard let item = items.first(where: { $0.id == id }) else { return false }
        let scoped = url.startAccessingSecurityScopedResource()
        defer { if scoped { url.stopAccessingSecurityScopedResource() } }
        let (size, modified) = Recents.stamp(url) ?? (0, 0)
        if item.size != 0 && size != 0 && item.size != size { return false }
        guard let b = try? url.bookmarkData() else { return false }
        try? FileManager.default.createDirectory(
            at: Recents.bookmarks, withIntermediateDirectories: true)
        try? b.write(to: Recents.bookmarks.appendingPathComponent(id))
        let out = Recents.data.path.withCString { d in
            id.withCString { i in
                url.path.withCString { p in pkapp_relink(d, i, p, size, modified) }
            }
        }
        if let out { pkapp_free_string(out) }
        refresh()
        return true
    }

    /// Where a transcript's recording is now: its copy, if it was sent to
    /// Piquito, else its bookmark resolved; nil where it is gone.
    func recording(_ item: RecentItem) -> URL? {
        let copy = Recents.copies.appendingPathComponent(item.id, isDirectory: true)
        if let f =
            (try? FileManager.default.contentsOfDirectory(at: copy, includingPropertiesForKeys: nil))?
            .first
        {
            return f
        }
        guard let b = try? Data(contentsOf: Recents.bookmarks.appendingPathComponent(item.id))
        else { return nil }
        var stale = false
        return try? URL(resolvingBookmarkData: b, bookmarkDataIsStale: &stale)
    }
}
