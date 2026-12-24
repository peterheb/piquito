package net.piquito.app

import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.IOException
import kotlin.concurrent.thread
import org.json.JSONArray
import org.json.JSONObject

/**
 * A word of a transcript, its times in seconds; glued where no space goes between it and the word
 * before, as in Japanese and Chinese (transcribe.rs, Word).
 */
class Word(val text: String, val start: Double, val end: Double, val glued: Boolean = false)

/**
 * A sentence of a transcript: times in seconds; with speakers, whose it is, numbered from 1 by
 * first word (Speakers).
 */
class Seg(
    val start: Double,
    val end: Double,
    val text: String,
    val words: List<Word> = emptyList(),
    val speaker: Int? = null,
) {
    /** The same sentence, said by speaker. */
    fun by(speaker: Int?) = Seg(start, end, text, words, speaker)

    /** As Engine.transcribe gives it, for Engine.format. */
    fun json(): JSONObject =
        JSONObject()
            .put("start", start)
            .put("end", end)
            .put("text", text)
            .put(
                "words",
                JSONArray(
                    words.map {
                        JSONObject()
                            .put("start", it.start)
                            .put("end", it.end)
                            .put("text", it.text)
                            .apply { if (it.glued) put("glued", true) }
                    }
                ),
            )
            .apply { if (speaker != null) put("speaker", speaker) }
}

/**
 * A stretch of one speaker's speech, in seconds, for the speaker bar: they overlap where two talk.
 */
class Stretch(val start: Double, val end: Double, val speaker: Int) {
    fun json(): JSONObject =
        JSONObject().put("start", start).put("end", end).put("speaker", speaker)

    companion object {
        fun parse(a: JSONArray?): List<Stretch> =
            if (a == null) emptyList()
            else
                (0 until a.length()).map {
                    val o = a.getJSONObject(it)
                    Stretch(o.getDouble("start"), o.getDouble("end"), o.getInt("speaker"))
                }
    }
}

/**
 * The NPU's failure with a slim model, which has no encoder of its own to go on with
 * (Transcriber.model): its words, as Transcriber.failed says it.
 */
class NpuFailed(message: String) : IOException(message)

/**
 * The one transcription at a time, as the screen shows it, in the steps the desktop's window names:
 * loading (the model), reading (the audio), transcribing, then done, stopped or error; or a
 * transcript of the recent list, opened again, done. TranscribeService's thread tells it through
 * post, so that the state only changes on the main thread, where the screen reads it.
 */
object Transcriber {
    /**
     * Its place on the recent list, and its copy's name if it was shared: the time it began, in ms
     * (recent.rs, new_id).
     */
    var id by mutableStateOf("")
    /** The recording it reads, as its picker gave it, or Locate… found it again. */
    var uri by mutableStateOf<Uri?>(null)
    var name by mutableStateOf("")
    var step by mutableStateOf("")
    /** The fraction of the audio transcribed. */
    var done by mutableStateOf(0.0)
    /** The fraction of the recording Android's decoder has read, -1 where it says none. */
    var read by mutableStateOf(-1.0)
    /** The audio's length in seconds, once it is read. */
    var duration by mutableStateOf(0.0)
    /** Its loudness for the strip (audio.rs's peaks), once it is read. */
    var peaks by mutableStateOf<ByteArray?>(null)
    val segments = mutableStateListOf<Seg>()
    /** What went wrong, in the engine's words or Android's. */
    var error by mutableStateOf<String?>(null)
    /** The seconds spent transcribing so far, for the pace. */
    var transcribed by mutableStateOf(0.0)
    /**
     * When loading the model began (SystemClock.elapsedRealtime), for its count on the screen
     * (ui/Times.kt, counted); 0 when it is not loading.
     */
    var since by mutableStateOf(0L)
    /**
     * The pace now, seconds of audio a second over about the last PACE seconds (lately), while it
     * transcribes; the finished transcript's is the whole run's (transcribed). The whole run's,
     * while it ran, was slow to show a change: speakers turned off partway, at 20x after 15x, read
     * 17x a minute later (Peter, the S24, 2026-11-18).
     */
    var pace by mutableStateOf(0.0)
    /**
     * (seconds spent, seconds of audio done) at each chunk, back to PACE seconds ago, and before
     * the first the work's start, (0, 0): two chunks that come together are then reckoned from
     * there, where from one to the next, 27 s of audio 5 ms apart, the pace read 5424x for a moment
     * (the S24, one.m4a, 2026-11-20).
     */
    private val lately = ArrayDeque<Pair<Double, Double>>()

