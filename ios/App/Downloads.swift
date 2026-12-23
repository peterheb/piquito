import Foundation
import Network
import UIKit

/// What went wrong with a download, by the desktop's key for its words
/// (strings.rs, Problem; Words.swift, words): "download.damaged", ...
struct DownloadProblem: LocalizedError {
    let key: String
    var detail = ""
    var errorDescription: String? {
        words(key, host: "models.piquito.net") + (detail.isEmpty ? "" : " (\(detail))")
    }
}

/// A model file's download from models.piquito.net, in URLSession's
/// background session: a transfer goes on while the app is away, after iOS
/// ends the app too, and iOS wakes the app when it is done (AppDelegate).
/// Each carries its file's name (taskDescription), by which a later run of
/// the app finds it again. A stopped one keeps what it has, its resume
/// data, beside the models (FILE.resume) to go on from. A file that came is
/// held beside its place (FILE.download) until the core checks it and puts
/// it where it lands (Core.land), as its own download does on every other
/// platform (model.rs); one that doesn't check is deleted.
final class Downloader: NSObject, URLSessionDownloadDelegate, @unchecked Sendable {
    static let shared = Downloader()
    static let sessionID = Bundle.main.bundleIdentifier! + ".models"

    private(set) lazy var session: URLSession = {
        let c = URLSessionConfiguration.background(withIdentifier: Downloader.sessionID)
        c.httpAdditionalHeaders = ["User-Agent": Downloader.userAgent]
        // begun by the person, so not left for when the system likes
        c.isDiscretionary = false
        c.sessionSendsLaunchEvents = true
        return URLSession(configuration: c, delegate: self, delegateQueue: nil)
    }()

    /// iOS's to call once the session's events have come, after it woke the
    /// app for them (AppDelegate)
    var wakeDone: (() -> Void)?

    /// As the other apps say who they are: "piquito/1.0.0 (iOS; arm64)"
    static let userAgent: String = {
        let v = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0"
        return "piquito/\(v) (iOS; arm64)"
    }()

    private struct Job {
        let done: CheckedContinuation<URL, Error>
    }

    /// Hears each file's bytes so far, every file of a download's from its
    /// begin (file, bytes), on URLSession's queue: a file's bytes went
    /// unheard until its turn to be waited for came, so that the progress
    /// stood still while the file before was checked and then jumped
    /// (PKT-67).
    private var hear: (@Sendable (String, Int64) -> Void)?

    /// hear(file, bytes) from now on, for every file's transfer
    func listen(_ hear: @escaping @Sendable (String, Int64) -> Void) {
        lock.withLock { self.hear = hear }
    }

    private let lock = NSLock()
    /// the transfer each file is coming by, by the file's name: a pause's
    /// or a stop's ends with what it has, and a later one's events are not
    /// mistaken for a newer one's
    private var current: [String: Int] = [:]
    /// who waits for each file's transfer
    private var jobs: [String: Job] = [:]
    /// a file's transfer that failed before anyone waited for it, for fetch
    private var failed: [String: Error] = [:]

    private static func held(_ file: String) -> URL {
        Store.models.appendingPathComponent(file + ".download")
    }
    private static func kept(_ file: String) -> URL {
        Store.models.appendingPathComponent(file + ".resume")
    }

    /// Each of parts on its way: its transfer a run before began, where the
    /// session still has it, else one begun now, from what a stopped one
    /// kept. All at once, while the app is on the screen: one begun from the
    /// background is left for when the system likes.
    func begin(_ parts: [Part]) async {
        let tasks = await session.allTasks
        for p in parts where !FileManager.default.fileExists(atPath: Downloader.held(p.file).path) {
            guard let url = p.url else { continue }
            let task: URLSessionTask
            if let t = tasks.first(where: {
                $0.taskDescription == p.file && ($0.state == .running || $0.state == .suspended)
            }) {
                task = t
            } else {
                let new: URLSessionDownloadTask
                if let data = try? Data(contentsOf: Downloader.kept(p.file)) {
                    new = session.downloadTask(withResumeData: data)
                } else {
                    new = session.downloadTask(with: url)
                }
                try? FileManager.default.removeItem(at: Downloader.kept(p.file))
                new.taskDescription = p.file
                task = new
            }
            lock.withLock {
                if current[p.file] != task.taskIdentifier { failed[p.file] = nil }
                current[p.file] = task.taskIdentifier
            }
            task.resume()
        }
    }

    /// p's transfer waited for (begin): the file it brought, held for the
    /// core to check (Core.land); its bytes so far are listen's.
    func fetch(_ p: Part) async throws -> URL {
        try await withCheckedThrowingContinuation { done in
            lock.lock()
            defer { lock.unlock() }
            // one that came, or failed, before anyone waited for it
            let held = Downloader.held(p.file)
            if FileManager.default.fileExists(atPath: held.path) {
                done.resume(returning: held)
            } else if let error = failed.removeValue(forKey: p.file) {
                done.resume(throwing: error)
            } else {
                jobs[p.file] = Job(done: done)
            }
        }
    }

