package net.piquito.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Manage models' job (PKT-69, Queue): what is asked goes in the order asked, one asked while
 * another goes waits its turn, the next is the first not done, and the job's total stays what each
 * was asked at once the catalog offers a done one at 0. 1.0.0's three updates: nano's 479 MB, 2B's
 * 2,214 and Ultra's 648.
 */
class QueueTest {
    private fun item(name: String, bytes: Long, kept: Long = 0) =
        Queue.Item(name, "[\"$name.pkf\"]", bytes, kept)

    private val nano = item("cohere-transcribe-2.0-nano", 479_008_068)
    private val big = item("cohere-transcribe-2.0-2b", 2_214_000_000)
    private val ultra = item("parakeet-ultra", 648_000_000)

    private fun downloading(name: String, got: Long, total: Long) =
        Download(name, "downloading", got, total, 12e6, "", null, retry = false, trying = false)

    @Test
    fun theyGoInTheOrderAsked() {
        val q = Queue().with(ultra).with(nano).with(big)
        assertEquals(listOf(ultra.name, nano.name, big.name), q.items.map { it.name })
        assertEquals(ultra.name, q.next()?.name)
    }

    @Test
    fun oneAskedAgainIsNotAddedTwice() {
        val q = Queue().with(nano).with(ultra).with(nano)
        assertEquals(2, q.items.size)
        // nor once it is done: the catalog no longer offers it
        assertEquals(2, q.done(nano.name).with(nano).items.size)
    }

    @Test
    fun oneAskedWhileAnotherGoesWaitsItsTurn() {
        val q = Queue().with(nano).with(ultra)
        assertEquals(nano.name, q.next()?.name)
        assertTrue(q.waiting(ultra.name))
        assertTrue(q.several)
        assertFalse(Queue().with(nano).several)
    }

    @Test
    fun oneDoneThenTheNext() {
        var q = Queue().with(nano).with(big).with(ultra)
        q = q.done(nano.name)
        assertFalse(q.waiting(nano.name))
        assertEquals(big.name, q.next()?.name)
        q = q.done(big.name).done(ultra.name)
        assertNull(q.next())
    }

    @Test
    fun theTotalStaysOnceOneIsDone() {
        var q = Queue().with(nano).with(big).with(ultra)
        val total = 479_008_068L + 2_214_000_000 + 648_000_000
        assertEquals(total, q.total)
        q = q.done(nano.name)
        assertEquals(total, q.total)
        q = q.done(big.name).done(ultra.name)
        assertEquals(total, q.total)
    }

    @Test
    fun whatIsDoneCountsTheDoneAndTheOneUnderWay() {
        val q = Queue().with(nano).with(big).with(ultra).done(nano.name)
        assertEquals(479_008_068L, q.got(null))
        assertEquals(
            479_008_068L + 1_000_000_000,
            q.got(downloading(big.name, 1e9.toLong(), big.bytes)),
        )
        // the one under way up to the bytes it was asked at, and nothing of one not the job's
        assertEquals(
            479_008_068L + big.bytes,
            q.got(downloading(big.name, 3e9.toLong(), 3e9.toLong())),
        )
        assertEquals(479_008_068L, q.got(downloading("parakeet-tdt-0.6b-v2", 1, 2)))
    }

    @Test
    fun aDeletedModelsWaitingOneGoes() {
        val q =
            Queue().with(nano).with(ultra).done(nano.name).without(ultra.name).without(nano.name)
        // the done one stays, its bytes the job's
        assertEquals(listOf(nano.name), q.items.map { it.name })
        assertNull(q.next())
    }

    @Test
    fun aNewJobIsEmpty() {
        val q = Queue()
        assertNull(q.next())
        assertEquals(0L, q.total)
        assertFalse(q.waiting(nano.name))
    }
}