    /** A chunk done: spent seconds in, audio seconds of the recording transcribed. */
    fun chunk(spent: Double, audio: Double) {
        transcribed = spent
        if (lately.isEmpty()) lately.addLast(0.0 to 0.0)
        lately.addLast(spent to audio)
        while (lately.size > 2 && spent - lately[1].first >= PACE) lately.removeFirst()
        val (s0, a0) = lately.first()
        pace = if (spent > s0) (audio - a0) / (spent - s0) else 0.0
    }

    /** The finished transcript's JSON, for Engine.format. */
    var transcript by mutableStateOf<String?>(null)
    /** With speakers: the names given, speaker n's at n - 1, "" for Speaker n (Speakers.nameOf). */
    var names by mutableStateOf<List<String>>(emptyList())
    /** With speakers: each one's stretches of speech, for the bar (Speakers.lines). */
    var stretches by mutableStateOf<List<Stretch>>(emptyList())
    /**
     * Whether this run finds the speakers as it goes, the switch on and their model here
     * (TranscribeService), so that the strip keeps the bar's place from the start.
     */
    var diarizing by mutableStateOf(false)
    /**
     * Its speakers hidden by the Speakers button on the transcript, kept with it (recent.rs,
     * hidden): this transcript's alone, never the start screen's switch (Speakers.on), which
     * decides whether a new transcription finds them.
     */
    var hidden by mutableStateOf(false)
    /** A video's frame rate, for times in frames; 0 for audio. */
    var fps by mutableStateOf(0.0)
    /** Opened from the recent list, not transcribed in this run. */
    var reopened by mutableStateOf(false)
    /**
     * Why its recording does not play (app.js, audioWhy), and whether Locate… can find it again.
     */
    var why by mutableStateOf<String?>(null)
    var locate by mutableStateOf(false)
    /**
     * A recording whose transcription the NPU failed (again), for the screen to keep as it keeps
     * one opened before there was a model, and to transcribe once its model is here.
     */
    var resume by mutableStateOf<Uri?>(null)

    /**
     * The model that made it, its catalog name or its file's (Engine.transcribe's model); while it
     * is transcribed, the one it runs with (runs), from its first moment.
     */
    var model by mutableStateOf("")
    /**
     * Whether it was written clean (writtenClean): its stats and Earlier versions say so, and
     * Transcribe again starts on its way.
     */
    var clean by mutableStateOf(false)
    /**
     * The language of its words (transcribe.rs, language_of), "" where it is not known: the one
     * Transcribe again starts on.
     */
    var language by mutableStateOf("")
    /** The passages where the model likely failed (Mark), each a row at its time. */
    var marks by mutableStateOf<List<Mark>>(emptyList())
    /** The transcripts Transcribe again replaced, which Earlier versions switches back to. */
    var earlier by mutableStateOf<List<Earlier>>(emptyList())
    /** The passages of the one shown heard again, for Earlier versions' line under it. */
    var passages by mutableStateOf<List<Passage>>(emptyList())
    /** A passage being heard again (hearAgain): the sheet waits, and nothing else starts. */
    var hearing by mutableStateOf(false)

