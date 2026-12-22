package net.piquito.app

import android.content.Context
import android.os.Build
import android.os.LocaleList
import androidx.test.core.app.ApplicationProvider
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.util.ReflectionHelpers

/**
 * Select language (Languages): what it offers, and the choice before Android 13, which the app
 * keeps.
 */
@RunWith(RobolectricTestRunner::class)
class LanguagesTest {
    private val app = ApplicationProvider.getApplicationContext<Context>()
    private val sdk = Build.VERSION.SDK_INT

    private fun android(n: Int) =
        ReflectionHelpers.setStaticField(Build.VERSION::class.java, "SDK_INT", n)

    private fun kept(tag: String?) =
        app.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit()
            .putString("app_language", tag)
            .commit()

    @After fun back() = android(sdk)

    @Test
    fun offersEnglishFirstAndThePseudoLanguage() {
        assertEquals("en", Languages.have.first())
        assertEquals("en-XA", Languages.have.last())
        assertEquals("English", Languages.own("en"))
        assertEquals("Русский", Languages.own("ru"))
        assertEquals("日本語", Languages.own("ja"))
    }

    @Test
    fun keepsTheChoiceBeforeAndroid13() {
        android(30)
        val phones = LocaleList.getDefault()
        val english = app.getString(R.string.about_open)
        assertSame("nothing chosen, nothing changed", app, Languages.wrap(app))
        assertEquals(phones, LocaleList.getDefault())
        assertEquals(null, Languages.chosen(app))
        kept("en-XA")
        assertEquals("en-XA", Languages.chosen(app))
        val said = Languages.wrap(app).getString(R.string.about_open)
        assertNotEquals(english, said)
        assertTrue(said, said.startsWith("["))
        assertEquals("en-XA", LocaleList.getDefault()[0].toLanguageTag())
        kept(null)
        assertSame("the phone's again", app, Languages.wrap(app))
        assertEquals(phones[0], LocaleList.getDefault()[0])
    }
}