    /// The bytes a stopped download of p kept: all of them where its file
    /// came and waits for its check, else its resume data's.
    func kept(_ p: Part) -> Int64 {
        if FileManager.default.fileExists(atPath: Downloader.held(p.file).path) { return p.bytes }
        guard let data = try? Data(contentsOf: Downloader.kept(p.file)) else { return 0 }
        return Downloader.received(data)
    }

    /// The bytes resume data says came: a property list's, or, from the
    /// iOS 27.2 Simulator (2026-12-22), a keyed archive's of the same
    /// dictionary, which read as none, so that a download paused and gone on
    /// with in a later run was offered as one not begun.
    private static func received(_ data: Data) -> Int64 {
        let key = "NSURLSessionResumeBytesReceived"
        let plist = try? PropertyListSerialization.propertyList(from: data, format: nil)
        if let n = (plist as? [String: Any])?[key] as? NSNumber { return n.int64Value }
        guard let top = (plist as? [String: Any])?["$top"] as? [String: Any],
            let root = top.keys.first, let u = try? NSKeyedUnarchiver(forReadingFrom: data)
        else { return 0 }
        u.requiresSecureCoding = false
        let said = u.decodeObject(forKey: root) as? [String: Any]
        return (said?[key] as? NSNumber)?.int64Value ?? 0
    }

    /// What a download of file kept or got, let go.
    func forget(_ file: String) {
        for f in [Downloader.kept(file), Downloader.held(file)] {
            try? FileManager.default.removeItem(at: f)
        }
        lock.lock()
        failed[file] = nil
        lock.unlock()
    }

    /// Every transfer stops, keeping what it has for the next begin; each
    /// fetch waiting hears it stopped (didCompleteWithError).
    func pause() {
        session.getTasksWithCompletionHandler { _, _, downloads in
            for d in downloads {
                let file = d.taskDescription
                d.cancel(byProducingResumeData: { data in
                    if let data, let file { try? data.write(to: Downloader.kept(file)) }
                })
            }
        }
    }

    /// Every transfer stops, keeping nothing; each fetch waiting hears it
    /// was cancelled, now.
    func stop() {
        lock.lock()
        let waiting = jobs.values
        jobs = [:]
        current = [:]
        failed = [:]
        lock.unlock()
        for j in waiting { j.done.resume(throwing: CancellationError()) }
        session.getTasksWithCompletionHandler { _, _, downloads in
            for d in downloads { d.cancel() }
        }
    }

    /// Whether task is the one its file is coming by; none is, for a file
    /// no run of the app has asked for since it began (unclaimed), as one
    /// that ended while the app was gone.
    private func standing(_ task: URLSessionTask) -> (file: String, current: Bool, unclaimed: Bool)?
    {
        guard let file = task.taskDescription else { return nil }
        lock.lock()
        defer { lock.unlock() }
        return (file, current[file] == task.taskIdentifier, current[file] == nil)
    }

    /// The current transfer of file ended: its waiter told, or, with none
    /// yet, a failure kept for the fetch to come.
    private func ended(_ file: String, _ result: Result<URL, Error>) {
        lock.lock()
        current[file] = nil
        let j = jobs.removeValue(forKey: file)
        if j == nil, case .failure(let error) = result { failed[file] = error }
        lock.unlock()
        j?.done.resume(with: result)
    }

    func urlSession(
        _ session: URLSession, downloadTask: URLSessionDownloadTask, didWriteData _: Int64,
        totalBytesWritten: Int64, totalBytesExpectedToWrite _: Int64
    ) {
        guard let t = standing(downloadTask), t.current else { return }
        lock.lock()
        let h = hear
        lock.unlock()
        h?(t.file, totalBytesWritten)
    }

    func urlSession(
        _ session: URLSession, downloadTask: URLSessionDownloadTask,
        didFinishDownloadingTo location: URL
    ) {
        // the file is URLSession's only until this returns: moved beside its
        // place now, checked by fetch; one that ended while the app was gone
        // too, for the fetch to come
        guard let t = standing(downloadTask), t.current || t.unclaimed else { return }
        // a transfer gone on from resume data ends with 206, its rest
        if let http = downloadTask.response as? HTTPURLResponse,
            !(200..<300).contains(http.statusCode)
        {
            if t.current {
                ended(
                    t.file,
                    .failure(
                        DownloadProblem(
                            key: http.statusCode == 404
                                ? "download.not_found" : "download.not_answering",
                            detail: "HTTP \(http.statusCode)")))
            }
            return
        }
        let held = Downloader.held(t.file)
        do {
            try? FileManager.default.removeItem(at: held)
            try FileManager.default.moveItem(at: location, to: held)
            if t.current { ended(t.file, .success(held)) }
        } catch {
            if t.current { ended(t.file, .failure(error)) }
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?)
    {
        guard let error, let t = standing(task), t.current || t.unclaimed else { return }
        if let data = (error as NSError).userInfo[NSURLSessionDownloadTaskResumeData] as? Data {
            try? data.write(to: Downloader.kept(t.file))
        }
        if t.current { ended(t.file, .failure(error)) }
    }

    func urlSessionDidFinishEvents(forBackgroundURLSession session: URLSession) {
        DispatchQueue.main.async {
            let done = self.wakeDone
            self.wakeDone = nil
            done?()
        }
    }
}

/// How a model's download stands (download.rs, State; Android's Download).
struct DownloadState {
    enum Step { case downloading, checking, paused, failed, done, cancelled }

