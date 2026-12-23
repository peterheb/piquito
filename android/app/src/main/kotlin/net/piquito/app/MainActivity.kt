package net.piquito.app

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.ApplicationInfo
import android.content.pm.LabeledIntent
import android.content.pm.PackageManager
import android.media.AudioManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Parcelable
import android.os.SystemClock
import android.provider.OpenableColumns
import android.system.Os
import android.util.Log
import android.view.KeyEvent
import android.view.accessibility.AccessibilityManager
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.exclude
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import androidx.core.content.IntentCompat
import androidx.core.os.BundleCompat
import java.io.File
import java.util.Locale
import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import net.piquito.app.ui.About
import net.piquito.app.ui.AddModel
import net.piquito.app.ui.AgainActions
import net.piquito.app.ui.AgainSheet
import net.piquito.app.ui.Confirm
import net.piquito.app.ui.DOT
import net.piquito.app.ui.Finder
import net.piquito.app.ui.Follow
import net.piquito.app.ui.Keys
import net.piquito.app.ui.Manage
import net.piquito.app.ui.ManageActions
import net.piquito.app.ui.ModelButton
import net.piquito.app.ui.Opened
import net.piquito.app.ui.PiquitoTheme
import net.piquito.app.ui.Ready
import net.piquito.app.ui.ReadyActions
import net.piquito.app.ui.STEADY
import net.piquito.app.ui.Said
import net.piquito.app.ui.SavedSpeakers
import net.piquito.app.ui.SelectLanguage
import net.piquito.app.ui.Setup
import net.piquito.app.ui.SetupActions
import net.piquito.app.ui.Side
import net.piquito.app.ui.Sound
import net.piquito.app.ui.SpeakerCard
import net.piquito.app.ui.SpeakersView
import net.piquito.app.ui.TellApart
import net.piquito.app.ui.Timebase
import net.piquito.app.ui.Toast
import net.piquito.app.ui.UndoToast
import net.piquito.app.ui.Work
import net.piquito.app.ui.WorkActions
import net.piquito.app.ui.byFinger
import net.piquito.app.ui.clock
import net.piquito.app.ui.findIn
import net.piquito.app.ui.firstTurns
import net.piquito.app.ui.heardIn
import net.piquito.app.ui.itemIn
import net.piquito.app.ui.pk
import net.piquito.app.ui.shownRows
import net.piquito.app.ui.stepped
import net.piquito.app.ui.turnsOf
import net.piquito.app.ui.versionRows

/**
 * The settings' file, shared_prefs/pktito.xml: its name before 1.0, kept, as renaming it would lose
 * the settings in it; backup_rules.xml and data_extraction_rules.xml name it too.
 */
const val PREFS = "pktito"

/**
 * The screen, the desktop window's: choose a speech model and download it, open a recording, watch
 * its transcript come, play it, and copy, share or save it, and open it again from the recent list.
 * The system's pickers grant the one document picked and the one saved, as Open with and Share
 * grant theirs, so the app asks for no access to files; the work is TranscribeService's, and a
 * download's Downloads'.
 */
