package net.piquito.app

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import java.util.concurrent.Executors

/**
 * About's bird heard, when it is tapped: a second and a half of tune, as long as the bubble it draws
 * (chirp.rs, whose samples these are). It is a touch's sound to Android, not a recording's: silent
 * while the phone is, as loud as its other touches, and over music without stopping it. Another tap
 * starts it again, as it does the bubble.
 */
internal object Chirp {
    private const val RATE = 44100
    private val thread by lazy { Executors.newSingleThreadExecutor() }
    // on that thread alone
    private var track: AudioTrack? = null

    fun sing() {
        thread.execute {
            val t = track ?: made()?.also { track = it } ?: return@execute
            if (t.playState != AudioTrack.PLAYSTATE_STOPPED) t.stop()
            t.reloadStaticData()
            t.play()
        }
    }

    /** About has closed: silence, and Android's sound output let go. */
    fun hush() {
        thread.execute {
            track?.release()
            track = null
        }
    }

    private fun made(): AudioTrack? {
        val samples = Engine.chirp()
        val t =
            AudioTrack.Builder()
                .setAudioAttributes(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                        .build()
                )
                .setAudioFormat(
                    AudioFormat.Builder()
                        .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                        .setSampleRate(RATE)
                        .setChannelMask(AudioFormat.CHANNEL_OUT_MONO)
                        .build()
                )
                .setTransferMode(AudioTrack.MODE_STATIC)
                .setBufferSizeInBytes(samples.size)
                .build()
        // a phone out of sound outputs: the bubble still shows
        if (t.write(samples, 0, samples.size) != samples.size) {
            t.release()
            return null
        }
        return t
    }
}