    let name: String
    var step: Step
    var got: Int64
    var total: Int64
    /// bytes a second over the last few seconds; 0 until known
    var speed: Double = 0
    var problem: DownloadProblem?
    /// a failure it is trying again after, by itself
    var retry = false
    /// after a failure, trying again now: the failure stands until bytes come
    var trying = false

    /// whether it goes on: getting bytes, checking them, or waiting to try again
    var going: Bool { step == .downloading || step == .checking || (step == .failed && retry) }
}

/// A download asked for in Manage models (PKT-69; app.js, job): the model
/// by name, the bytes it was offered at, what it was offered as, and
/// whether it is here. The bytes are kept from when it was asked for: the
/// catalog's update or Faster is 0 once it is here, and the job's total
/// holds from its first figure to its last.
struct Asked: Codable, Equatable {
    enum Kind: String, Codable {
        /// the catalog's newer files, the Neural Engine's edition, a first
        /// download (a retired model's successor, or Add a model's under
        /// way when the job began), the speaker models' (Speakers)
        case update, faster, download, speakers
    }
    let name: String
    let bytes: Int64
    let kind: Kind
    var done = false
}

/// A catalog model's download, what the core offers for it (Offer.entry.offer:
/// the edition chosen for this device, the Neural Engine's faster edition
/// for a model here on the CPU, or a newer build; Android's Downloads, the
/// desktop's download.rs): its files on their way at once, each checked
/// and put where it lands as it comes (Core.land), a new Neural Engine
/// encoder unpacked once all are here (Core.settleNew); a failure of the
/// network tried again by itself, 2 s after and doubling to 30, and a
/// pause that keeps what came. Only ever started by its user: nothing
/// downloads by itself. Once a first download is all
/// here the model is in use, the toast says so, and its engine is
/// prepared, once the app is on the screen; what replaces a file in use
/// waits for the transcriber to let go of it (Core.settle). One at a
/// time, and those Manage models asks for while one goes after it, in the
/// order asked (job). The model being downloaded is remembered, and a later
/// run of the app goes on with it and the rest of its job
/// (resumeAfterLaunch), its transfers having gone on without it.
@MainActor @Observable
final class Downloads {
    static let shared = Downloads()

    /// the download under way, paused or failed, for the screen; nil once done or cancelled
    private(set) var state: DownloadState?
    private var work: Task<Void, Never>?
    private var wait: Task<Void, Never>?
    private var pausing = false
    /// the bytes each of the download's files has so far
    private var got: [String: Int64] = [:]
    private var speedometer = Speed()
    /// the model downloading for Transcribe again, for that run alone: here,
    /// it is not made the model in use, as the desktop's download_model with
    /// only (main.rs), and nothing is said of it (Again)
    private(set) var only: String?
    /// Whether the speaker models follow setup's first model on setup's
    /// page (downloadThenSpeakers): the page shows their download as it
    /// showed the model's, the one then the other, and the app opens once
    /// both are here, not with the speaker models still coming at the work
    /// screen's foot (where Core ML's compile was short, the setup screen had
    /// closed before they came). Their download that the Speakers switch
    /// starts later is the work screen's.
    private(set) var withSetup = false

    /// Setup's models as one download, where it is of several: the general
    /// one, in use at its end, and those with a language of their own
    /// (editions.rs, recommend_set), which come first, so that the app opens
    /// with every one here. Those not here when it began, each with its
    /// bytes and whether it is here now; what Cancel deletes. Kept in the
    /// defaults (downloadSet) beside the one downloading.
    struct Together: Codable {
        let general: String
        let others: [String]
        var parts: [Asked]
    }
    private(set) var together: Together?

    /// Setup's model, its name and its bytes, while the speaker models that
    /// follow it download (withSetup): what the screen shows of their
    /// download counts it (shown).
    private(set) var setupModel: (name: String, bytes: Int64)?
    /// and the models that came with it (together), for the page's title
    private(set) var setupOthers: [String] = []
    /// What a stopped download of the speaker models kept, when setup's
    /// model began, for shown
    private var thenKept: Int64 = 0

    /// The downloads Manage models asked for, in the order asked (PKT-69;
    /// app.js, job): the one under way is state's, the rest wait their
    /// turn, and each is done once it is here. Before, start returned while
    /// one ran, so that a second Update did nothing and the three updates
    /// after 1.0.0 (nano, 2B and Ultra) were pressed one at a time, each once
    /// the one before had finished. Manage models' bar says two or more as
    /// one download (jobSizes); the job ends with the last one here, or at
    /// Stop (cancel). A pause holds it, and Resume goes on with it. Kept in
    /// the defaults (downloadJob) beside the one downloading.
    private(set) var job: [Asked] = []

    /// name asked for and not here yet: under way, or waiting its turn
    func asked(_ name: String) -> Asked? { job.first { $0.name == name && !$0.done } }

    /// The job's bytes here and in all: those done, and the one under way's
    /// so far, as one download.
    var jobSizes: (got: Int64, total: Int64) {
        let total = job.reduce(Int64(0)) { $0 + $1.bytes }
        var got = job.reduce(Int64(0)) { $0 + ($1.done ? $1.bytes : 0) }
        if let s = state, let a = asked(s.name) { got += min(s.got, a.bytes) }
        return (got, total)
    }

