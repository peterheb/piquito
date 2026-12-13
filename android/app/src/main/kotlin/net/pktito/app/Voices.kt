package net.pktito.app

import android.content.Context
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import org.json.JSONArray
import org.json.JSONObject

/**
 * Speakers recognized across recordings (PKT-48), as the desktop's window has them (ui/app.js,
 * voices; src-tauri/src/voices.rs is the store, the same on every platform). A speaker named by
 * hand is a saved person; the speakers of a new transcript are heard once it is kept (hear), and
 * one who is a saved person has that name, marked as recognized until it is given by hand. No
 * question is asked first: it is on, and Saved speakers' switch turns it off. Nothing here leaves
 * the phone.
 *
 * The store's reads and writes run on Speakers.keeper, in order with the recent list's writes of a
 * transcript's speakers.
 */
object Voices {
    private const val TAG = "pktito"
    private const val SEEN = "recognized_seen"

    /**
     * One voice of a person's (voices.rs, ListedVoice): whether its clip is there to play, and the
     * file it was saved from, while that transcript is on the recent list.
     */
    class Voice(val id: String, val audio: Boolean, val file: String)

    /**
     * A saved person (voices.rs, Listed): the transcripts on the recent list they speak in, and
     * their voices, the one saved first first.
     */
    class Person(val id: String, val name: String, val transcripts: Int, val voices: List<Voice>)

    /**
     * A transcript's names as the voices changed them (voices.rs, Renamed): the whole list, and the
     * speakers whose names were recognized.
     */
    class Renamed(val recent: String, val names: List<String>, val proposed: List<Int>)

    /** whether this build recognizes speakers at all */
    var offered by mutableStateOf(false)
        private set

    var on by mutableStateOf(true)
        private set

    var people by mutableStateOf<List<Person>>(emptyList())
        private set

    /**
     * Of the transcript on the screen: the speakers whose names were recognized, not given by hand.
     */
    var proposed by mutableStateOf<List<Int>>(emptyList())
        private set

    /** And those with a clip to play. */
    var heard by mutableStateOf<List<Int>>(emptyList())
        private set

    /**
     * The transcript whose speakers are being heard (hear): its clips embedded and matched with the
     * saved people, seconds after the transcript is shown, during which a rename waits its turn on
     * the keeper. The screen says so ("the app just appears hung"). "" for none.
     */
    var hearing by mutableStateOf("")
        private set

    /** And the saved voices made ready for a new embedder first, once (Engine.updating). */
    var updating by mutableStateOf(false)
        private set

    /** The line that says what the mark means was answered, Got it, once. */
    var seen by mutableStateOf(false)
        private set

    /** Saved speakers is up (MainActivity). */
    var showing by mutableStateOf(false)

    private val main = Handler(Looper.getMainLooper())
    private var app: Context? = null

    private fun prefs(context: Context) =
        context.getSharedPreferences("pktito", Context.MODE_PRIVATE)

    /** At launch: whether the line was answered, and the people. */
    fun load(context: Context) {
        app = context.applicationContext
        seen = prefs(context).getBoolean(SEEN, false)
        refresh()
    }

    fun gotIt() {
        seen = true
        app?.let { prefs(it).edit().putBoolean(SEEN, true).apply() }
    }

    private fun ints(a: JSONArray?): List<Int> =
        if (a == null) emptyList() else (0 until a.length()).map { a.getInt(it) }

    private fun strings(a: JSONArray?): List<String> =
        if (a == null) emptyList() else (0 until a.length()).map { a.getString(it) }

    /** Saved speakers as the core lists them (Engine.voices). */
    private class Listed(val offered: Boolean, val on: Boolean, val people: List<Person>)

    private fun listed(app: Context): Listed? = runCatching {
        val o = JSONObject(Engine.voices(Recents.data(app)))
        val a = o.getJSONArray("people")
        Listed(
            o.getBoolean("offered"),
            o.getBoolean("on"),
            (0 until a.length()).map { i ->
                val p = a.getJSONObject(i)
                val v = p.getJSONArray("voices")
                Person(
                    p.getString("id"),
                    p.getString("name"),
                    p.getInt("transcripts"),
                    (0 until v.length()).map { k ->
                        val s = v.getJSONObject(k)
                        Voice(s.getString("id"), s.getBoolean("audio"), s.getString("file"))
                    },
                )
            },
        )
    }
        .onFailure { Log.w(TAG, "the saved speakers", it) }
        .getOrNull()

    private fun took(l: Listed) {
        offered = l.offered
        on = l.on
        people = l.people
    }