    /**
     * Transcribe again with the whole recording (MainActivity.again), for the run the service
     * starts next: the catalog model that runs it, in place of the one in use for that run alone,
     * and the transcript it replaces, which is kept in the new one as an earlier version
     * (Engine.keep, again), the language it is told, "" for each chunk's own, whether it finds the
     * speakers: as the transcript showed them, whatever the start screen's switch says (app.js,
     * redoGo), and whether it is written clean, the sheet's Transcript switch, whatever the model
     * menu's says (Models.clean). Read once, by the service, as it starts.
     */
    class Again(
        val model: String,
        val from: String,
        val language: String,
        val speakers: Boolean,
        val clean: Boolean,
    )

    @Volatile var again: Again? = null

    val running: Boolean
        get() = step == "loading" || step == "reading" || step == "transcribing"

    private val main = Handler(Looper.getMainLooper())
    private var handle = 0L
    /** The file the model in handle was loaded from. */
    private var loadedFrom: String? = null
    /** That file and its graph for the NPU, if it was given one: what loaded compares. */
    private var loadedAs: String? = null
    /** What it was loaded for: the model in use, or a run's own, whose NPU's failure is its own. */
    private var loadedUse: Models.Use? = null
    /**
     * The model loaded in an NPU's edition, for the core to hear that a transcription ran on it
     * (ran), which deletes its whole file once the slim one has run.
     */
    private var onNpu: Models.Use? = null

    /** block on the main thread, where the screen reads this state. */
    fun post(block: Transcriber.() -> Unit) {
        main.post { block() }
    }

    fun begin(name: String, uri: Uri?) {
        id = if (uri == null) "" else System.currentTimeMillis().toString()
        this.uri = uri
        this.name = name
        step = "reading"
        done = 0.0
        read = -1.0
        duration = 0.0
        peaks = null
        segments.clear()
        error = null
        transcribed = 0.0
        since = 0L
        pace = 0.0
        lately.clear()
        transcript = null
        names = emptyList()
        stretches = emptyList()
        diarizing = false
        hidden = false
        fps = 0.0
        reopened = false
        why = null
        locate = false
        model = ""
        clean = false
        language = ""
        marks = emptyList()
        earlier = emptyList()
        passages = emptyList()
        Voices.reset()
    }

    /**
     * The run handed on to the model of that name, whose language the recording begins in
     * (TranscribeService): the screen as begin left it, with that model at work. Whether it finds
     * the speakers stays as it is, since they may have been turned off since.
     */
    fun handOn(name: String) {
        model = name
        done = 0.0
        read = -1.0
        duration = 0.0
        peaks = null
        segments.clear()
        transcribed = 0.0
        pace = 0.0
        lately.clear()
    }

    /** Back to the start screen, the transcript let go. */
    fun clear() {
        begin("", null)
        step = ""
    }

    /**
     * The NPU's failure of uri's transcription with a slim model, which has no encoder of its own
     * to go on with, why its words (TranscribeService): its model is in its CPU's edition now, its
     * whole file downloading where it isn't here (npuFailed), and the recording is transcribed
     * again once it is, as the words promise. Its words in a toast, and the start screen, the
     * setup's while the file downloads, with the recording waiting there (resume). On the main
     * thread.
     */
    fun again(uri: Uri, why: String) {
        clear()
        Models.news = why
        resume = uri
    }