    /// d as the setup screen shows it: setup's model and the speaker models
    /// after it (downloadThenSpeakers) as one download, from their bytes
    /// together, the speaker models' counted on from the model's whole, so
    /// that the figure goes on where the model's ended rather than starting
    /// again under another title (PKT-67).
    func shown(_ d: DownloadState) -> DownloadState {
        var s = d
        let spk = Speakers.shared.offer
        // of setup's several models, those before it and after it too
        if let t = together, t.parts.contains(where: { $0.name == d.name }) {
            s.got += t.parts.reduce(Int64(0)) { $0 + ($1.done ? $1.bytes : 0) }
            s.total = t.parts.reduce(Int64(0)) { $0 + $1.bytes }
        }
        if let first = setupModel, d.name == spk?.name {
            s.got += first.bytes
            s.total += first.bytes
        } else if let spk, !spk.have, d.name != spk.name, only != d.name,
            UserDefaults.standard.bool(forKey: "downloadThenSpeakers")
        {
            s.got += thenKept
            s.total += spk.bytes
        }
        return s
    }

    /// Whether the phone has a path to the internet. The background session
    /// holds a transfer until there is one and tells the app nothing
    /// (taskIsWaitingForConnectivity is never sent to a background session),
    /// so without this the screen read "0%" for as long as it was offline,
    /// as Android's did on an S26 Ultra (2026-12-13). The progress line says
    /// the download is waiting for a connection instead.
    private(set) var online = true
    private let path = NWPathMonitor()

    private init() {
        path.pathUpdateHandler = { p in
            let reaches = p.status == .satisfied
            Task { @MainActor in Downloads.shared.online = reaches }
        }
        path.start(queue: DispatchQueue(label: "net.piquito.app.path"))
    }

    var running: Bool { work != nil }

    /// Whether the download shown is of a model here, its Neural Engine
    /// edition or an update (Manage models' Faster and Update): Manage
    /// models shows it, not the setup screen, and the model in use stays in
    /// use (Android's Downloads.faster). The setup screen took the window
    /// for it, with no way back to Manage models or to a transcription
    /// until it was done, for the whole of a job: 865 MB of three updates
    /// on the 16e (2026-12-16).
    var faster: Bool {
        guard let s = state else { return false }
        return Models.shared.offer(s.name)?.have == true
    }

    /// Whether the download shown is the speaker model's (Speakers): the
    /// work screen shows how far it has got, not the setup screen, and the
    /// model in use stays in use.
    var speakers: Bool {
        guard let s = state, let o = Speakers.shared.offer else { return false }
        return s.name == o.name
    }

    #if DEBUG
        /// A download's state as it would be, for the simulator's screenshots
        /// (Root, -pretend): no bytes move.
        func pretend(_ s: DownloadState) { state = s }
    #endif

    /// The bytes a stopped download of v's offer kept: its files that came,
    /// and what the others' transfers kept.
    func kept(_ v: ModelView) -> Int64 {
        if state?.name == v.name, let s = state { return s.got }
        return (v.offer?.parts ?? []).reduce(Int64(0)) { $0 + Downloader.shared.kept($1) }
    }

    /// The bytes a stopped download of the speaker model kept.
    func kept(_ o: Speakers.Offer) -> Int64 {
        if state?.name == o.name, let s = state { return s.got }
        return o.wanted.reduce(Int64(0)) { $0 + Downloader.shared.kept($1) }
    }

    /// The speaker model downloaded (Speakers.offer), or its download gone
    /// on with from what it kept, for the switch: the work screen says how
    /// far it has got, and once it is here the speakers of the transcript
    /// shown are found (Root). One waiting to try again tries now.
    func startSpeakers() {
        if running {
            wait?.cancel()
            return
        }
        guard let o = Speakers.shared.offer, !o.have else { return }
        // a download no job asked for: one of its own
        if asked(o.name) == nil { setJob([]) }
        pausing = false
        UserDefaults.standard.set(o.name, forKey: "downloading")
        UserDefaults.standard.set(false, forKey: "downloadPaused")
        // after setup's model or the one before it in a job, its rate until
        // theirs is known (heard)
        state = DownloadState(
            name: o.name, step: .downloading, got: kept(o), total: o.bytes,
            speed: withSetup || state?.name == o.name ? state?.speed ?? 0 : 0)
        work = Task { await run(o.name, first: false) }
    }

    /// o's offer downloaded, or its download gone on with; one waiting to
    /// try again tries now. With speakers, the setup screen's first model:
    /// the speaker models follow it once it is in use (run), so that the
    /// Speakers switch does not stop a first transcript for a download of its
    /// own (Peter on his S25, 2026-12-06). Kept in the defaults, for a
    /// download that ends after the app was away and came back.
    func start(_ o: Offer, speakers: Bool? = nil, only: Bool = false) {
        if running {
            wait?.cancel()
            return
        }
        // one that is not setup's next of several is a download of its own
        if together?.parts.contains(where: { $0.name == o.name && !$0.done }) != true {
            setTogether(nil)
        }
        // a download no job asked for (setup's, Add a model's, Transcribe
        // again's): one of its own
        if asked(o.name) == nil { setJob([]) }
        Models.shared.downloadBegun(o.name)
        self.only = only ? o.name : nil
        if let speakers { UserDefaults.standard.set(speakers, forKey: "downloadThenSpeakers") }
        thenKept = Speakers.shared.offer.map { kept($0) } ?? 0
        pausing = false
        UserDefaults.standard.set(o.name, forKey: "downloading")
        UserDefaults.standard.set(false, forKey: "downloadPaused")
        // the one before it in a job's rate until its own is known (heard)
        state = DownloadState(
            name: o.name, step: .downloading, got: o.partial, total: o.entry.offer?.bytes ?? 0,
            speed: state?.name == o.name ? state?.speed ?? 0 : 0)
        work = Task { await run(o.name, first: !o.have) }
    }

