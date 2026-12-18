package net.piquito.app

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.os.ParcelFileDescriptor
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import org.json.JSONArray
import org.json.JSONObject

/**
 * The recent list, the desktop's (src-tauri/src/recent.rs): the 50 latest finished transcripts,
 * newest first, kept in the app's files, which Android's backup and its move to a new phone take
 * (data), so that the start screen opens each again, on this phone or one it is restored to, and
 * plays it from its recording (Player). The recording is the file it was read from, by the access
 * the system's picker gave, which is kept while the transcript is on the list; one shared to
 * Piquito, or opened with it, Android takes the access to back once the task ends, so it is copied
 * as it arrives, its bytes as they are, as a phone's apps keep what is shared to them, and the copy
 * goes with its transcript. Neither comes back with a backup, the copy in no_backup and the access
 * this phone's, so a transcript restored plays once Locate… finds its recording (open). On the main
 * thread, where the screen reads it, but for keep and copy, which the transcription's thread calls,
 * and open.
 */
object Recents {
    /**
     * A transcript on the list, as the start screen shows it: finished, in seconds since 1970; its
     * file's size and last change as transcribed, 0 where not known.
     */
    class Item(
        val id: String,
        val uri: Uri,
        val name: String,
        val duration: Double,
        val finished: Long,
        val size: Long,
        val modified: Long,
    )

    var items by mutableStateOf<List<Item>>(emptyList())
        private set

    private val main = Handler(Looper.getMainLooper())
    private var pruned = false

    /**
     * Whether the list could be read (Engine.recent): where it could not, prune lets go of nothing
     * for not being on it, which would be everything.
     */
    private var readable = true

    @Volatile private var moved = false

    /**
     * Where recent.rs keeps the list, its recent/: the app's files, which Android's backup takes
     * (backup_rules.xml). A list from before, in no_backup, moves here the first time (moveList).
     */
    internal fun data(context: Context): String {
        if (!moved)
            synchronized(this) {
                if (!moved)
                    moveList(
                        File(context.noBackupFilesDir, "recent"),
                        File(context.filesDir, "recent"),
                    )
                moved = true
            }
        return context.filesDir.path
    }

    /**
     * The list from before it was backed up, its folder old, moved to new with its index and its
     * transcripts: a rename, on one volume. Where new is there already it stays, and so does old.
     */
    internal fun moveList(old: File, new: File) {
        if (old.isDirectory && !new.exists() && !old.renameTo(new))
            Log.w(TAG, "the recent list stays in $old")
    }

    /**
     * The copies of recordings shared to Piquito, each by its transcript's id, in no_backup: a
     * backup leaves them out, as it does the recordings they stand for.
     */
    private fun copies(context: Context) = File(context.noBackupFilesDir, "copies")

    /**
     * The recordings as the engine heard them, by transcript, to find speakers in or transcribe
     * again without decoding them (Engine.Kept): the cache, which Android may empty, as a backup
     * leaves out.
     */
    private fun heard(context: Context) = File(context.cacheDir, "heard")

    /**
     * What Engine.transcribe and findSpeakers keep transcript id's recording by: at uri, or its
     * copy, as the recent list has its size and last change (TranscribeService).
     */
    fun kept(context: Context, id: String, uri: Uri): Engine.Kept {
        // a transcript of the same file before this one, which this one takes
        // the place of on the list (recent.rs, add): its recording is this
        // one's, if it hasn't changed since (audiocache.rs, adopt and load)
        items
            .firstOrNull { it.uri == uri && it.id != id }
            ?.let { Engine.adoptKept(heard(context).path, it.id, id) }
        val copy = copyOf(context, id)
        val (size, modified) = if (copy.isFile) copy.length() to 0L else stamp(context, uri)
        return Engine.Kept(heard(context).path, id, uri.toString(), size, modified)
    }