    /**
     * A transcript of the recent list (Recents.load's JSON) on the screen again, as it was when it
     * finished (app.js, openRecent), to play from its recording.
     */
    fun reopen(id: String, json: String) {
        val o = JSONObject(json)
        val segs = o.getJSONArray("segments")
        val loud = o.getJSONArray("peaks")
        begin(o.getString("name"), Uri.parse(o.getString("path")))
        this.id = id
        duration = o.getDouble("duration")
        fps = o.optDouble("fps", 0.0)
        peaks = ByteArray(loud.length()) { loud.getInt(it).toByte() }
        segments.addAll(parse(segs))
        names = o.optJSONArray("names").strings()
        stretches = Stretch.parse(o.optJSONArray("stretches"))
        hidden = o.optBoolean("hidden", false)
        transcribed = o.optDouble("transcribed", 0.0)
        model = o.getString("model")
        clean = writtenClean(o)
        language = o.optString("language")
        marks = Mark.parse(o.optJSONArray("marks"))
        earlier = Earlier.parse(o.optJSONArray("earlier"))
        passages = Passage.parse(o.optJSONArray("passages"))
        // what Engine.format takes, as Engine.transcribe gave it
        transcript =
            JSONObject()
                .put("duration", duration)
                .put("complete", true)
                .put("model", o.getString("model"))
                .put("segments", segs)
                .apply {
                    if (names.isNotEmpty()) put("names", JSONArray(names))
                    o.optJSONArray("stretches")?.let { put("stretches", it) }
                    // kept with it through a change to its speakers (Engine.keepSpeakers)
                    o.optString("diarizer").takeIf { it.isNotEmpty() }?.let { put("diarizer", it) }
                    if (hidden) put("hidden", true)
                    // for its JSON: the passages where the model likely failed, and what
                    // made it (format.rs, Made), as the core kept them
                    o.optJSONArray("marks")?.let { put("marks", it) }
                    o.optJSONObject("made")?.let { put("made", it) }
                }
                .toString()
        done = 1.0
        reopened = true
        step = "done"
        // which of its names were recognized, and whose clips there are to play
        Voices.opened(id)
    }

    /** The segments of Engine.transcribe's JSON. */
    fun parse(json: String): List<Seg> = parse(JSONArray(json))

    fun parse(a: JSONArray): List<Seg> {
        return (0 until a.length()).map { i ->
            val s = a.getJSONObject(i)
            val w = s.getJSONArray("words")
            Seg(
                s.getDouble("start"),
                s.getDouble("end"),
                s.getString("text"),
                (0 until w.length()).map { j ->
                    val o = w.getJSONObject(j)
                    Word(
                        o.getString("text"),
                        o.getDouble("start"),
                        o.getDouble("end"),
                        o.optBoolean("glued"),
                    )
                },
                if (s.has("speaker")) s.getInt("speaker") else null,
            )
        }
    }

    /** An array of strings, as a list; none for none. */
    private fun JSONArray?.strings(): List<String> =
        if (this == null) emptyList() else (0 until length()).map { getString(it) }

    /**
     * Whether the model in use is the one loaded, in the edition it is in now, with no update
     * waiting: model puts an update in place and loads the model again, which the screen says as
     * loading, not as reading the audio (TranscribeService).
     */
    @Synchronized
    fun loaded(context: Context, name: String? = null): Boolean {
        if (handle == 0L) return false
        val use = pick(context, name) ?: return false
        val waiting = use.offer?.let { Engine.pending(Models.dir(context).path, it.name) } == true
        return !waiting && loadedAs == key(use)
    }

    /**
     * What a run transcribes with: the model in use (Models.usable), or for Transcribe again the
     * catalog model of that name, where something of it runs here, for that run alone: the model in
     * use stays what it was, and the next run loads it again (model).
     */
    private fun pick(context: Context, name: String?): Models.Use? {
        if (name == null) return Models.usable(context)
        val o = Models.catalog(context).find { it.name == name } ?: return null
        val r = o.runs ?: return null
        return Models.Use(r.model, r.graph, o)
    }

    private fun key(u: Models.Use) = u.file.path + (u.graph?.let { " " + it.path } ?: "")

    /**
     * What a run with chosen transcribes with (pick), as Engine.transcribe names it when it is
     * done: its catalog name, or its file's path for one's own.
     */
    fun runs(context: Context, chosen: String?): String? =
        pick(context, chosen)?.let { it.offer?.name ?: it.file.path }

    /**
     * The file of the model loaded, which a transcription running uses, whichever is in use now.
     */
    val loadedPath: String?
        @Synchronized get() = loadedFrom.takeIf { handle != 0L }

    /**
     * The model loaded from path let go, its file being deleted (Models.delete): the engine maps
     * it, and a deleted file keeps its blocks until it is unmapped. On the main thread with no
     * transcription running, where the handle is in no transcription's hands: begin sets the step
     * there before the transcription's thread starts, and the step leaves running there only once
     * Engine.transcribe has returned (TranscribeService).
     */
    @Synchronized
    fun letGo(path: String) {
        if (handle == 0L || loadedFrom != path) return
        free()
    }

