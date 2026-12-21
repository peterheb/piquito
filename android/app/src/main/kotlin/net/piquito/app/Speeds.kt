package net.piquito.app

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.setValue

/**
 * The speed probe's answers as the core counts them (Engine.speeds; probe.rs): the lists' speeds
 * are models.json's until its answer lands, read back or measured after the records (Engine.adopt).
 * MainActivity ranks its lists anew for each answer (rank, keyed on generation), looking after
 * Models.start's refresh, when a model list opens and when the app comes back. Never waits for the
 * probe. Main thread.
 */
object Speeds {
    /** the core's count as of the last look */
    var generation by mutableLongStateOf(0L)
        private set

    /** The core's count looked at again: a new answer ranks the lists anew. */
    fun check() {
        val now = Engine.speeds()
        if (now != generation) generation = now
    }
}