    /** The kept recordings of transcripts off list let go, and the oldest past the cap. */
    private fun prune(context: Context, list: List<Item>) {
        val keep = listOf(Transcriber.id) + list.map { it.id }
        Engine.pruneKept(heard(context).path, JSONArray(keep).toString())
    }

    /** A transcript's copy of its recording, there if it was shared to Piquito. */
    fun copyOf(context: Context, id: String) = File(copies(context), id)

    fun refresh(context: Context) {
        val json = Engine.recent(data(context))
        readable = json != "null"
        items = if (readable) parse(json) else emptyList()
    }

    private fun parse(json: String): List<Item> {
        val a = JSONArray(json)
        return (0 until a.length()).map { i ->
            val o = a.getJSONObject(i)
            Item(
                o.getString("id"),
                Uri.parse(o.getString("path")),
                o.getString("name"),
                o.getDouble("duration"),
                o.getLong("finished"),
                o.optLong("size", 0),
                o.optLong("modified", 0),
            )
        }
    }

    /**
     * Once a process, before anything is transcribed, as the desktop's window prunes before it
     * opens: the copies no transcript on the list has, and those a process ended before it
     * finished; the audio cache of the versions before this one, which played what the engine heard
     * (cache/audio); the copy of a streamed document that a process ended before it let go
     * (readable); and the access to originals no longer on the list.
     */
    fun prune(context: Context) {
        if (pruned || Transcriber.running) return
        pruned = true
        File(context.cacheDir, "audio").deleteRecursively()
        context.cacheDir.listFiles { f -> f.name.startsWith(COPY) }?.forEach { it.delete() }
        if (!readable) return
        drop(context, items)
        release(context, items)
    }

    /** The copies of transcripts not on list, nor the one on the screen. */
    private fun drop(context: Context, list: List<Item>) {
        val keep = list.mapTo(HashSet()) { it.id } + Transcriber.id
        copies(context).listFiles { f -> f.name !in keep }?.forEach { it.delete() }
        prune(context, list)
    }