    /**
     * An update of name that checked put in place now (Engine.settle), where the model loaded is
     * another or none: Manage models then shows the new file's size alone, where until name's next
     * load it showed the old file's and the new one's together (958 MB for nano's 479, the Galaxy
     * S24 Ultra, 2026-12-16), and the old file's room comes back. The model loaded keeps its update
     * waiting until its next load (model), a transcription maybe running on it. On the download's
     * thread; synchronized with model, so neither loads name while the other puts it in place.
     */
    @Synchronized
    fun settleIdle(context: Context, name: String) {
        val dir = Models.dir(context).path
        if (!Engine.pending(dir, name)) return
        val files = Models.catalog(context).find { it.name == name }?.files ?: return
        val held = loadedFrom.takeIf { handle != 0L }
        if (held != null && files.any { it.path == held }) return
        try {
            Engine.settle(dir, name)
            Log.i(TAG, "$name: the update in place, the model not loaded")
        } catch (e: IOException) {
            // as model's: the old file stays, and settle is tried at the next load
            Log.w(TAG, "$name: the update not put in place: ${e.message}")
        }
    }

    /**
     * At launch: the updates a run before left waiting, of models no engine holds, put in place
     * (settleIdle) off the main thread, and the list read again: an update of the model loaded
     * waits for its next load, which may not come before the process ends.
     */
    fun settleWaiting(context: Context) {
        val app = context.applicationContext
        val dir = Models.dir(app).path
        val names = Models.offers.map { it.name }.filter { Engine.pending(dir, it) }
        if (names.isEmpty()) return
        thread(name = "settle") {
            names.forEach { settleIdle(app, it) }
            main.post { Models.refresh(app) }
        }
    }

    private fun free() {
        Engine.free(handle)
        handle = 0L
        loadedFrom = null
        loadedAs = null
        loadedUse = null
        onNpu = null
    }

    /**
     * After a transcription (TranscribeService): the model let go once no transcription has used it
     * for IDLE_MS. In the NPU's edition its graph holds DMA buffers that the app's own memory
     * figures don't show, for as long as the process lives: on the Galaxy S24 Ultra, 39 MiB of them
     * before a transcription, 898 MiB after it and 858 MiB a minute after Home (2026-11-04). Read
     * in again, it costs the next transcription 0.8 s (the Galaxy S25 Ultra, chapter 1: 3.71 s
     * against 2.93 s, 2026-11-04). On the main thread, where running is read.
     */
    fun rest() {
        main.removeCallbacks(idle)
        main.postDelayed(idle, IDLE_MS)
    }

    private val idle = Runnable { idleOut() }

    /** rest's model let go, where no transcription has it (letGo). */
    @Synchronized
    private fun idleOut() {
        if (running || hearing || handle == 0L) return
        Log.i(TAG, "the model let go, unused for ${IDLE_MS / 1000} s")
        free()
    }