    /// Setup's models, general and those with a language of their own, as one
    /// download (together), and the speaker models after them.
    func start(_ general: Offer, with others: [Offer]) {
        let away = (others + [general]).filter { !$0.have }
        guard !others.isEmpty, let first = away.first, !running else {
            return start(general, speakers: true)
        }
        let names = others.map(\.name)
        // the same models' download, closed partway: what it brought is
        // counted still, and Cancel's to delete
        let before = kept().flatMap {
            $0.general == general.name && $0.others == names ? $0.parts.filter(\.done) : nil
        }
        let here = (before ?? []).filter { p in !away.contains { $0.name == p.name } }
        setTogether(
            Together(
                general: general.name, others: names,
                parts: here
                    + away.map { Asked(name: $0.name, bytes: $0.bytes, kind: .download) }))
        for o in away { Models.shared.downloadBegun(o.name) }
        start(first, speakers: true)
    }

    /// The defaults' downloadSet, a run before's.
    private func kept() -> Together? {
        UserDefaults.standard.data(forKey: "downloadSet").flatMap {
            try? JSONDecoder().decode(Together.self, from: $0)
        }
    }

    private func setTogether(_ t: Together?) {
        together = t
        let d = UserDefaults.standard
        if let t, let data = try? JSONEncoder().encode(t) {
            d.set(data, forKey: "downloadSet")
        } else {
            d.removeObject(forKey: "downloadSet")
        }
    }

    /// name, one of setup's several models, here: the next one's download,
    /// shown from now so that there is no moment of none between, and
    /// started once this run has let go (work), as arrived's; false with the
    /// last one here.
    private func goesOn(_ name: String) -> Bool {
        guard var t = together, let i = t.parts.firstIndex(where: { $0.name == name })
        else { return false }
        t.parts[i].done = true
        setTogether(t)
        guard let next = t.parts.first(where: { !$0.done }),
            let o = Models.shared.offer(next.name)
        else { return false }
        state = DownloadState(
            name: next.name, step: .downloading, got: o.partial, total: next.bytes,
            speed: state?.speed ?? 0)
        UserDefaults.standard.set(next.name, forKey: "downloading")
        Task { @MainActor in
            if let o = Models.shared.offer(next.name) { self.start(o) }
        }
        return true
    }

    /// Manage models' Update or Download (PKT-69): o's newer files, its
    /// Neural Engine edition, or a retired model's successor, downloaded now
    /// where nothing is, else after those asked for before it.
    func ask(_ o: Offer) { add([asking(o)]) }

    /// The speaker models' required update, on their row, the same way.
    func askSpeakers() {
        guard let o = Speakers.shared.offer, !o.have else { return }
        add([Asked(name: o.name, bytes: o.bytes, kind: .speakers)])
    }

    /// Update all: every model's newer files, one after another.
    func updateAll() { add(Models.shared.offers.filter { $0.update > 0 }.map(asking)) }

    private func asking(_ o: Offer) -> Asked {
        if o.update > 0 { return Asked(name: o.name, bytes: o.update, kind: .update) }
        if o.faster > 0 { return Asked(name: o.name, bytes: o.faster, kind: .faster) }
        return Asked(name: o.name, bytes: o.bytes, kind: .download)
    }

    /// new joins the job: started where nothing of it is under way, gone on
    /// with where the one under way stopped (Try again's), and else after
    /// the rest; a paused job waits for its Resume. A download under way that
    /// no job asked for (Add a model's, the Speakers switch's) is the job's
    /// first; one paused or stopped is left as it is, for its row.
    private func add(_ new: [Asked]) {
        var j = job
        if let s = state, asked(s.name) == nil {
            j =
                s.going
                ? [
                    Asked(
                        name: s.name, bytes: s.total,
                        kind: s.name == Speakers.shared.offer?.name ? .speakers : .download)
                ] : []
        } else if state == nil {
            j = []
        }
        for a in new where !j.contains(where: { $0.name == a.name }) { j.append(a) }
        setJob(j)
        guard let s = state, asked(s.name) != nil else { return next() }
        if s.step == .failed && !running {
            retry()
        } else if running {
            // one waiting to try again tries now
            wait?.cancel()
        }
    }