    /**
     * The access to uri kept past this run, for as long as its transcript is on the list, where
     * Android allows it: a document the system's picker opened allows it, one shared or opened with
     * Piquito mostly not.
     */
    fun hold(context: Context, uri: Uri) {
        try {
            context.contentResolver.takePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION,
            )
        } catch (e: SecurityException) {
            Log.i(TAG, "no lasting access to $uri")
        }
    }

    /**
     * Whether uri can be read again in a later run: an access kept (hold), or a file's own path.
     */
    private fun held(context: Context, uri: Uri): Boolean =
        uri.scheme == "file" ||
            context.contentResolver.persistedUriPermissions.any {
                it.uri == uri && it.isReadPermission
            }

    /**
     * The recording at uri copied for transcript id to play from, where it could not be otherwise:
     * shared to Piquito or opened with it, without an access that lasts, or from a provider that
     * streams it (a cloud drive's, with no size), which a player cannot seek. Null where it is not
     * needed, or could not be made (no room): the recording then plays from uri while it can. On
     * the transcription's thread.
     */
    fun copy(context: Context, uri: Uri, id: String): File? {
        val streams =
            try {
                context.contentResolver.openFileDescriptor(uri, "r")?.use { it.statSize < 0 }
                    ?: false
            } catch (e: Exception) {
                false
            }
        if (held(context, uri) && !streams) return null
        val dir = copies(context)
        dir.mkdirs()
        val part = File(dir, "$id.part")
        return try {
            val input = context.contentResolver.openInputStream(uri) ?: return null
            input.use { i -> part.outputStream().use { i.copyTo(it, 1 shl 20) } }
            val f = copyOf(context, id)
            if (part.renameTo(f)) f else null
        } catch (e: IOException) {
            Log.w(TAG, "copying $uri", e)
            null
        } finally {
            part.delete()
        }
    }

    /**
     * A document's size and last change, in seconds since 1970: 0 for either not known. The size is
     * the file's own where the document opens as one (file): its provider's can lag what was
     * written to it, MediaStore's 800,936 bytes for a file an append had made 800,942 (on the
     * emulator, 2026-10-26). The last change is the provider's, which a cloud drive keeps as the
     * document's, where the file it opens is a cache's.
     */
    fun stamp(context: Context, uri: Uri, file: ParcelFileDescriptor? = null): Pair<Long, Long> {
        if (uri.scheme == "file") {
            val f = File(uri.path ?: return 0L to 0L)
            return f.length() to f.lastModified() / 1000
        }
        fun column(name: String): Long =
            try {
                context.contentResolver.query(uri, arrayOf(name), null, null, null)?.use { c ->
                    if (c.moveToFirst() && !c.isNull(0)) c.getLong(0) else 0L
                } ?: 0L
            } catch (e: Exception) {
                // a provider that has no such column, as a share's often has not
                0L
            }
        // statSize is -1 for a stream
        val own =
            file?.statSize
                ?: try {
                    context.contentResolver.openFileDescriptor(uri, "r")?.use { it.statSize } ?: -1L
                } catch (e: Exception) {
                    -1L
                }
        val size = if (own >= 0) own else column(OpenableColumns.SIZE)
        return size to column(DocumentsContract.Document.COLUMN_LAST_MODIFIED) / 1000
    }

    /**
     * A recording to play (file), or why there is none, in the screen's words, and whether Locate…
     * can find it.
     */
    class Source(val file: ParcelFileDescriptor?, val why: String?, val locate: Boolean)

    /**
     * Transcript id's recording, open to play: its copy, if it was shared to Piquito, or the file
     * at uri, if it is the one transcribed (recent.rs, Item.changed: by its size, then its last
     * change, where both sides know them). Off the main thread.
     */
    fun open(context: Context, id: String, uri: Uri, size: Long, modified: Long): Source {
        val copy = copyOf(context, id)
        if (copy.isFile)
            return Source(
                ParcelFileDescriptor.open(copy, ParcelFileDescriptor.MODE_READ_ONLY),
                null,
                false,
            )
        fun not(why: Int, locate: Boolean = true) = Source(null, context.getString(why), locate)
        return try {
            val pfd =
                context.contentResolver.openFileDescriptor(uri, "r")
                    ?: return not(R.string.play_moved)
            // a provider that streams it: a player cannot seek it
            if (pfd.statSize < 0) {
                pfd.close()
                return not(R.string.play_cant, false)
            }
            val (s, m) = stamp(context, uri, pfd)
            val differ = { a: Long, b: Long -> a != 0L && b != 0L && a != b }
            if (differ(size, s) || differ(modified, m)) {
                pfd.close()
                not(R.string.play_changed)
            } else Source(pfd, null, false)
        } catch (e: FileNotFoundException) {
            not(R.string.play_moved)
        } catch (e: SecurityException) {
            // the access a share or Open with gave, which ends with the task;
            // or a document the picker gave, whose access Android takes back
            // when it is deleted (a Downloads one, on the emulator)
            not(
                if (DocumentsContract.isDocumentUri(context, uri)) R.string.play_moved
                else R.string.play_no_access
            )
        } catch (e: Exception) {
            // a provider that is gone: its app uninstalled
            Log.w(TAG, "opening $uri", e)
            not(R.string.play_moved)
        }
    }

    /**
     * The access held to originals that no transcript on list needs, nor the one at work, given
     * back: Android keeps 512 for an app at most (128 before Android 11), and a person's files are
     * theirs.
     */
    private fun release(context: Context, list: List<Item>) {
        val keep = list.mapTo(HashSet()) { it.uri } + listOfNotNull(Transcriber.uri)
        for (p in context.contentResolver.persistedUriPermissions) if (p.uri !in keep)
            runCatching {
                context.contentResolver.releasePersistableUriPermission(
                    p.uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION,
                )
            }
    }

    /**
     * A finished transcript at the top of the list, in place of an earlier one of the same file, as
     * the desktop keeps one (main.rs, job): item, the list's fields; transcript,
     * Engine.transcribe's; peaks, its loudness. On the transcription's thread; the list is the
     * screen's once it is posted, and the copies of those it let go go then. What it gives, as
     * Engine.keep gives it: under "carried", the transcript's speakers with the names an earlier
     * transcript of the file gave them by hand ({segments, names, stretches}; voices.rs, carry);
     * with again (Transcribe again), the transcript it replaced kept in it as an earlier version,
     * and under "opened", the transcript as kept.
     */
    fun keep(
        context: Context,
        item: JSONObject,
        transcript: String,
        peaks: ByteArray,
        again: Boolean = false,
    ): JSONObject {
        val kept = JSONObject(Engine.keep(data(context), item.toString(), transcript, peaks, again))
        val list = parse(kept.getJSONArray("items").toString())
        main.post {
            items = list
            drop(context, list)
            release(context, list)
        }
        return kept
    }

    /** A transcript of the list as it is kept, for Transcriber.reopen. */
    fun load(context: Context, id: String): String = Engine.openRecent(data(context), id)

    /**
     * Transcript id's speakers as transcript, a transcript's JSON, has them now, changed on the
     * screen (Speakers), and what that changed of the transcripts' names (Engine.keepSpeakers). Off
     * the main thread.
     */
    fun keepSpeakers(context: Context, id: String, transcript: String): String =
        Engine.keepSpeakers(data(context), id, transcript)

    /**
     * One transcript off the list, and its copy; the file it was made from stays (app.js, forget).
     */
    fun forget(context: Context, id: String) {
        items = parse(Engine.forget(data(context), id))
        copyOf(context, id).delete()
        prune(context, items)
        release(context, items)
    }

    /**
     * A transcript deleted whose Undo is offered (MainActivity's toast): off the list shown, and
     * still in the data, its copy and its access kept, until the toast goes (letGo) or the app does
     * (MainActivity.onStop). A slip of a long press or a key had nothing to take it back (the
     * desktop's, app.js, forget).
     */
    var parting by mutableStateOf<Item?>(null)
        private set

    /** The list as the screen shows it: without the one parting. */
    val shown: List<Item>
        get() = parting?.let { p -> items.filter { it.id != p.id } } ?: items

    /** Transcript id deleted with an Undo, and the one parting before it gone for good. */
    fun part(context: Context, id: String) {
        letGo(context)
        parting = items.find { it.id == id }
    }

    /** The one parting back on the list: Undo. */
    fun keep() {
        parting = null
    }

    /** The one parting, if one is, gone for good. */
    fun letGo(context: Context) {
        val p = parting ?: return
        parting = null
        forget(context, p.id)
    }

    /** The list emptied, once the person says so (app.js, askClear), and the copies with it. */
    fun clear(context: Context) {
        parting = null
        Engine.clearRecent(data(context))
        items = emptyList()
        copies(context).deleteRecursively()
        heard(context).deleteRecursively()
        release(context, items)
    }

    /**
     * Transcript id's recording found again at uri, picked by the person (Locate…): its access
     * kept, and its place on the list, if it is the one transcribed, by its size where both know
     * it: true. False, and nothing kept, where it is another.
     */
    fun relink(context: Context, id: String, uri: Uri): Boolean {
        val item = items.find { it.id == id } ?: return false
        val (size, modified) = stamp(context, uri)
        if (item.size != 0L && size != 0L && item.size != size) return false
        hold(context, uri)
        items = parse(Engine.relink(data(context), id, uri.toString(), size, modified))
        release(context, items)
        return true
    }

    private const val TAG = "piquito"

    /** What readable names its copies. */
    const val COPY = "document"
}