    /**
     * The model in use (Models), loaded once for the process, and again once another is chosen or
     * it is in another edition, the one before let go: on the transcription's thread, before it
     * starts, where nothing else uses it. An update that checked is put in place first
     * (Engine.settle), the model loaded let go for it: the old file ran until then. In the NPU's
     * edition its encoder is the graph a PC compiled for this chip, which QNN reads in under a
     * second (0.7 s on the Galaxy S24 Ultra, 2026-11-02); one QNN refuses is the NPU's refusal
     * (refuse), and a model whose whole file is here goes on with that file's encoder.
     */
    @Synchronized
    fun model(context: Context, chosen: String? = null): Long {
        // the chip, for the edition, where the launch's question of it has not come back
        Editions.chipNow(context)
        val dir = Models.dir(context).path
        var use = pick(context, chosen) ?: throw IOException(context.getString(R.string.no_model))
        val name = use.offer?.name
        if (name != null && Engine.pending(dir, name)) {
            if (handle != 0L) free()
            try {
                Engine.settle(dir, name)
                Log.i(TAG, "$name: the update in place")
            } catch (e: IOException) {
                // the old file runs on, and settle is tried at the next load
                Log.w(TAG, "$name: the update not put in place: ${e.message}")
            }
            val app = context.applicationContext
            main.post { Models.refresh(app) }
            use = pick(context, chosen) ?: throw IOException(context.getString(R.string.no_model))
        }
        if (handle != 0L && loadedAs != key(use)) free()
        if (handle == 0L) {
            // for adb's logcat: what a load costs, which the screen says as loading
            val began = SystemClock.elapsedRealtime()
            handle = Engine.load(use.file.path)
            Log.i(
                TAG,
                "${use.file.name} loaded in %.2f s"
                    .format((SystemClock.elapsedRealtime() - began) / 1000.0),
            )
            loadedFrom = use.file.path
            loadedAs = key(use)
            loadedUse = use
            val graph = use.graph
            val o = use.offer
            if (graph != null && o != null)
                try {
                    val s =
                        Engine.npu(
                            handle,
                            graph.path,
                            Editions.libs(context),
                            Editions.device(context),
                        )
                    Log.i(TAG, "the NPU's graph for ${o.name} in %.2f s".format(s))
                    onNpu = use
                } catch (e: IOException) {
                    val refused = refuse(context, use, e.message ?: "")
                    val whole = o.whole.file
                    // the whole model's encoder runs it, as its CPU's edition,
                    // said so in a toast; a slim model has none, and its
                    // transcription waits for the whole file (again)
                    if (!whole.isFile) {
                        free()
                        throw NpuFailed(failed(context, refused, o.name))
                    }
                    if (refused) {
                        val app = context.applicationContext
                        main.post { Models.news = Editions.cpuWords(app) }
                    }
                    if (use.file != whole) {
                        free()
                        handle = Engine.load(whole.path)
                        loadedFrom = whole.path
                    }
                    loadedAs = whole.path
                }
        }
        return handle
    }

    /**
     * Transcribe again for a passage (the desktop's main.rs, transcribe_passage): the words of m
     * heard again by the catalog model named, told language where it is not "" (a model that takes
     * one), on a thread of its own, the model loaded for it as for a run (model); the transcript
     * kept with the one before as an earlier version (Engine.hearAgain), and shown in its place. A
     * mark is a minute or two, a few seconds' work, so the sheet waits for it (hearing). done hears
     * how it went, on the main thread: null, or what went wrong.
     */
    fun hearAgain(
        context: Context,
        m: Mark,
        name: String,
        language: String,
        done: (Throwable?) -> Unit,
    ) {
        val app = context.applicationContext
        val (id, uri, file) = Triple(id, uri, this.name)
        hearing = true
        main.removeCallbacks(idle)
        thread(name = "passage") {
            val r = runCatching {
                val handle = model(app, name)
                // its recording as it was kept (audiocache.rs), else read again: its copy where it
                // was shared, or the document; none to read leaves the kept samples alone to go by
                val copy = Recents.copyOf(app, id)
                val pfd =
                    if (copy.isFile)
                        ParcelFileDescriptor.open(copy, ParcelFileDescriptor.MODE_READ_ONLY)
                    else uri?.let { u -> runCatching { readable(app, u) }.getOrNull() }
                val kept = uri?.let { Recents.kept(app, id, it) }
                pfd.use {
                    Engine.hearAgain(
                        handle,
                        it?.fd ?: -1,
                        file,
                        kept,
                        Recents.data(app),
                        id,
                        m.start,
                        m.end,
                        language,
                    )
                }
            }
            main.post {
                hearing = false
                r.onSuccess {
                    reopen(id, it)
                    Recents.refresh(app)
                }
                if (r.isFailure) Log.w(TAG, "hearing $id again", r.exceptionOrNull())
                done(r.exceptionOrNull())
                rest()
            }
        }
    }