    /// The job's first not here yet, started, or gone on with from what it
    /// kept. One the catalog no longer offers as it was asked for (its model
    /// deleted, or here by other means since) is done: a deleted model's
    /// update would download the whole model, unasked.
    private func next() {
        var j = job
        while let i = j.firstIndex(where: { !$0.done }) {
            let a = j[i]
            if a.kind == .speakers {
                if Speakers.shared.offer?.have == false {
                    setJob(j)
                    return startSpeakers()
                }
            } else if let o = Models.shared.offer(a.name) {
                let still =
                    switch a.kind {
                    case .update: o.update > 0
                    case .faster: o.faster > 0
                    case .download, .speakers: !o.have
                    }
                if still {
                    setJob(j)
                    return start(o)
                }
            }
            j[i].done = true
        }
        setJob([])
    }

    /// name here: done in its job, and the job's next started once this run
    /// has let go (work), shown from now (state) with the rate so far, so
    /// that there is no moment of none between, which would put the start
    /// screen up behind Manage models for it (AppState.setup). With the last
    /// one here, the toast says how many, where there were two or more.
    private func arrived(_ name: String) {
        guard let i = job.firstIndex(where: { $0.name == name && !$0.done }) else { return }
        var j = job
        j[i].done = true
        guard let a = j.first(where: { !$0.done }) else {
            if j.count > 1 { Models.shared.news = L("manage_updated_all", count: j.count) }
            return setJob([])
        }
        setJob(j)
        let got =
            a.kind == .speakers
            ? Speakers.shared.offer.map { kept($0) } ?? 0
            : Models.shared.offer(a.name)?.partial ?? 0
        state = DownloadState(
            name: a.name, step: .downloading, got: got, total: a.bytes, speed: state?.speed ?? 0)
        Task { @MainActor in self.next() }
    }

    /// The job, and in the defaults, where a later run of the app finds it
    /// with the one downloading (resumeAfterLaunch).
    private func setJob(_ j: [Asked]) {
        job = j
        let d = UserDefaults.standard
        if j.isEmpty {
            d.removeObject(forKey: "downloadJob")
        } else if let data = try? JSONEncoder().encode(j) {
            d.set(data, forKey: "downloadJob")
        }
    }

    /// The download a run before began and the person didn't pause, gone on
    /// with, and the rest of its job after it: its transfers went on while
    /// the app was away, or ended.
    func resumeAfterLaunch() {
        let d = UserDefaults.standard
        guard state == nil, !d.bool(forKey: "downloadPaused"),
            let name = d.string(forKey: "downloading")
        else { return }
        if let data = d.data(forKey: "downloadJob"),
            let j = try? JSONDecoder().decode([Asked].self, from: data),
            j.contains(where: { $0.name == name && !$0.done })
        {
            job = j
            return next()
        }
        if name == Speakers.shared.offer?.name { return startSpeakers() }
        guard let o = Models.shared.offer(name) else { return }
        // setup's several models, the rest of them after this one
        if let t = kept(), t.parts.contains(where: { $0.name == name && !$0.done }) {
            together = t
        }
        if o.entry.offer == nil {
            d.removeObject(forKey: "downloading")
            return
        }
        start(o)
    }

    func retry() {
        if running {
            wait?.cancel()
            state?.trying = true
            return
        }
        if speakers {
            startSpeakers()
        } else if let name = state?.name, let o = Models.shared.offer(name) {
            // Transcribe again's for its run alone still
            start(o, only: only == name)
        }
    }

    func pause() {
        pausing = true
        UserDefaults.standard.set(true, forKey: "downloadPaused")
        wait?.cancel()
        Downloader.shared.pause()
    }

    /// Stopped, and what it had deleted; the job it was in ends with it, as
    /// the desktop's Stop ends its job (app.js).
    func cancel() {
        guard let name = state?.name else { return }
        setJob([])
        pausing = true
        work?.cancel()
        wait?.cancel()
        Downloader.shared.stop()
        forget(name)
        // a first download's files that came and checked before the rest
        // (nano's slim .pkf, 118 MB), which nothing runs, as the desktop's
        // Cancel deletes them (model.rs, remove_parts)
        if let o = Models.shared.offer(name), !o.have {
            for p in o.entry.files {
                let file = Store.file(p.file)
                for f in [file, Store.marker(file)] { try? FileManager.default.removeItem(at: f) }
            }
        }
        // of setup's several models, those it brought already
        for p in together?.parts ?? [] where p.name != name {
            if p.done { Core.delete(p.name) }
            forget(p.name)
        }
        setTogether(nil)
        UserDefaults.standard.removeObject(forKey: "downloadThenSpeakers")
        withSetup = false
        setupModel = nil
        setupOthers = []
        state = nil
        only = nil
        Models.shared.refresh()
    }

    /// What a stopped download of name kept, let go (Manage models' delete),
    /// and its turn in the job, where it waits for one.
    func forget(_ name: String) {
        if state?.name != name, job.contains(where: { $0.name == name && !$0.done }) {
            setJob(job.filter { $0.name != name || $0.done })
        }
        if UserDefaults.standard.string(forKey: "downloading") == name {
            UserDefaults.standard.removeObject(forKey: "downloading")
            UserDefaults.standard.removeObject(forKey: "downloadPaused")
        }
        if let o = Speakers.shared.offer, o.name == name {
            for p in o.parts { Downloader.shared.forget(p.file) }
        } else if let o = Models.shared.offer(name) {
            for p in o.entry.files { Downloader.shared.forget(p.file) }
        }
    }

