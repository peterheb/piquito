package net.piquito.app

import android.app.Activity
import android.app.LocaleManager
import android.content.Context
import android.content.res.Configuration
import android.content.res.Resources
import android.os.Build
import android.os.LocaleList
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import java.util.Locale

/**
 * The app in another of the languages it has words in, to look at a translation without a change to
 * the phone's: Select language (ui/Picks.kt), which Ctrl+Alt+Shift+L opens, and, with no keyboard,
 * an L drawn on About's garden (Garden.drewL). Named nowhere, as it is for whoever works on the
 * translations; the desktop (app.js, openLanguages) and iOS (AppLanguage.swift) have the same.
 *
 * From Android 13 it is the system's own language for the app, the one in Settings, Apps, Piquito,
 * Language, which makes the screen again in it and keeps it. Before, the app keeps it, and it is
 * the activity's alone: a notification stays in the phone's.
 */
object Languages {
    /** Select language is up. */
    var asking by mutableStateOf(false)

    /** English, each res/values-*'s, and in a debug build the pseudo-language's (pseudo.py). */
    val have: List<String> =
        BuildConfig.LANGUAGES.split(',') + if (BuildConfig.DEBUG) listOf(PSEUDO) else listOf()

    /** The one chosen, null for the phone's: one of [have], for a choice in Settings too. */
    fun chosen(context: Context): String? {
        val tag =
            if (Build.VERSION.SDK_INT >= 33)
                context
                    .getSystemService(LocaleManager::class.java)
                    .applicationLocales
                    .takeIf { !it.isEmpty }
                    ?.get(0)
                    ?.toLanguageTag()
            else kept(context)
        val language = tag?.let { Locale.forLanguageTag(it).language }
        return have.firstOrNull { it == tag }
            ?: have.firstOrNull { it != PSEUDO && Locale.forLanguageTag(it).language == language }
    }

    /** The app in [tag] from now on, or in the phone's language for null. */
    fun choose(activity: Activity, tag: String?) {
        asking = false
        if (Build.VERSION.SDK_INT >= 33) {
            activity.getSystemService(LocaleManager::class.java).applicationLocales =
                if (tag == null) LocaleList.getEmptyLocaleList()
                else LocaleList.forLanguageTags(tag)
            return
        }
        prefs(activity).edit().putString("app_language", tag).apply()
        activity.recreate()
    }

    /**
     * Before Android 13, an activity's context in the language chosen (attachBaseContext): the one
     * it was given where none is.
     */
    fun wrap(base: Context): Context {
        if (Build.VERSION.SDK_INT >= 33) return base
        val tag = kept(base)
        if (tag == null) {
            if (wrapped) LocaleList.setDefault(Resources.getSystem().configuration.locales)
            wrapped = false
            return base
        }
        val locales = LocaleList(Locale.forLanguageTag(tag))
        // what Redo.screen names languages in, and numbers are written in
        LocaleList.setDefault(locales)
        wrapped = true
        val c = Configuration(base.resources.configuration)
        c.setLocales(locales)
        return base.createConfigurationContext(c)
    }

    private var wrapped = false

    /** A language's own name for itself, on its own and so capitalized. */
    fun own(tag: String): String {
        if (tag == PSEUDO) return "Pseudo-language"
        val l = Locale.forLanguageTag(tag)
        return l.getDisplayName(l).replaceFirstChar { it.titlecase(l) }
    }

    /** The phone's language, or English where the app has no words in it. */
    fun phones(context: Context): String {
        // from Android 13 the app's own is in the system's resources too
        val list =
            if (Build.VERSION.SDK_INT >= 33)
                context.getSystemService(LocaleManager::class.java).systemLocales
            else Resources.getSystem().configuration.locales
        val all = have.filter { it != PSEUDO }
        return (0 until list.size()).firstNotNullOfOrNull { i ->
            all.firstOrNull { Locale.forLanguageTag(it).language == list[i].language }
        } ?: "en"
    }

    private const val PSEUDO = "en-XA"

    private fun kept(context: Context): String? = prefs(context).getString("app_language", null)

    private fun prefs(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
}