    /**
     * An earlier version shown in place of the one shown, that one kept where it was
     * (Engine.useVersion), off the main thread; done as hearAgain's.
     */
    fun useVersion(context: Context, n: Int, done: (Throwable?) -> Unit) {
        val app = context.applicationContext
        val id = id
        thread(name = "version") {
            val r = runCatching { Engine.useVersion(Recents.data(app), id, n) }
            main.post {
                r.onSuccess {
                    reopen(id, it)
                    Recents.refresh(app)
                }
                done(r.exceptionOrNull())
            }
        }
    }

    /**
     * A transcription finished with words, on its thread: with the NPU's edition loaded, the core
     * hears so (Engine.ran), and the whole file goes where the slim one ran it. The NPU failing a
     * chunk before then, the whole file is still here for the CPU's edition to go on with. Not the
     * whole file loaded with a graph: its encoder runs a chunk the NPU fails without saying so
     * (core/encoder.c), so a transcription with it proves nothing, and the core keeps the file.
     */
    @Synchronized
    fun ran(context: Context) {
        val u = onNpu ?: return
        val o = u.offer ?: return
        val edition = u.edition ?: return
        if (handle == 0L || loadedFrom != u.file.path) return
        onNpu = null
        if (Engine.ran(Models.dir(context).path, o.name, edition, u.file.path)) {
            Log.i(TAG, "${o.name}: the whole file deleted, the NPU's edition in its place")
            val app = context.applicationContext
            main.post { Models.refresh(app) }
        }
    }

    /**
     * A transcription's failure on the NPU with the slim model, which has no encoder of its own to
     * go on with (Engine.transcribe's npu.failed), for why: the model let go, its failure the NPU's
     * (refuse), the model in use or one the run had in its place (Transcribe again's, or a
     * language's own). Its words, for again. On the transcription's thread.
     */
    @Synchronized
    fun npuFailed(context: Context, why: String): String {
        val u = loadedUse ?: Models.usable(context)
        if (handle != 0L) free()
        return failed(context, u?.graph != null && refuse(context, u, why), u?.offer?.name)
    }

    /**
     * What a slim model's failure on the NPU says: that the NPU can't run the model, and the
     * processor can after the whole file's download, the core's view of it after the refusal; or
     * for a graph that wasn't the catalog's, that it is damaged, as Manage models then offers the
     * catalog's.
     */
    private fun failed(context: Context, refused: Boolean, name: String?): String {
        if (!refused) return context.getString(R.string.model_file_damaged)
        val bytes = Models.catalog(context).find { it.name == name }?.bytes ?: 0
        return Editions.cpuGetWords(context, bytes)
    }

    /**
     * The NPU's refusal of u's graph (Engine.npu), or its failure in a transcription
     * (Engine.transcribe's npu.failed), for why, told to the core (Engine.refuse): the graph
     * deleted, and where it was the catalog's the refusal recorded for this system and build, the
     * model then the CPU's edition. Nothing downloads by itself: without the whole file, Manage
     * models and the setup screen offer it, and the recording waits for it (again). Not tried
     * twice: no failure of QNN's has been seen to pass. Whether it was the catalog's graph refused.
     * Any thread.
     */
    private fun refuse(context: Context, u: Models.Use, why: String): Boolean {
        val o = u.offer ?: return false
        val edition = u.edition ?: return false
        val app = context.applicationContext
        val refused =
            try {
                Engine.refuse(Models.dir(app).path, o.name, edition, Editions.device(app), why)
            } catch (e: IOException) {
                Log.w(TAG, "the NPU's refusal of ${o.name} not recorded: ${e.message}")
                false
            }
        Log.w(
            TAG,
            "the NPU's graph for ${o.name}${if (refused) "" else ", not the catalog's"}: $why",
        )
        main.post { Models.refresh(app) }
        return refused
    }

    private const val TAG = "piquito"
    private const val IDLE_MS = 30_000L

    /** the seconds the pace while it runs is reckoned over */
    private const val PACE = 10.0
}
