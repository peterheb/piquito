package net.piquito.app

import android.content.Context
import android.content.res.Configuration
import androidx.test.core.app.ApplicationProvider
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/**
 * Megabytes as the person's locale writes them (mbIn, as app.js's num(mb(b))): the 2B's 2,186 MB,
 * which bare digits gave as "2186" on the S24 (2026-12-16), grouped in English and in German, and
 * in the words of a download's notification (progress).
 */
@RunWith(RobolectricTestRunner::class)
class SizesTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()

    private fun res(locale: Locale) =
        context
            .createConfigurationContext(
                Configuration(context.resources.configuration).apply { setLocale(locale) }
            )
            .resources

    @Test
    fun megabytesInTheLocalesGrouping() {
        assertEquals("2,186", mbIn(res(Locale.US), 2_186_342_916))
        assertEquals("2.186", mbIn(res(Locale.GERMANY), 2_186_342_916))
        assertEquals("479", mbIn(res(Locale.US), 479_008_068))
    }

    @Test
    fun aDownloadsNotificationGroupsItsMegabytes() {
        val d =
            Download(
                "cohere-transcribe-2.0",
                "paused",
                1_200_000_000,
                2_186_342_916,
                0.0,
                "",
                null,
                retry = false,
                trying = false,
            )
        assertEquals("1,200 of 2,186 MB · paused", progress(res(Locale.US), d))
    }
}