    /** The state as the pictures of the screens have it (Shots), which have no store to read. */
    internal fun preview(
        people: List<Person> = emptyList(),
        proposed: List<Int> = emptyList(),
        heard: List<Int> = emptyList(),
        on: Boolean = true,
    ) {
        offered = true
        this.on = on
        this.people = people
        this.proposed = proposed
        this.heard = heard
    }

    /** What a change changed of the transcripts' names ({"changed"}). */
    internal fun changed(json: String): List<Renamed> {
        val a = JSONObject(json).optJSONArray("changed") ?: return emptyList()
        return (0 until a.length()).map { i ->
            val r = a.getJSONObject(i)
            Renamed(
                r.getString("recent"),
                strings(r.optJSONArray("names")),
                ints(r.optJSONArray("proposed")),
            )
        }
    }

    /**
     * The people, read again: at launch, when Saved speakers or a speaker's card opens, and after a
     * change.
     */
    fun refresh() {
        val app = app ?: return
        Speakers.keeper.execute {
            val l = listed(app) ?: return@execute
            main.post { took(l) }
        }
    }

    /** The transcript on the screen let go. */
    fun reset() {
        proposed = emptyList()
        heard = emptyList()
    }

    /**
     * Transcript id on the screen again: which of its names were recognized, and whose clips there
     * are to play; two of its speakers recognized as one person are joined, as they are when the
     * names come.
     */
    fun opened(id: String) {
        val app = app ?: return
        if (id.isEmpty()) return
        Speakers.keeper.execute {
            val h =
                runCatching { JSONObject(Engine.heard(Recents.data(app), id)) }.getOrNull()
                    ?: return@execute
            val (clips, names) =
                ints(h.optJSONArray("speakers")) to ints(h.optJSONArray("proposed"))
            main.post {
                if (Transcriber.id != id) return@post
                proposed = names
                heard = clips
                Speakers.joinRecognized(app, names)
            }
        }
    }

    /**
     * Transcript id's speakers heard, once it is kept: its clips embedded and kept, which takes
     * seconds, and each speaker recognized. The names come to the screen if it is still there. On
     * the thread that calls it, which a transcription's is (TranscribeService), so that the service
     * holds the phone awake for it and the next transcription's clips do not take these ones'
     * place; a find's goes through the keeper (Speakers.find).
     */
    fun hear(context: Context, id: String) {
        if (id.isEmpty()) return
        val app = context.applicationContext
        val began = SystemClock.elapsedRealtime()
        val data = Recents.data(app)
        main.post {
            hearing = id
            updating = false
        }
        val work =
            Speakers.keeper.submit<Triple<Renamed?, JSONObject?, Listed?>> {
                val once = runCatching { JSONObject(Engine.updating(data)).optBoolean("updating") }
                if (once.getOrDefault(false)) main.post { if (hearing == id) updating = true }
                val named = runCatching {
                    val o = JSONObject(Engine.hear(data, Models.dir(app).path, id))
                    if (o.has("names"))
                        Renamed(
                            id,
                            strings(o.optJSONArray("names")),
                            ints(o.optJSONArray("proposed")),
                        )
                    else null
                }
                    .onFailure { Log.w(TAG, "hearing the speakers of $id", it) }
                    .getOrNull()
                val h = runCatching { JSONObject(Engine.heard(data, id)) }.getOrNull()
                Triple(named, h, listed(app))
            }
        val got = runCatching { work.get() }.getOrNull()
        if (got == null) {
            main.post { if (hearing == id) hearing = "" }
            return
        }
        val (named, h, l) = got
        val clips = ints(h?.optJSONArray("speakers"))
        Log.i(
            TAG,
            "speakers: heard ${clips.size}, recognized ${named?.proposed?.size ?: 0}, %.1f s"
                .format((SystemClock.elapsedRealtime() - began) / 1000.0),
        )
        main.post {
            if (hearing == id) hearing = ""
            if (l != null) took(l)
            if (Transcriber.id != id) return@post
            heard = clips
            if (named != null) apply(app, listOf(named))
        }
    }

    /**
     * The names a change to the saved speakers gave the transcript on the screen (the desktop's
     * "voices" event): shown, and two speakers recognized as one person joined.
     */
    fun apply(context: Context, changed: List<Renamed>) {
        val t = Transcriber
        if (t.id.isEmpty() || t.transcript == null) return
        val r = changed.lastOrNull { it.recent == t.id } ?: return
        Speakers.show(r.names)
        proposed = r.proposed
        Speakers.joinRecognized(context, r.proposed)
    }

    /** Whether speaker n's name is a recognized one. */
    fun recognized(n: Int): Boolean = n in proposed

    /** Speaker n named by hand: the name is theirs now, not a recognized one. */
    fun named(n: Int) {
        proposed = proposed.filter { it != n }
    }