class MainActivity : ComponentActivity() {
    private val open =
        registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
            if (uri != null) {
                Recents.hold(this, uri)
                start(uri)
            }
        }
    private val notify = registerForActivityResult(ActivityResultContracts.RequestPermission()) {}
    // a .pkf has no type of its own to ask for
    private val pickModel =
        registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
            if (uri != null) ownFile(uri)
        }
    private val create =
        registerForActivityResult(CreateText) { uri -> if (uri != null) write(uri) }
    // Locate…: the transcript's recording, picked again where it is now,
    // if it is the one transcribed (Recents.relink); the player then loads it
    private val locate =
        registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
            val id = Transcriber.id
            if (uri == null || id.isEmpty()) return@registerForActivityResult
            if (Recents.relink(this, id, uri)) {
                Transcriber.why = null
                Transcriber.locate = false
                Transcriber.uri = uri
            } else toast = getString(R.string.play_not_it)
        }

    private val prefs by lazy { getSharedPreferences(PREFS, MODE_PRIVATE) }
    /** Share's choice, and Ctrl+S's: each sentence's time before it in .txt and .md. */
    private var times by mutableStateOf(false)
    /** The strip's choice of how times are written, the video's own rate aside. */
    private var base by mutableStateOf(Timebase())
    private var toast by mutableStateOf<String?>(null)
    /** An edit of the speakers that Undo takes back, and what its toast says (Speakers). */
    private var undo by mutableStateOf<Pair<String, Speakers.Before>?>(null)
    /**
     * what was last said to a screen reader (ui/Controls.kt, Said), and its count, for a new one
     */
    private var said by mutableStateOf<Pair<Int, String>?>(null)

    private fun say(text: String) {
        said = (said?.first ?: 0) + 1 to text
    }

    /** the last change undo was, kept past its toast for the Speakers menu (SpeakersView.undo) */
    private var last by mutableStateOf<Pair<String, Speakers.Before>?>(null)
    /** The speaker whose card is up (SpeakerCard). */
    private var renaming by mutableStateOf<Int?>(null)
    /**
     * The speaker model's download, asked about: for the start screen's switch (Speakers.on), or
     * for the Speakers button on a transcript, which finds that transcript's once it is here.
     */
    private var askSpeakers by mutableStateOf<SpeakerAsk?>(null)
    /** The speaker model downloading for the button on a transcript: find its speakers after. */
    private var findAfter by mutableStateOf(false)
    /** About is up, over the start screen. */
    private var about by mutableStateOf(false)
    /** Manage models is up, over the screen it was opened from (the model menu's). */
    private var managing by mutableStateOf(false)
    /** Add a model, Manage models' page, up: the system's back returns to Manage models. */
    private var adding by mutableStateOf(false)
    /**
     * Transcribe again's sheet, up (againOpen), from a mark (againMark: its passage first) or from
     * the transcript's menu (null).
     */
    private var againOpen by mutableStateOf(false)
    private var againMark by mutableStateOf<Mark?>(null)
    /**
     * About's version line: the app's, the engine's code for this processor by its name, and the
     * NPU's Hexagon where QNN found one ("69,79,8,1,0" is a V79: Editions.chip), so that a report
     * says what the phone was read as able to run. Asked as About opens, as QNN may not have been
     * asked yet when the app starts (Editions.ask).
     */
    private val version: String
        get() {
            val name = packageManager.getPackageInfo(packageName, 0).versionName ?: ""
            val hexagon = Editions.chip(this)?.split(",")?.getOrNull(1)?.takeIf { it.isNotBlank() }
            val engine =
                Engine.backend().substringBefore(" (") + (hexagon?.let { ", QNN-V$it" } ?: "")
            return getString(R.string.about_version, name, engine)
        }

    /** The format being saved while the system's dialog is up. */
    private var saving: String? = null
    /**
     * What the share sheet's Save file carries back, good for the share it came with alone (share).
     */
    private var shareToken: String? = null
    /**
     * A recording opened or shared before there was a model to transcribe it with, or one the NPU
     * failed before its model's CPU's edition was here (Transcriber.again): transcribed once there
     * is.
     */
    private var waiting by mutableStateOf<Uri?>(null)
    /** The search of the transcript on the screen. */
    private val finder = Finder()

    /** in the language chosen for the app, before Android 13 (Languages) */
    override fun attachBaseContext(base: Context) = super.attachBaseContext(Languages.wrap(base))

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // the version that ran before, then this one in its place, before anything is offered
        Models.launched(this)
        enableEdgeToEdge()
        Downloads.watchNetwork(applicationContext)
        // the volume keys set playback's level while Piquito is in front, playing
        // or not, as a player's do: on a finger's screen they are its only one
        volumeControlStream = AudioManager.STREAM_MUSIC
        times = prefs.getBoolean("times", false)
        base =
            Timebase(
                frames = prefs.getBoolean("frames", false),
                fps = prefs.getFloat("fps", 24f).toDouble(),
                videoRate = prefs.getBoolean("video_rate", true),
            )
        Player.restore(
            prefs.getFloat("speed", 1f).toDouble(),
            prefs.getFloat("volume", 1f).toDouble(),
        )
        saving = savedInstanceState?.getString("saving")
        shareToken = savedInstanceState?.getString("share_token")
        // the files shared before this launch, which their apps have had
        if (savedInstanceState == null) File(cacheDir, SHARED).deleteRecursively()
        about = savedInstanceState?.getBoolean("about") ?: false
        managing = savedInstanceState?.getBoolean("managing") ?: false
        adding = savedInstanceState?.getBoolean("adding") ?: false
        savedInstanceState?.getString("find")?.let(finder::restore)
        waiting = savedInstanceState?.let {
            BundleCompat.getParcelable(it, "waiting", Uri::class.java)
        }
        // a debug build's downloads from where files/model_base says, as the
        // desktop's from PIQUITO_MODEL_BASE (model.rs): a server on the PC
        // through adb reverse, for files models.piquito.net does not serve yet
        if (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0)
            File(filesDir, "model_base")
                .takeIf { it.isFile }
                ?.let { Os.setenv("PIQUITO_MODEL_BASE", it.readText().trim(), true) }
        // and every NPU refusing where files/refuse_npu is there, for a
        // refusal's path on any phone (editions.rs, refusing_for_test)
        if (
            applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE != 0 &&
                File(filesDir, "refuse_npu").isFile
        )
            Os.setenv("PIQUITO_REFUSE_NPU", "1", true)
        // the NPU's chip, for the edition each model downloads in, asked of QNN
        // once a system and build: waited for a second at most, so that the
        // first frame shows the sizes of the edition the phone runs
        Editions.ask(this, 1000)
        Models.refresh(this)
        Transcriber.settleWaiting(this)
        Speakers.load(this)
        Voices.load(this)
        Models.start(this)
        Recents.refresh(this)
        Recents.prune(this)
        // a transcript of the list that was on the screen when Android let the
        // process go, in the background, is there again
        val shown = savedInstanceState?.getString("recent")
        if (shown != null && Transcriber.step.isEmpty() && Recents.items.any { it.id == shown })
            openRecent(shown)
        setContent { PiquitoTheme { App() } }
        if (savedInstanceState == null) opened(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        opened(intent)
    }

    /**
     * A recording opened with Piquito, or shared to it: transcribed, unless one is under way; kept
     * until there is a model, as the desktop keeps files dropped on its setup screen. Or the share
     * sheet's Save file (share), for the transcript shared.
     */
    private fun opened(i: Intent) {
        if (i.action == ACTION_SAVE) {
            val ext = i.getStringExtra(EXTRA_FORMAT)
            val token = i.getStringExtra(EXTRA_TOKEN)
            // the activity is exported, for Open with and Share: the token
            // says this is the sheet the app opened, and for this transcript
            if (
                ext != null &&
                    ext in MIME &&
                    token != null &&
                    token == shareToken &&
                    Transcriber.transcript != null
            ) {
                shareToken = null
                save(ext)
            }
            return
        }
        val uri =
            when (i.action) {
                Intent.ACTION_VIEW -> i.data
                Intent.ACTION_SEND ->
                    IntentCompat.getParcelableExtra(i, Intent.EXTRA_STREAM, Uri::class.java)
                else -> null
            }
        if (uri == null || Transcriber.running) return
        Recents.hold(this, uri)
        if (setup()) {
            waiting = uri
            about = false
        } else start(uri)
    }

    /**
     * Whether the screen is the setup screen's: no model yet, or one coming, by download or from a
     * file, and the speaker models that setup's first model brings (Downloads.withSetup); a graph
     * coming for a model here is Manage models' (Downloads.faster), the speaker models the Speakers
     * switch asks for the work screen's.
     */
    private fun setup() =
        Models.ready == null ||
            (Downloads.state != null &&
                !Downloads.faster &&
                (!Downloads.speakers || Downloads.withSetup)) ||
            Models.copying != null

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("saving", saving)
        outState.putString("share_token", shareToken)
        outState.putBoolean("about", about)
        outState.putBoolean("managing", managing)
        outState.putBoolean("adding", adding)
        outState.putParcelable("waiting", waiting)
        outState.putString("find", finder.query)
        val t = Transcriber
        if (t.step == "done" && Recents.items.any { it.id == t.id })
            outState.putString("recent", t.id)
    }

    // back in front: a model list ranked before the speed probe's answer is ranked again
    override fun onResume() {
        super.onResume()
        Speeds.check()
    }

    // the transcript's audio stops with the screen, but not for a turn or a
    // window's resize, which make the screen anew; the transcription goes on
    override fun onStop() {
        super.onStop()
        if (!isChangingConfigurations) {
            Player.pause(this)
            // a transcript deleted with its Undo still offered goes now, while the app can
            // still do it: one left for later came back if Android ended the app meanwhile
            Recents.letGo(this)
        }
    }

    /**
     * How long a toast with an Undo stays: 6 s, or the longer time the person has asked of Android
     * for anything to be acted on (Accessibility, Time to take action), which a screen reader's
     * user may need to find it.
     */
    private fun undoTime(): Long =
        getSystemService(AccessibilityManager::class.java)
            ?.getRecommendedTimeoutMillis(
                6000,
                AccessibilityManager.FLAG_CONTENT_TEXT or
                    AccessibilityManager.FLAG_CONTENT_CONTROLS,
            )
            ?.toLong() ?: 6000L

    @Composable
    private fun App() {
        val t = Transcriber
        val list = rememberLazyListState()
        // what moves the list besides the reader, and their hand on it
        val follow = remember(list) { Follow(list) }
        val scope = rememberCoroutineScope()
        // a finger's strip has no speaker or slider: the device's volume keys alone
        // (Player.keysOnly)
        val finger = byFinger()
        SideEffect { Player.keysOnly = finger }
        val review = t.step == "done" || t.step == "stopped"
        // who said what (Speakers): those of the transcript in the order they
        // first speak, their names shown with the switch on, one as much as
        // eight: the model may have heard two voices as one, which New
        // speaker puts right. The turns and the bar with
        // one voice too, which shows where it was heard;
        // the formats name no one for one voice (app.js, turnsShown)
        val present by remember { derivedStateOf { Speakers.present(t.segments) } }
        // shown unless the button on the transcript hid them, whatever the
        // start screen's switch
        val spoken = !t.hidden && present.isNotEmpty()
        val turns = spoken
        // the bar: the transcript's turns, the speakers its text shows, a
        // change included (app.js, drawBar)
        val bar by remember {
            derivedStateOf {
                t.segments.mapNotNull { s -> s.speaker?.let { Stretch(s.start, s.end, it) } }
            }
        }
        // a search's matches in the sentences, a finished transcript's only;
        // a speaker found, their turns (Finder.findWho), or with words typed
        // the words' in their sentences alone, while their name shows:
        // switched off, or joined to another by a rename, the search is let go
        val who = finder.who.takeIf { spoken && it in present } ?: 0
        SideEffect { if (finder.who != 0 && who == 0) finder.clear() }
        val hits =
            remember(t.segments, finder.query, who, review, t.segments.size, bar) {
                if (!review) emptyList()
                else if (who != 0 && finder.query.isBlank()) turnsOf(t.segments, who)
                else findIn(t.segments, finder.query, who)
            }
        // Only matches (Finder.only): the rows the list shows, and each row's
        // place in it, -1 for one it doesn't; off again once nothing is sought
        val sought = finder.query.isNotBlank() || who != 0
        SideEffect { if (finder.only && !sought) finder.only = false }
        val view =
            remember(finder.only, sought, hits, finder.query, who, t.segments) {
                if (finder.only && sought) shownRows(t.segments, hits, finder.query, who) else null
            }
        val itemOf = { row: Int -> itemIn(view, row) }

        // the finished transcript's recording, ready to play, its views'
        // index read first where it plays as views; another's let go. Where
        // it cannot be played, the strip says why in its times' place, and
        // Locate… finds it again (the one already loaded, kept through a
        // turn of the screen)
        LaunchedEffect(t.step, t.id, t.uri) {
            if (!review) return@LaunchedEffect Player.release(this@MainActivity)
            val uri = t.uri ?: return@LaunchedEffect
            val key = "${t.id} $uri"
            if (Player.loaded == key) return@LaunchedEffect
            Player.release(this@MainActivity)
            val (id, duration) = t.id to t.duration
            val item = Recents.items.find { it.id == id }
            // each step whole, and its file and index let go here if the
            // transcript was let go while it ran
            val off = NonCancellable + Dispatchers.IO
            val src =
                withContext(off) {
                    Recents.open(this@MainActivity, id, uri, item?.size ?: 0, item?.modified ?: 0)
                }
            val file = src.file
            if (!isActive) return@LaunchedEffect file?.close() ?: Unit
            t.why = src.why
            t.locate = src.locate
            if (file == null) return@LaunchedEffect
            val index = withContext(off) { Engine.viewIndex(file.fd) }
            if (!isActive) {
                file.close()
                if (index != 0L) Engine.viewIndexFree(index)
                return@LaunchedEffect
            }
            Player.load(this@MainActivity, key, file, index, duration) {
                t.why = getString(R.string.play_cant)
                t.locate = false
            }
        }
        // where playback has got to, each frame while it plays
        LaunchedEffect(Player.playing) {
            while (Player.playing) {
                withFrameNanos {}
                Player.tick()
            }
        }
        // the playhead to s, playing on if it was or if play, and the reader
        // with it (Finder.follow)
        val seek = { s: Double, play: Boolean ->
            // nothing plays while the ring has play's place (Speakers.heard)
            Player.seek(this@MainActivity, s, play && !Speakers.finding)
            finder.follow(hits, Player.position, true)
        }
        // the match to be on once the matches or the search change, the
        // playhead taken to it where the search was typed at rest
        // (Finder.settle). Keyed on the search too: two searches that find
        // nothing have the same matches, none, and without a settle between
        // them matches found anew for another reason, a change of speaker,
        // would count as typed
        LaunchedEffect(hits, finder.query, finder.who) {
            finder.settle(
                hits,
                Player.position,
                if (Player.playing) null else { s -> seek(s, false) },
            )
        }
        // the match playback passes, the reader with it (Finder.follow)
        LaunchedEffect(hits) {
            snapshotFlow { Player.position }.collect { finder.follow(hits, it, false) }
        }
        // the transcript's end followed as it comes, for a reader who was
        // there before (Follow.atEnd) and has no hand on the list; finished,
        // it starts at its top (ui/app.js, appendSegs, buildMain)
        LaunchedEffect(follow) { snapshotFlow { list.layoutInfo }.collect(follow::drawn) }
        LaunchedEffect(t.segments.size) {
            if (t.running && t.segments.isNotEmpty() && follow.atEnd && !follow.hands)
                follow.scroll { animateScrollToItem(t.segments.size - 1) }
        }
        LaunchedEffect(review, t.id) {
            if (review) list.scrollToItem(0)
        }
        // the row playing kept in sight, for a reader still with it (Follow.playing)
        val current =
            if (Player.playing) t.segments.indexOfLast { it.start <= Player.position + 1e-3 }
            else -1
        // with only the matches shown, followed through those alone
        LaunchedEffect(current) {
            val item = itemOf(current)
            if (current < 0 || item >= 0) follow.playing(item)
        }
        // each move to a match brought into sight, its row a third of the way
        // down (app.js, goHit). After the row playing's: a step or a tick
        // while it plays moves both, and this scroll, the later, takes the
        // list from that one, which would have left the row at the top
        LaunchedEffect(finder.moved) {
            follow.moved()
            val h = hits.getOrNull(finder.at) ?: return@LaunchedEffect
            val item = itemOf(h.row)
            if (item < 0) return@LaunchedEffect
            val info = list.layoutInfo
            val row = info.visibleItemsInfo.firstOrNull { it.index == item }
            if (
                row == null ||
                    row.offset < info.viewportStartOffset ||
                    row.offset + row.size > info.viewportEndOffset
            )
                follow.scroll { animateScrollToItem(item, -info.viewportSize.height / 3) }
            finder.show()
        }
        // up for 2 s, or a second for each 20 characters of a longer toast,
        // about the pace it is read at (iOS's AppState.say)
        LaunchedEffect(toast) {
            toast?.let {
                delay(maxOf(2000L, it.length * 50L))
                toast = null
            }
        }
        // another transcript, or this one again: the last change no longer to undo
        LaunchedEffect(Transcriber.id) { last = null }
        LaunchedEffect(undo) {
            if (undo != null) {
                delay(undoTime())
                undo = null
            }
        }
        // gone 8 s after it is said, so that TalkBack moving through the screen does not meet it
        LaunchedEffect(said) {
            if (said != null) {
                delay(8000)
                said = null
            }
        }
        // A transcription said to a screen reader as it goes (app.js, tell), which the ring's
        // percentage did only to one who went to it: its start; 25, 50 and 75%, each at least
        // 20 s after the last thing said, so that a short one says little more than its start
        // and end and a long one about every quarter; and its end, finished or failed, but not
        // stopped, which the person did. A transcript opened again is done without running.
        LaunchedEffect(Unit) {
            var was = Transcriber.step
            var told = 0
            var at = 0L
            fun running(step: String) =
                step == "loading" || step == "reading" || step == "transcribing"
            snapshotFlow { Transcriber.step to Transcriber.done }
                .collect { (step, done) ->
                    val now = SystemClock.elapsedRealtime()
                    val name = Transcriber.name
                    when {
                        running(step) && !running(was) -> {
                            say(getString(R.string.say_transcribing, name))
                            told = 0
                            at = now
                        }
                        running(was) && step == "done" -> say(getString(R.string.say_done, name))
                        running(was) && step == "error" -> say(getString(R.string.say_failed, name))
                        step == "transcribing" -> {
                            val q = (done * 4).toInt().coerceAtMost(3)
                            if (q > told && now - at >= 20_000) {
                                told = q
                                at = now
                                say(getString(R.string.say_part, q * 25))
                            }
                        }
                    }
                    was = step
                }
        }
        // a deleted transcript's Undo, as long, and then the transcript gone for good
        LaunchedEffect(Recents.parting) {
            val gone = Recents.parting ?: return@LaunchedEffect
            delay(undoTime())
            if (Recents.parting === gone) Recents.letGo(this@MainActivity)
        }
        // the speaker model downloaded for the button on a transcript: the
        // speakers of the transcript shown found, where it has none (app.js,
        // diarizerDownload). One downloaded for the start screen's switch
        // finds none: the switch is for the next transcription
        val diarizer = Speakers.offer?.have == true
        var hadDiarizer by remember { mutableStateOf(diarizer) }
        LaunchedEffect(diarizer) {
            if (diarizer && !hadDiarizer && findAfter && review && present.isEmpty())
                Speakers.find(this@MainActivity) { toast = it }
            if (diarizer) findAfter = false
            hadDiarizer = diarizer
        }
        // a model downloaded, said so
        LaunchedEffect(Models.news) {
            Models.news?.let {
                toast = it
                Models.news = null
            }
        }
        // a recording the NPU failed, waiting for its model's CPU's edition as
        // one opened before there was a model waits (Transcriber.again)
        LaunchedEffect(t.resume) {
            t.resume?.let {
                waiting = it
                t.resume = null
            }
        }
        // the recording that waited for a model, once there is one
        val setup = setup()
        // the catalog ranked for languages on this phone, for the screens that list models:
        // anew for each answer of the speed probe's (Speeds), which their lists key on; the
        // count looked at as one opens
        val speeds = Speeds.generation
        val rank: (List<String>) -> List<Ranked> =
            remember(speeds) { { langs -> Models.ranked(this@MainActivity, langs) } }
        LaunchedEffect(setup, managing, adding, againOpen) { Speeds.check() }
        LaunchedEffect(setup, waiting) {
            val w = waiting
            if (!setup && w != null && t.step.isEmpty()) {
                waiting = null
                start(w)
            }
        }
        BackHandler(enabled = t.step.isNotEmpty() && !t.running) { back() }
        // a search is let go before the transcript is
        BackHandler(enabled = t.step.isNotEmpty() && finder.searching) { finder.clear() }
        // the field holding the keys with nothing sought: Back lets go of it, not of the transcript
        BackHandler(enabled = t.step.isNotEmpty() && finder.typing && !finder.searching) {
            finder.keys = Keys.Drop
        }
        BackHandler(enabled = about) { about = false }
        BackHandler(enabled = adding) { adding = false }

        // Clear's question, held here for both layouts (ReadyActions.asking) and saved with the
        // activity, which a fold makes anew
        var askingClear by rememberSaveable { mutableStateOf(false) }
        val readyActions =
            ReadyActions(
                choose = { open.launch(MEDIA) },
                about = { about = true },
                // another of the side's rows: the transcript open let go first
                open = { id ->
                    if (t.step.isNotEmpty()) leave()
                    openRecent(id)
                },
                // a row's transcript, open beside it, let go with it as Back lets it go: its
                // copy goes with the row, and left open it could not play (app.js, forget)
                forget = { id ->
                    if (t.id == id && !t.running) back()
                    Recents.part(this@MainActivity, id)
                },
                clear = { Recents.clear(this@MainActivity) },
                speakers =
                    Speakers.offer?.let {
                        TellApart(
                            Speakers.on,
                            Downloads.speakers && Downloads.state?.step != "failed",
                            ::switchSpeakers,
                        )
                    },
                // what this build offers that is not here, never downloaded unasked
                offer = Models.notice(this@MainActivity),
                manage = {
                    // on Add a model where a model not here is the one thing offered
                    adding = Models.noticeAdds(this@MainActivity)
                    managing = true
                },
                notNow = { Models.notNow(this@MainActivity) },
                asking = askingClear,
                ask = { askingClear = it },
            )
        val model =
            @Composable {
                ModelButton(
                    Models.offers,
                    Models.model,
                    Models.own?.let(Models::labelOf),
                    Models.clean,
                    // a model here: the menu lists no other, a download being Manage models'
                    onPick = { o ->
                        Models.use(this@MainActivity, o.name)
                        Models.refresh(this@MainActivity)
                        toast = getString(R.string.models_using, Models.label(resources, o.key))
                    },
                    // what the choice does, since its two words alone do not say it
                    onClean = { c ->
                        Models.setClean(this@MainActivity, c)
                        toast =
                            getString(
                                if (c) R.string.models_clean_on else R.string.models_verbatim_on
                            )
                    },
                    onManage = { managing = true },
                )
            }
        // the speakers whose names were recognized from other recordings (Voices), marked
        // until they are named by hand, at their first turn in the text
        val recd = if (review && spoken && Voices.offered) Voices.proposed else emptyList()
        val marked = remember(recd, t.transcript) { firstTurns(t.segments, recd) }
        val work =
            @Composable {
                Work(
                    name = t.name,
                    step = t.step,
                    done = t.done,
                    read = t.read,
                    duration = t.duration,
                    peaks = t.peaks,
                    rows = t.segments,
                    error = t.error,
                    why = t.why,
                    locate = if (t.locate) ({ locate.launch(MEDIA) }) else null,
                    // the language heard, else the one a one-language model writes, else its name;
                    // and to a screen reader which of them it is
                    made =
                        Models.offers
                            .find { it.name == t.model }
                            .let { o ->
                                val one = o?.languages?.singleOrNull()
                                val language = t.language.ifEmpty { one ?: "" }
                                val words =
                                    when {
                                        language.isNotEmpty() -> Redo.label(language)
                                        o != null -> Models.label(resources, o.key)
                                        else ->
                                            t.model.substringAfterLast('/').substringBeforeLast('.')
                                    }
                                words to
                                    getString(
                                        if (language.isNotEmpty()) R.string.language_label
                                        else R.string.model_label,
                                        words,
                                    )
                            },
                    // the model at work, as the start screen's model button names it
                    using =
                        t.model
                            .takeIf { it.isNotEmpty() }
                            ?.let { m ->
                                Models.offers
                                    .find { it.name == m }
                                    ?.let { Models.label(resources, it.key) }
                                    ?: m.substringAfterLast('/').substringBeforeLast('.')
                            },
                    // and Clean where it was written so (app.js, statsHtml)
                    stats =
                        if (review && t.segments.isNotEmpty() && t.transcribed > 0)
                            getString(
                                R.string.stats_transcribed,
                                took(t.transcribed),
                                pace(t.done * t.duration, t.transcribed),
                                Models.offers
                                    .find { it.name == t.model }
                                    ?.let { Models.label(resources, it.key) }
                                    ?: t.model.substringAfterLast('/').substringBeforeLast('.'),
                            ) + if (t.clean) DOT + getString(R.string.models_clean) else ""
                        else null,
                    // from STEADY seconds of work (Times.kt), as the desktop's (app.js)
                    pace =
                        if (
                            t.step == "transcribing" &&
                                t.done > 0 &&
                                t.pace > 0 &&
                                t.transcribed >= STEADY
                        )
                            getString(
                                R.string.real_time,
                                String.format(Locale.getDefault(), "%.1f", t.pace),
                            )
                        else null,
                    since = t.since,
                    times = times,
                    playable = Player.ready,
                    playing = Player.playing,
                    position = Player.position,
                    follow = follow,
                    chosen = base.copy(video = t.fps),
                    find = finder,
                    hits = hits,
                    view = view,
                    marks = t.marks,
                    sound =
                        Sound(
                            speed = Player.speed,
                            speeds = Player.SPEEDS,
                            volume = Player.volume,
                            muted = Player.muted,
                            setSpeed = ::setSpeed,
                            setVolume = { v, kept ->
                                Player.changeVolume(v)
                                if (kept) prefs.edit().putFloat("volume", v.toFloat()).apply()
                            },
                            // unmuting at none sets it to full, which is kept
                            mute = {
                                Player.toggleMute()
                                prefs.edit().putFloat("volume", Player.volume.toFloat()).apply()
                            },
                        ),
                    a =
                        WorkActions(
                            back = ::back,
                            stop = { Engine.stop() },
                            copy = ::copy,
                            share = ::share,
                            setTimes = {
                                times = it
                                prefs.edit().putBoolean("times", it).apply()
                            },
                            play = { if (!Speakers.finding) Player.toggle(this@MainActivity) },
                            seek = seek,
                            jump = { s ->
                                follow.moved()
                                seek(s, false)
                                val row = t.segments.indexOfLast { it.start <= s + 1e-3 }
                                val item = itemOf(row)
                                if (item >= 0) scope.launch { follow.bring(item) }
                            },
                            // Only matches turned: the reader kept on their
                            // sentence or given the match nearest it, and back
                            // where they were once it is off (Follow.keep)
                            only = {
                                val hit = hits.getOrNull(finder.at)?.row
                                finder.only = !finder.only
                                follow.keep(
                                    view,
                                    if (finder.only) shownRows(t.segments, hits, finder.query, who)
                                    else null,
                                    hit,
                                    if (Player.playing || Player.position > 0)
                                        t.segments
                                            .indexOfLast { it.start <= Player.position + 1e-3 }
                                            .takeIf { it >= 0 }
                                    else null,
                                    Player.playing,
                                )
                            },
                            setBase = {
                                base = it
                                prefs
                                    .edit()
                                    .putBoolean("frames", it.frames)
                                    .putFloat("fps", it.fps.toFloat())
                                    .putBoolean("video_rate", it.videoRate)
                                    .apply()
                            },
                            // a finished transcript on the recent list, which keeps the one
                            // before; not while speakers are found, nor a file of the
                            // person's own, which has no catalog entry to say what it writes
                            again =
                                if (
                                    t.step == "done" &&
                                        !Speakers.finding &&
                                        t.model.isNotEmpty() &&
                                        Recents.items.any { it.id == t.id }
                                )
                                    ({ m: Mark? ->
                                        againMark = m
                                        againOpen = true
                                    })
                                else null,
                            versions =
                                if (t.step == "done" && t.earlier.isNotEmpty())
                                    versionRows(
                                        this@MainActivity,
                                        t.model,
                                        t.clean,
                                        t.passages,
                                        t.earlier,
                                        Models.offers,
                                    )
                                else emptyList(),
                            useVersion = { n ->
                                Player.pause(this@MainActivity)
                                t.useVersion(this@MainActivity, n) { e ->
                                    if (e != null) toast = failed(e)
                                }
                            },
                        ),
                    spk =
                        SpeakersView(
                            offered = Speakers.offer != null && review && t.segments.isNotEmpty(),
                            on = !t.hidden,
                            busy =
                                Speakers.finding ||
                                    (Downloads.speakers && Downloads.state?.step != "failed"),
                            heard = if (Speakers.finding) Speakers.heard else null,
                            recognizing = Voices.hearing.isNotEmpty() && Voices.hearing == t.id,
                            updating = Voices.updating,
                            shown = spoken,
                            turns = turns,
                            // and a speaker found, one voice or more, whose own turns it shows
                            //
                            place =
                                (review && (turns || Speakers.finding)) ||
                                    (review && spoken && finder.who != 0) ||
                                    (t.running && t.diarizing),
                            // not the lines and names of a find still going (said)
                            editable = review && !Speakers.finding,
                            present = present,
                            gutter = turns || Speakers.finding || (t.running && t.diarizing),
                            said =
                                if (Speakers.finding && !turns) {
                                    val heard = Speakers.growing
                                    val upto = Speakers.heard * t.duration
                                    { s: Seg -> heardIn(heard, upto, s) }
                                } else { _ -> null },
                            nameOf = { n -> Speakers.nameOf(resources, t.names, n) },
                            leaves = { u -> Speakers.leaves(t.segments, u) },
                            bar =
                                when {
                                    Speakers.finding -> Speakers.growing
                                    finder.who != 0 -> bar.filter { it.speaker == finder.who }
                                    else -> bar
                                },
                            upto = if (t.running) t.done * t.duration else Double.MAX_VALUE,
                            toggle = ::toggleSpeakers,
                            move = ::moveSpeaker,
                            rename = { renaming = it },
                            find = finder::findWho,
                            running = t.running && t.diarizing,
                            // this run's alone: the start screen's switch stays as
                            // it was set
                            quiet = {
                                Engine.quiet()
                                t.diarizing = false
                                // what was found so far goes too, as the desktop's
                                // does (app.js, spkWhileRunning): the transcript is
                                // one without speakers, which the switch finds again
                                // once it is done. Kept, they were saved with it
                                // and the switch, seeing speakers, only hid them
                                // (Peter, the S25, 2026-11-19)
                                t.segments.replaceAll { it.by(null) }
                            },
                            undo = last?.first,
                            onUndo = {
                                last?.let { Speakers.undo(this, it.second) }
                                last = null
                                undo = null
                            },
                            lifted = undo != null || toast != null || speakersNote() != null,
                            recognized = { it in recd },
                            saved = if (Voices.offered) ({ Voices.showing = true }) else null,
                            marked = marked,
                            explain = !Voices.seen && present.any { it in recd },
                            gotIt = Voices::gotIt,
                            times = { u ->
                                val tb = base.copy(video = t.fps, duration = t.duration)
                                // a line may break after the dash, never inside a
                                // time: at 2.0x frames broke as "00:00:12:2" / "3"
                                // (the Android sweep, 2026-12-07)
                                val whole = { s: String -> s.toList().joinToString("\u2060") }
                                "${whole(tb.at(u.start))}–\u200B${whole(tb.at(u.end))}"
                            },
                        ),
                )
            }
        BoxWithConstraints(
            Modifier.fillMaxSize()
                .background(pk.ground)
                // the window less its bars, not the keyboard: the side is the
                // window's, and a keyboard taking it away would put the work
                // in a column of its own under the field it was opened for,
                // which would lose the keys and close the keyboard (the Tab
                // S7 FE on its side, 753 dp tall less a keyboard's 300 or so,
                // 2026-10-30: Find took no tap)
                .windowInsetsPadding(WindowInsets.safeDrawing.exclude(WindowInsets.ime))
        ) {
            // the side (Side) where a list and what it opens fit side by side:
            // Material's expanded width, 840 dp, which leaves the work 540,
            // where its rows stack (Rows, under 620) and Find keeps its field
            // beside the speakers' switch (SpeakersLine); and 480 tall, which keeps a phone on its
            // side one column (the emulator's Pixel 5, 851 by 393). The Tab S7
            // FE has it on its side, 1205 by 753 less its bars, and not
            // upright, 753 wide
            val sided = maxWidth >= 840.dp && maxHeight >= 480.dp
            // the keyboard's room, inside the side's decision: what is left
            // of safeDrawing once the root's bars are taken, so that the two
            // come to the bars or the keyboard, the more, as the keyboard
            // slides (ime alone would pad nothing while it is under the
            // navigation bar, the root's bottom then the bar less it)
            Box(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing)) {
                if (about)
                    About(
                        version,
                        onBack = { about = false },
                        onLink = ::link,
                        onL = { Languages.asking = true },
                    )
                else if (adding)
                    AddModel(
                        Models.offers,
                        Downloads.state,
                        onBack = { adding = false },
                        onDownload = { o ->
                            download(o)
                            adding = false
                        },
                        onOwnFile = {
                            adding = false
                            pickModel.launch(arrayOf("*/*"))
                        },
                        rank,
                        Models.besides(Models.offers, Models.model, Models.own != null),
                    )
                else if (t.step.isEmpty() && setup)
                    Setup(
                        Models.offers,
                        Downloads.state,
                        Models.copying,
                        if (waiting != null) 1 else 0,
                        Speakers.offer?.takeUnless { it.have }?.bytes ?: 0,
                        SetupActions(
                            download = { o, with -> download(o, with) },
                            use = {
                                Models.use(this@MainActivity, it.name)
                                Models.refresh(this@MainActivity)
                            },
                            pause = { Downloads.pause(this@MainActivity) },
                            cancel = {
                                if (Models.copying != null) Models.stopCopying()
                                else Downloads.cancel(this@MainActivity)
                            },
                            retry = { Downloads.retry(this@MainActivity) },
                            ownFile = { pickModel.launch(arrayOf("*/*")) },
                            link = ::link,
                            about = { about = true },
                        ),
                        rank,
                    )
                else if (sided)
                    Side(
                        Recents.shown,
                        readyActions,
                        if (t.step.isEmpty()) null
                        else
                            Opened(
                                t.id,
                                t.name,
                                t.step,
                                if (t.step == "reading") t.read else t.done,
                                t.since,
                            ),
                        model,
                        work,
                    )
                else if (t.step.isEmpty()) Ready(Recents.shown, readyActions, model) else work()
                Said(said, Modifier.align(Alignment.TopStart))
                // over Manage models while it is up, which has it too
                if (!managing) {
                    val foot = Modifier.align(Alignment.BottomCenter).padding(bottom = 24.dp)
                    val u = undo
                    val gone = Recents.parting
                    val said = toast
                    // not on the setup screen, whose own title and bar say it
                    val note = speakersNote().takeUnless { !about && t.step.isEmpty() && setup }
                    when {
                        gone != null ->
                            UndoToast(
                                getString(R.string.recent_deleted, gone.name),
                                Recents::keep,
                                foot,
                            )
                        u != null ->
                            UndoToast(
                                u.first,
                                {
                                    undo = null
                                    last = null
                                    Speakers.undo(this@MainActivity, u.second)
                                },
                                foot,
                            )
                        said != null -> Toast(said, foot)
                        note != null -> Toast(note, foot)
                    }
                }
                renaming?.let { n ->
                    SpeakerCard(
                        n,
                        t.id,
                        t.segments,
                        t.names,
                        onRename = { v ->
                            renaming = null
                            renameSpeaker(n, v)
                        },
                        onCancel = { renaming = null },
                    )
                }
                val offer = Speakers.offer
                val ask = askSpeakers
                if (ask != null && offer != null)
                    Confirm(
                        getString(R.string.speakers_ask_title),
                        // after an update of the app that added to the set: what is missing, in
                        // words that hold whatever the set holds
                        if (offer.some)
                            getString(R.string.speakers_ask_more, mbIn(resources, offer.bytes))
                        else
                            getString(
                                R.string.speakers_ask_about,
                                mbIn(resources, offer.bytes),
                                Speakers.MOST,
                            ),
                        getString(R.string.speakers_download),
                        onYes = {
                            askSpeakers = null
                            when (ask) {
                                SpeakerAsk.Switch -> Speakers.set(this@MainActivity, true)
                                SpeakerAsk.Find -> findAfter = true
                            }
                            Downloads.startSpeakers(this@MainActivity)
                        },
                        onCancel = { askSpeakers = null },
                        safe = true,
                    )
            }
            if (againOpen && t.step == "done")
                AgainSheet(
                    againMark,
                    Models.offers,
                    t.model,
                    t.clean,
                    t.language,
                    Downloads.state,
                    t.hearing,
                    compact = maxWidth < 600.dp,
                    AgainActions(
                        go = ::again,
                        download = { o ->
                            Downloads.start(this@MainActivity, o, only = true)
                            askToNotify()
                        },
                        cancelDownload = { Downloads.cancel(this@MainActivity) },
                        retryDownload = { Downloads.retry(this@MainActivity, only = true) },
                        close = { againOpen = false },
                    ),
                    rank,
                )
            if (Languages.asking)
                SelectLanguage(
                    chosen = Languages.chosen(this@MainActivity),
                    onChoose = { Languages.choose(this@MainActivity, it) },
                    onClose = { Languages.asking = false },
                )
            // Saved speakers, from the Speakers menu, the names' line and the line under them
            if (Voices.showing)
                SavedSpeakers(compact = maxWidth < 600.dp) { Voices.showing = false }
            if (managing && !adding) {
                // the room left, again after each delete, not each frame of a transcript playing
                val free =
                    remember(Models.offers, Models.own, Downloads.state?.step, Speakers.offer) {
                        Models.free(this@MainActivity)
                    }
                Manage(
                    Models.offers,
                    Models.model,
                    Models.own,
                    Downloads.state,
                    t.running,
                    Transcriber.loadedPath,
                    Speakers.offer,
                    // a transcription with speakers, or a find, has the speaker
                    // model (Speakers.with)
                    Speakers.finding || (t.running && t.diarizing),
                    free,
                    toast,
                    // a phone's sheet under Material's compact width, decided by
                    // the window as measured here, as the side is: the window's
                    // own size is not known before its first measure, and a
                    // turn of the screen with Manage models up would show the
                    // sheet for a frame on a tablet
                    compact = maxWidth < 600.dp,
                    ManageActions(
                        delete = {
                            // its update waiting its turn goes with it
                            Downloads.forget(it.name)
                            deleted(Models.delete(this@MainActivity, it))
                        },
                        deletePart = { deleted(Models.deletePart(this@MainActivity, it)) },
                        deleteOwn = { deleted(Models.deleteOwn(this@MainActivity)) },
                        deleteSpeakers = { deleted(Speakers.delete(this@MainActivity, it)) },
                        updateSpeakers = { Downloads.askSpeakers(this@MainActivity) },
                        updateAll = {
                            Downloads.askAll(this@MainActivity, Models.offers)
                            askToNotify()
                        },
                        retry = { Downloads.retry(this@MainActivity) },
                        stop = {
                            Downloads.cancel(this@MainActivity)
                            deleted(null)
                        },
                        faster = {
                            Downloads.ask(this@MainActivity, it)
                            askToNotify()
                        },
                        use = { o ->
                            Models.use(this@MainActivity, o.name)
                            Models.refresh(this@MainActivity)
                            toast = getString(R.string.models_using, Models.label(resources, o.key))
                        },
                        add = { adding = true },
                        close = { managing = false },
                    ),
                    retired = Models.retired,
                    rank = rank,
                    job = Downloads.job,
                )
            }
        }
    }

    /**
     * A delete of Manage models' done, and what it said, if anything: the model now in use, or that
     * it failed. With no model left, Manage models goes, and the screen is the setup's, its choice
     * of a model to download, a transcript open let go first: it needs no model to be read, but
     * would to be transcribed again (manage.ask_text_last).
     */
    private fun deleted(said: String?) {
        if (said != null) toast = said
        if (Models.ready != null) return
        managing = false
        adding = false
        if (Transcriber.step.isNotEmpty() && !Transcriber.running) back()
    }

    /**
     * The desktop's keys, where there is a keyboard (app.js, keydown): Space plays and pauses, <
     * and > step the speed, Ctrl+S saves the text and Ctrl+Shift+S the subtitles, Ctrl+F finds,
     * Ctrl+O chooses a recording on the start screen, and Esc lets go of a search and then goes
     * back as the back gesture does, which Android leaves to the app (the Googlebook, 2026-10-25),
     * and closes About, where it is the only key the app has. Space plays as it comes up, where the
     * desktop's plays as it goes down: after a touch, Android takes a Space's press as the way out
     * of touch mode (ViewRootImpl), and the app sees only its release (the emulator, 2026-10-26:
     * the first Space after opening a transcript played nothing). In the search's field, Space and
     * < and > are its letters, and Enter its next match (FindField). Before the controls, as the
     * desktop's are before its buttons: a control with the focus would take Space as a press, and
     * Back's threw the transcript away (the Googlebook). An open menu is a window of its own, and
     * has the keys first; it closes on Esc. The method is Activity's, which lint takes for a
     * restricted one (RestrictedApi): it sees it through androidx.core's ComponentActivity, a class
     * between the two that androidx keeps to itself.
     */
    @SuppressLint("RestrictedApi")
    override fun dispatchKeyEvent(event: KeyEvent): Boolean =
        key(event) || super.dispatchKeyEvent(event)

    private fun key(event: KeyEvent): Boolean {
        val t = Transcriber
        val review = t.step == "done" || t.step == "stopped"
        val typing = finder.typing
        if (
            event.keyCode == KeyEvent.KEYCODE_SPACE &&
                event.hasNoModifiers() &&
                review &&
                Player.ready &&
                !typing &&
                !about
        ) {
            if (event.action == KeyEvent.ACTION_UP && !event.isCanceled && !Speakers.finding)
                Player.toggle(this)
            return true
        }
        if (event.action != KeyEvent.ACTION_DOWN) return false
        val ctrl = event.isCtrlPressed && !event.isAltPressed && !event.isMetaPressed
        val char = event.unicodeChar.toChar()
        // Select language, on any screen (Languages); not AltGr, which with
        // Shift+L types a Polish Ł
        if (
            event.keyCode == KeyEvent.KEYCODE_L &&
                event.isCtrlPressed &&
                event.isShiftPressed &&
                event.isAltPressed &&
                !event.isMetaPressed
        ) {
            Languages.asking = true
            return true
        }
        if (about || adding) {
            if (event.keyCode != KeyEvent.KEYCODE_ESCAPE) return false
            about = false
            adding = false
            return true
        }
        when {
            ctrl && event.keyCode == KeyEvent.KEYCODE_S ->
                if (review && t.segments.isNotEmpty())
                    save(if (event.isShiftPressed) "srt" else "txt")
            ctrl && event.keyCode == KeyEvent.KEYCODE_O && !event.isShiftPressed ->
                if (t.step.isEmpty() && !setup()) open.launch(MEDIA)
            ctrl && event.keyCode == KeyEvent.KEYCODE_F && !event.isShiftPressed ->
                if (review && t.segments.isNotEmpty()) finder.focus()
            event.keyCode == KeyEvent.KEYCODE_ESCAPE && (finder.searching || typing) ->
                finder.clear()
            event.keyCode == KeyEvent.KEYCODE_ESCAPE && t.step.isNotEmpty() && !t.running -> back()
            (char == '<' || char == '>') &&
                !event.isCtrlPressed &&
                !event.isMetaPressed &&
                review &&
                Player.ready &&
                !typing ->
                setSpeed(stepped(Player.SPEEDS, Player.speed, if (char == '>') 1 else -1))
            else -> return false
        }
        return true
    }

    private fun setSpeed(s: Double) {
        Player.changeSpeed(s)
        prefs.edit().putFloat("speed", s.toFloat()).apply()
    }

    /**
     * how long a transcription took: "3.42s" under ten seconds, "12.3s" under a minute, then the
     * clock's (ui/app.js, statsHtml)
     */
    private fun took(secs: Double) =
        if (secs < 60)
            getString(
                R.string.time_seconds,
                String.format(Locale.getDefault(), if (secs < 10) "%.2f" else "%.1f", secs),
            )
        else clock(secs)

    /** how many seconds of audio a second's work transcribed (ui/app.js, realTime) */
    private fun pace(audio: Double, secs: Double) =
        getString(R.string.real_time, String.format(Locale.getDefault(), "%.1f", audio / secs))

    private fun start(uri: Uri) {
        // a recording opened or shared to Piquito while About or Add a model is up is shown at work
        about = false
        adding = false
        // one chosen in the side, or shared, while a transcript is open lets it go first
        if (Transcriber.step.isNotEmpty() && !Transcriber.running) leave()
        // the access passed on only while Piquito has it: a recent's recording transcribed again
        // after the app was restarted has long lost it, and asking to pass it on threw
        // (SecurityException, the S24, 2026-12-11); the service plays that one from its copy
        // (TranscribeService, moved)
        val held =
            checkCallingOrSelfUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION) ==
                PackageManager.PERMISSION_GRANTED
        startForegroundService(
            Intent(this, TranscribeService::class.java).setData(uri).apply {
                if (held) addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
        )
        askToNotify()
    }

    /**
     * Transcribe again with o (Again.kt), told language unless "": the mark's passage alone, heard
     * on a thread while the sheet waits (Transcriber.hearAgain), in the transcript's own way; or
     * the whole recording, clean or verbatim as the sheet's switch says, a run of its own with o
     * for that run alone (Transcriber.Again), the transcript shown kept in the new one. The model
     * in use, and the model menu's Transcript choice, stay what they were.
     */
    private fun again(o: Offer, language: String, whole: Boolean, clean: Boolean) {
        val t = Transcriber
        val m = againMark
        if (!whole && m != null) {
            Player.pause(this)
            t.hearAgain(this, m, o.name, language) { e ->
                if (e == null) againOpen = false else toast = failed(e)
            }
            return
        }
        val uri = t.uri ?: return
        againOpen = false
        t.again =
            Transcriber.Again(
                o.name,
                t.id,
                language,
                !t.hidden && Speakers.present(t.segments).isNotEmpty(),
                clean,
            )
        start(uri)
    }

    /** What went wrong, in the app's words where the engine gave a key (Engine.problem). */
    private fun failed(e: Throwable): String =
        Engine.problem(e)?.let { words(resources, it) } ?: (e.message ?: e.toString())

    /**
     * A catalog model's download, with those that come with it in setup, its progress in a
     * notification as a transcription's is.
     */
    private fun download(o: Offer, with: List<Offer> = emptyList()) {
        // the first model brings the speaker models after it (Downloads.start),
        // as the setup screen says under its button
        Downloads.start(this, o, speakers = Models.ready == null, with = with)
        askToNotify()
    }

    /** The progress notifications, from Android 13, are the person's to allow. */
    private fun askToNotify() {
        if (
            Build.VERSION.SDK_INT >= 33 &&
                checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) !=
                    PackageManager.PERMISSION_GRANTED
        )
            notify.launch(Manifest.permission.POST_NOTIFICATIONS)
    }

    /**
     * A model file of the person's own, copied in and checked, then in use (Models.open): a
     * download under way is let go once it is, as the desktop's useOwnFile does, and what is wrong
     * with one it is not, said.
     */
    private fun ownFile(uri: Uri) {
        Models.open(this, uri) { said, used ->
            toast = said
            if (used && Downloads.state != null && !Downloads.speakers) Downloads.cancel(this)
        }
    }

    /**
     * A link of About's, in the browser, as the desktop's open in the system's (main.rs,
     * open_link).
     */
    private fun link(url: String) {
        try {
            startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        } catch (e: ActivityNotFoundException) {
            Log.w(TAG, "no app for $url", e)
            toast = getString(R.string.link_failed, url)
        }
    }

    private fun back() {
        leave()
        Transcriber.clear()
    }

    /**
     * The transcript on the screen let go, as Back lets it go, its screen kept until the next one
     * takes its place: another of the side's rows, or a recording chosen there or shared (app.js,
     * leave).
     */
    private fun leave() {
        finder.clear()
        Player.release(this)
        // a share sheet's Save file was this transcript's
        shareToken = null
        // the copy of a shared recording whose transcript is not on the list,
        // stopped or failed, goes with it
        val id = Transcriber.id
        if (id.isNotEmpty() && Recents.items.none { it.id == id }) Recents.copyOf(this, id).delete()
    }

    /**
     * A transcript of the recent list on the screen again (app.js, openRecent); one that cannot be
     * read, said so.
     */
    private fun openRecent(id: String) {
        try {
            Transcriber.reopen(id, Recents.load(this, id))
        } catch (e: Exception) {
            Log.w(TAG, "opening $id", e)
            Transcriber.clear()
            toast = getString(R.string.recent_unreadable)
            Recents.refresh(this)
        }
    }

    /** The transcript in a format, the desktop's bytes for it. */
    private fun text(ext: String, times: Boolean): String? {
        val tr = Transcriber.transcript ?: return null
        // the names with any voice: format.rs leaves a lone one out of the text, as the screen
        // does, and the JSON keeps it
        val spoken = !Transcriber.hidden && Speakers.present(Transcriber.segments).isNotEmpty()
        return Engine.format(tr, ext, Transcriber.name, times, spoken)
    }

    /**
     * The start screen's Speakers switch (Speakers.on): whether a new transcription finds the
     * speakers. On, the first time it asks to download the speaker model, and is on once the
     * download is asked for; while that download has failed, it tries again. It finds none for a
     * transcript from before: the button on that transcript does (toggleSpeakers).
     */
    private fun switchSpeakers(on: Boolean) {
        val d = Downloads.state?.takeIf { Downloads.speakers }
        if (on && d?.step == "failed") {
            Speakers.set(this, true)
            Downloads.retry(this)
            return
        }
        if (on && Speakers.offer?.have == false && d == null) {
            askSpeakers = SpeakerAsk.Switch
            return
        }
        Speakers.set(this, on)
    }

    /**
     * The Speakers button on a finished transcript (app.js, the switch's click), that transcript's
     * alone, never the start screen's switch: with none found yet, it finds them, which takes
     * seconds, not a transcription again, the first time asking to download the speaker model; with
     * speakers, it hides them from the screen and the formats, or shows them again, kept with the
     * transcript (Transcriber.hidden). While their model's download has failed, it tries again.
     */
    private fun toggleSpeakers() {
        val t = Transcriber
        if ((t.step != "done" && t.step != "stopped") || Speakers.finding) return
        val d = Downloads.state?.takeIf { Downloads.speakers }
        if (d != null) {
            if (d.step == "failed") Downloads.retry(this)
            return
        }
        if (Speakers.present(t.segments).isNotEmpty()) {
            Speakers.hide(this, !t.hidden)
            return
        }
        if (Speakers.offer?.have == false) {
            askSpeakers = SpeakerAsk.Find
            return
        }
        t.hidden = false
        Speakers.find(this) { toast = it }
    }

    /** A turn given to a speaker in Who's speaking, a new one where fresh; its toast's Undo. */
    private fun moveSpeaker(u: Speakers.Turn, to: Int, fresh: Boolean) {
        val before = Speakers.move(this, u, to, fresh) ?: return
        val name = Speakers.nameOf(resources, Transcriber.names, to)
        undo = getString(R.string.speakers_moved, name) to before
        last = undo
    }

    /** Rename's name for speaker n: where it is another's, the two join, and Undo parts them. */
    private fun renameSpeaker(n: Int, v: String) {
        val (other, before) = Speakers.rename(this, n, v) ?: return
        if (other != null)
            undo =
                getString(
                    R.string.speakers_joined,
                    Speakers.nameOf(resources, Transcriber.names, other),
                ) to before
        last = undo
    }

    /**
     * What the speakers' work says at the screen's foot while it goes on (app.js's toasts): their
     * model's download and how far it has got, or why it failed. Finding them says so in the strip
     * (Work, the ring).
     */
    private fun speakersNote(): String? {
        val d = Downloads.state?.takeIf { Downloads.speakers } ?: return null
        return if (d.step == "failed") words(resources, d.problem?.key, d.problem?.host ?: "")
        else
            getString(
                R.string.speakers_downloading,
                percent(d.got.toDouble() / d.total.coerceAtLeast(1)),
            )
    }

    /** Its text on the clipboard, as the desktop's Copy. */
    private fun copy() {
        val text = text("txt", false) ?: return
        getSystemService(ClipboardManager::class.java)
            .setPrimaryClip(ClipData.newPlainText(Transcriber.name, text))
        // Android 13 and later say so themselves
        if (Build.VERSION.SDK_INT < 33) toast = getString(R.string.copied)
    }

    /**
     * The transcript as a file of a format, named for its recording, to the app picked in the
     * system's share sheet: Drive, a chat and mail each take a file by its name. The sheet's first
     * choice is Save file, the system's Save dialog for the same format, which comes back as
     * ACTION_SAVE (opened): an activity of the app's put before the sheet's apps
     * (EXTRA_INITIAL_INTENTS), which every Android's sheet has taken, where an action of the
     * sheet's own (EXTRA_CHOOSER_CUSTOM_ACTIONS) needs Android 14 and a sheet that reads it, and
     * One UI's is Samsung's.
     */
    private fun share(ext: String) {
        val text = text(ext, times) ?: return
        // a recording's name with a / in it still names one file
        val name = fileName(ext).replace('/', '_')
        val uri =
            try {
                val file = File(File(cacheDir, SHARED).apply { mkdirs() }, name)
                file.writeText(text)
                FileProvider.getUriForFile(this, "$packageName.files", file)
            } catch (e: Exception) {
                Log.w(TAG, "sharing $name", e)
                toast = getString(R.string.share_failed, name)
                return
            }
        val send =
            Intent(Intent.ACTION_SEND)
                .setType(MIME.getValue(ext))
                .putExtra(Intent.EXTRA_STREAM, uri)
                .putExtra(Intent.EXTRA_SUBJECT, name)
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        // the sheet's preview of the file, and the app it goes to's grant to read it
        send.clipData = ClipData.newRawUri(name, uri)
        val token = UUID.randomUUID().toString()
        shareToken = token
        val toDevice =
            Intent(this, MainActivity::class.java)
                .setAction(ACTION_SAVE)
                .putExtra(EXTRA_FORMAT, ext)
                .putExtra(EXTRA_TOKEN, token)
        val chooser =
            Intent.createChooser(send, null)
                .putExtra(
                    Intent.EXTRA_INITIAL_INTENTS,
                    arrayOf<Parcelable>(
                        LabeledIntent(
                            toDevice,
                            packageName,
                            R.string.save_file,
                            R.mipmap.ic_launcher,
                        )
                    ),
                )
        startActivity(chooser)
    }

    private fun save(ext: String) {
        saving = ext
        create.launch(MIME.getValue(ext) to fileName(ext))
    }

    /**
     * The transcript's file in a format: its recording's name, the format's extension for its own
     * (the desktop's Save as).
     */
    private fun fileName(ext: String): String {
        val stem = Transcriber.name.substringBeforeLast('.').ifEmpty { Transcriber.name }
        return "$stem.$ext"
    }

    private fun write(uri: Uri) {
        val ext = saving ?: return
        saving = null
        val name = nameOf(uri)
        toast =
            try {
                val text = text(ext, times) ?: return
                contentResolver.openOutputStream(uri, "wt")!!.use { it.write(text.toByteArray()) }
                getString(R.string.saved, name)
            } catch (e: Exception) {
                Log.w(TAG, "saving $name", e)
                getString(R.string.save_failed, name)
            }
    }

    private fun nameOf(uri: Uri): String =
        contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c
            ->
            if (c.moveToFirst()) c.getString(0) else null
        } ?: uri.lastPathSegment ?: ""

    private companion object {
        const val TAG = "piquito"
        /** what the system's picker offers */
        val MEDIA = arrayOf("audio/*", "video/*")
        /** what each format is, for the system's Save dialog and the app a share goes to */
        val MIME =
            mapOf(
                "txt" to "text/plain",
                "srt" to "application/x-subrip",
                "vtt" to "text/vtt",
                "md" to "text/markdown",
                "json" to "application/json",
            )
        /**
         * the share sheet's Save file, back to the app (share), with the format and its share's
         * token
         */
        const val ACTION_SAVE = "net.piquito.app.action.SAVE"
        const val EXTRA_FORMAT = "net.piquito.app.extra.FORMAT"
        const val EXTRA_TOKEN = "net.piquito.app.extra.TOKEN"
        /** the cache's folder of shared files, which FileProvider serves (res/xml/shared.xml) */
        const val SHARED = "shared"
    }
}

/**
 * The system's Save dialog, for a file of a kind and a name, both given each time: Android's
 * CreateDocument.
 */
private object CreateText : ActivityResultContract<Pair<String, String>, Uri?>() {
    override fun createIntent(context: Context, input: Pair<String, String>) =
        Intent(Intent.ACTION_CREATE_DOCUMENT)
            .addCategory(Intent.CATEGORY_OPENABLE)
            .setType(input.first)
            .putExtra(Intent.EXTRA_TITLE, input.second)

    override fun parseResult(resultCode: Int, intent: Intent?): Uri? =
        intent?.data?.takeIf { resultCode == Activity.RESULT_OK }
}

/** What the speaker model's download is asked for (MainActivity.askSpeakers). */
private enum class SpeakerAsk {
    /** the start screen's switch, turned on */
    Switch,
    /** the Speakers button on a transcript, to find its speakers */
    Find,
}