    /// name's offer as the core sees it now, so that a download gone on with
    /// fetches no file that came before (the core offers none that is in
    /// place or waits to be); first, whether nothing of it ran before.
    private func run(_ name: String, first: Bool) async {
        defer { work = nil }
        Models.shared.refresh()
        // the speaker model, the switch's and not the catalog's (Speakers)
        let spk = Speakers.shared.offer.flatMap { $0.name == name && !$0.have ? $0 : nil }
        let parts = spk.map { $0.wanted } ?? Models.shared.offer(name)?.entry.offer?.parts ?? []
        var landed: Set<String> = []
        got = [:]
        for p in parts {
            got[p.file] = Downloader.shared.kept(p)
        }
        var delay: Double = 2
        speedometer = Speed()
        let sizes = Dictionary(parts.map { ($0.file, $0.bytes) }, uniquingKeysWith: { a, _ in a })
        Downloader.shared.listen { file, n in
            Task { @MainActor in self.heard(file, min(n, sizes[file] ?? n)) }
        }
        for p in parts {
            while true {
                do {
                    await Downloader.shared.begin(parts.filter { !landed.contains($0.file) })
                    let held = try await Downloader.shared.fetch(p)
                    // iOS's time to finish, where the transfer ended while the app was away
                    let time = BackgroundTime("model " + p.file)
                    defer { time.end() }
                    // the file whole, its last bytes heard or not; checked
                    // (Core.land) while the next file's transfer, begun
                    // with it, goes on and is heard: the download is one
                    // progress, Pause and Stop there all along, with no
                    // step for the check (PKT-67)
                    got[p.file] = p.bytes
                    state?.got = got.values.reduce(0, +)
                    _ = try await Task.detached(priority: .userInitiated) {
                        spk != nil
                            ? try Core.landDiarizer(file: p.file, got: held)
                            : try Core.land(name, file: p.file, got: held)
                    }.value
                    landed.insert(p.file)
                    delay = 2
                    // paused or stopped while it was checked: the next
                    // file's transfer is not begun again
                    if pausing || Task.isCancelled {
                        if state != nil {
                            state?.step = .paused
                            state?.speed = 0
                        }
                        return
                    }
                    break
                } catch {
                    if pausing || Task.isCancelled {
                        if state != nil {
                            state?.step = .paused
                            state?.speed = 0
                        }
                        return
                    }
                    let (problem, retry) = Downloads.problem(error)
                    state?.step = .failed
                    state?.problem = problem
                    state?.retry = retry
                    state?.trying = false
                    state?.speed = 0
                    guard retry else { return }
                    let seconds = delay
                    let sleep = Task { _ = try? await Task.sleep(for: .seconds(seconds)) }
                    wait = sleep
                    await sleep.value
                    wait = nil
                    if pausing {
                        state?.step = .paused
                        return
                    }
                    delay = min(delay * 2, 30)
                }
            }
        }
        // one of two or more in a job: the job's toast at its end says them all
        var many: Bool { job.count > 1 && asked(name) != nil }
        if spk != nil {
            UserDefaults.standard.removeObject(forKey: "downloading")
            state = nil
            Speakers.shared.refresh()
            // with setup's model, the app opens with both here and says the
            // model is ready, once: the speaker models came on setup's page
            if withSetup, let o = Models.shared.model.flatMap({ Models.shared.offer($0) }) {
                Models.shared.news = ready(o.name, setupOthers)
            } else if !many {
                Models.shared.news = L("speakers_ready")
            }
            withSetup = false
            setupModel = nil
            setupOthers = []
            arrived(name)
            return
        }
        // a Neural Engine encoder that replaces none unpacked now (v2's 547
        // MB archive in 0.24 s on the M4 Pro, 2026-11-08); one that replaces
        // the encoder in use waits for the transcriber to let go of it
        // (Core.settle); said as the download is, at its end, not as a
        // step of its own (PKT-67)
        do {
            let time = BackgroundTime("model " + name)
            defer { time.end() }
            try await Task.detached(priority: .userInitiated) { try Core.settleNew(name) }.value
        } catch {
            state?.step = .failed
            state?.problem = DownloadProblem(
                key: "download.cant_save", detail: error.localizedDescription)
            state?.retry = false
            state?.speed = 0
            return
        }
        UserDefaults.standard.removeObject(forKey: "downloading")
        if goesOn(name) { return }
        // setup's several models all here: the general one is in use, and
        // each is prepared
        let set = together
        setTogether(nil)
        // the setup's first model here: the speaker models' download shown
        // from this one's end, with no moment of none between
        let then =
            only != name && UserDefaults.standard.bool(forKey: "downloadThenSpeakers")
            ? Speakers.shared.offer.flatMap { $0.have ? nil : $0 } : nil
        let total =
            set.map { $0.parts.reduce(Int64(0)) { $0 + $1.bytes } } ?? state?.total ?? 0
        state = then.map {
            DownloadState(
                name: $0.name, step: .downloading, got: kept($0), total: $0.bytes,
                speed: state?.speed ?? 0)
        }
        withSetup = then != nil
        setupModel = then.map { _ in (set?.general ?? name, total) }
        setupOthers = then == nil ? [] : set?.others ?? []
        // in use once it is here, as the desktop's (main.rs, download_model);
        // the Neural Engine's edition or an update for a model here leaves the
        // one in use as it is
        // a retired model's successor takes its place in refresh, which
        // says so itself (Models.retire)
        let upgrade = name == Models.shared.successor
        // Transcribe again's: here for its run, which goes on (Again)
        if only == name {
            only = nil
            Models.shared.refresh()
            arrived(name)
            return
        }
        // an update of a model no engine holds, in place now, before the
        // list is read again (Transcriber.settleIfFree)
        await Transcriber.shared.settleIfFree(name)
        // one that takes a language's recordings from the model in use leaves
        // that in use (Models.besides)
        let its = Models.shared.besides.filter { $0.name == name }.map(\.language)
        if let set {
            Models.shared.use(set.general, alone: false)
        } else if first && !upgrade && its.isEmpty {
            Models.shared.use(name)
        } else if first && !its.isEmpty {
            Models.shared.together()
        } else {
            Models.shared.refresh()
        }
        if !upgrade, then == nil, !many {
            Models.shared.news =
                first && !its.isEmpty && set == nil
                ? L("models_ready_for", Models.shared.labelOf(name), languageList(its))
                : ready(set?.general ?? name, set?.others ?? [])
        }
        arrived(name)
        // Core ML's compile, on the screen, where it says what it is doing
        // (Root, back from the background)
        if UIApplication.shared.applicationState != .background {
            Transcriber.shared.prepare(with: set?.others ?? (its.isEmpty ? [] : [name]))
        }
        // the setup's first model here: the speaker models next (start), once
        // this run has let go (work), their progress on the work screen
        let d = UserDefaults.standard
        if d.bool(forKey: "downloadThenSpeakers") {
            d.removeObject(forKey: "downloadThenSpeakers")
            Task { @MainActor in self.startSpeakers() }
        }
    }