    /**
     * A change to the store, off the main thread, then the people again and the screen's transcript
     * with what it changed.
     */
    private fun change(work: (data: String) -> List<Renamed>) {
        val app = app ?: return
        Speakers.keeper.execute {
            runCatching {
                val changed = work(Recents.data(app))
                val l = listed(app)
                main.post {
                    if (l != null) took(l)
                    apply(app, changed)
                }
            }
                .onFailure { Log.w(TAG, "saved speakers", it) }
        }
    }

    /**
     * Recognizing turned on or off: off, no new transcript's speakers are heard or recognized, and
     * the names and the people stay as they are; on again, the speakers heard before are
     * recognized.
     */
    fun set(value: Boolean) {
        on = value
        change { changed(Engine.voicesOn(it, value)) }
    }

    /** A person renamed; to another person's name, the two are one, with the voices of both. */
    fun rename(person: Person, name: String) {
        val v = name.trim()
        if (v.isEmpty() || v == person.name) return
        change { changed(Engine.voiceRename(it, person.id, v)) }
    }

    fun forget(person: Person) {
        Clips.stop()
        change { changed(Engine.voiceForget(it, person.id)) }
    }

    /** One voice of a person's several let go: it was someone else's. */
    fun remove(voice: Voice, of: Person) {
        Clips.stop()
        change {
            Engine.voiceRemove(it, of.id, voice.id)
            emptyList()
        }
    }

    /**
     * Every saved voice forgotten, and each transcript's clips; the names stay in the transcripts,
     * as text.
     */
    fun forgetAll() {
        Clips.stop()
        val id = Transcriber.id
        change {
            Engine.voicesDeleteAll(it)
            emptyList()
        }
        if (id.isNotEmpty()) opened(id)
    }

    /**
     * Names like the one being typed, for a name field (app.js, namesLike): those that begin with
     * it, then those with a later word that does; a few, and none before a letter is typed, so that
     * a field is a field and not a list.
     */
    fun like(typed: String, names: List<String>, most: Int = 4): List<String> {
        val q = typed.trim().lowercase()
        if (q.isEmpty()) return emptyList()
        val begins = ArrayList<String>()
        val word = ArrayList<String>()
        for (name in names) {
            val k = name.lowercase()
            if (k == q) continue
            if (k.startsWith(q)) begins.add(name)
            else if (k.split(Regex("\\s+")).any { it.startsWith(q) }) word.add(name)
        }
        return (begins + word).take(most)
    }

    /** The saved person called name, other than person: renaming person to it makes the two one. */
    fun other(name: String, than: Person): Person? {
        val v = name.trim()
        return people.firstOrNull { it.id != than.id && it.name.equals(v, true) }
    }

    /** A saved voice's clip, where it is (Clips.toggle's read, off the main thread). */
    fun voiceWav(voice: String): String? {
        val app = app ?: return null
        return runCatching {
            JSONObject(Engine.voiceWav(Recents.data(app), voice)).getString("path")
        }
            .getOrNull()
    }

    /** Speaker n's clip of transcript id, as they were heard in it. */
    fun heardWav(id: String, n: Int): String? {
        val app = app ?: return null
        return runCatching {
            JSONObject(Engine.heardWav(Recents.data(app), id, n)).getString("path")
        }
            .getOrNull()
    }
}

/**
 * A speaker's clip playing: a saved voice's, or a speaker's of the transcript on the screen as they
 * were heard in it (a few seconds, WAV), one at a time, the recording's own player paused for it.
 */
object Clips {
    /** what plays, by its key ("voice 12", "heard 3"); null while none does */
    var playing by mutableStateOf<String?>(null)
        private set

    private var player: MediaPlayer? = null
    private val main = Handler(Looper.getMainLooper())

    /**
     * key's clip played, or stopped where it is the one playing; path reads where it is, off the
     * main thread.
     */
    fun toggle(context: Context, key: String, path: () -> String?) {
        if (playing == key) return stop()
        stop()
        playing = key
        val app = context.applicationContext
        Speakers.keeper.execute {
            val at = path()
            main.post {
                if (playing != key) return@post
                val p = at?.let {
                    runCatching {
                        MediaPlayer().apply {
                            setAudioAttributes(
                                AudioAttributes.Builder()
                                    .setUsage(AudioAttributes.USAGE_MEDIA)
                                    .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                                    .build()
                            )
                            setDataSource(it)
                            prepare()
                        }
                    }
                        .getOrNull()
                }
                if (p == null) {
                    playing = null
                    return@post
                }
                Player.pause(app)
                p.setOnCompletionListener { stop() }
                player = p
                p.start()
            }
        }
    }

    fun stop() {
        player?.let {
            runCatching { it.stop() }
            it.release()
        }
        player = null
        playing = null
    }
}