    /// "Cohere nano model ready", or with setup's other models "Cohere nano
    /// and Haas models ready"
    private func ready(_ name: String, _ others: [String]) -> String {
        let m = Models.shared
        return others.isEmpty
            ? L("models_ready", m.labelOf(name))
            : L("models_ready_pair", m.labelOf(name), listed(others.map(m.labelOf)))
    }

    /// A file's bytes so far, and the download's with them.
    private func heard(_ file: String, _ n: Int64) {
        guard var s = state, !pausing, got[file] != nil else { return }
        got[file] = n
        let all = got.values.reduce(0, +)
        s.got = all
        // a rate not known yet (half a second or more into a download)
        // keeps the one before, so that the time left holds from setup's
        // model to the speaker models (PKT-67)
        let rate = speedometer.add(all)
        if rate > 0 { s.speed = rate }
        s.step = .downloading
        s.problem = nil
        s.retry = false
        s.trying = false
        state = s
    }

    /// An error's problem, and whether to try again by itself: the network's
    /// failures are tried again, as the desktop's download tries them.
    nonisolated private static func problem(_ error: Error) -> (DownloadProblem, Bool) {
        if let p = error as? DownloadProblem { return (p, false) }
        if let u = error as? URLError {
            switch u.code {
            case .notConnectedToInternet, .cannotFindHost, .cannotConnectToHost, .dnsLookupFailed,
                .internationalRoamingOff, .dataNotAllowed:
                return (
                    DownloadProblem(key: "download.cant_reach", detail: u.localizedDescription),
                    true
                )
            case .networkConnectionLost:
                return (
                    DownloadProblem(
                        key: "download.connection_lost", detail: u.localizedDescription), true
                )
            case .timedOut:
                return (
                    DownloadProblem(key: "download.not_answering", detail: u.localizedDescription),
                    true
                )
            default:
                return (
                    DownloadProblem(key: "download.cant_save", detail: u.localizedDescription),
                    false
                )
            }
        }
        let ns = error as NSError
        if ns.domain == NSCocoaErrorDomain && ns.code == NSFileWriteOutOfSpaceError {
            return (DownloadProblem(key: "download.disk_full"), false)
        }
        return (
            DownloadProblem(key: "download.cant_save", detail: error.localizedDescription), false
        )
    }
}

/// Time iOS gives the app to finish what it is doing once it is in the
/// background: a model checked and unpacked after its transfer ended while
/// the app was away. iOS ends it when its time is up, and the work goes on
/// when the app is back.
@MainActor final class BackgroundTime {
    private var id = UIBackgroundTaskIdentifier.invalid

    init(_ name: String) {
        id = UIApplication.shared.beginBackgroundTask(withName: name) { [weak self] in
            MainActor.assumeIsolated { self?.end() }
        }
    }

    func end() {
        guard id != .invalid else { return }
        UIApplication.shared.endBackgroundTask(id)
        id = .invalid
    }
}

/// Bytes a second over the last few seconds, as the desktop's download
/// smooths it.
private struct Speed {
    private var points: [(Date, Int64)] = []

    mutating func add(_ got: Int64) -> Double {
        let now = Date()
        points.append((now, got))
        points.removeAll { now.timeIntervalSince($0.0) > 3 }
        guard let first = points.first, now.timeIntervalSince(first.0) > 0.5 else { return 0 }
        return Double(got - first.1) / now.timeIntervalSince(first.0)
    }
}
