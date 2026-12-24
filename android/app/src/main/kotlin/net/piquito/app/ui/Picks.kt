package net.piquito.app.ui

import android.content.res.Resources
import android.icu.text.ListFormatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import java.util.Locale
import net.piquito.app.Languages
import net.piquito.app.Offer
import net.piquito.app.R
import net.piquito.app.Redo
import net.piquito.app.mbIn

/**
 * Language names as one list in the screen's language, "English and Spanish", each name as
 * Redo.name gives it.
 */
fun listOfLanguages(res: Resources, langs: List<String>): String =
    listOfNames(langs.map { Redo.name(it) })

/**
 * Names, of languages or of models, as one list in the screen's language (ICU's ListFormatter,
 * which Android has had since 8.0).
 *
 * The pseudo-locales (en-XA, ar-XB) take English's patterns: ICU's own wrap each step of the list
 * in brackets and words, so that a model's 25 languages came out as "[[[[…[Bulgarian, Croatian one
 * two]…" in the details; the strings around the list are pseudo-localised still.
 */
fun listOfNames(names: List<String>): String = ListFormatter.getInstance(listed()).format(names)

private fun listed(): Locale =
    Redo.screen().let { if (it.country == "XA" || it.country == "XB") Locale.ENGLISH else it }

/**
 * Names as a list with no "and" in it, for one a count follows: "English, Chinese", with what the
 * language puts between the first two of three (app.js, listShort).
 */
fun listShort(names: List<String>): String {
    val three = ListFormatter.getInstance(listed()).format("1", "2", "3")
    return names.joinToString(three.substringAfter("1").substringBefore("2"))
}

/** What goes between two sentences: a space, but in the languages written without them. */
fun sentenceGap(): String =
    if (listed().language in setOf("ja", "zh", "th", "lo", "km", "my")) "" else " "

/**
 * A model's size as the cards give it (app.js, sizeOf): megabytes under a gigabyte, else gigabytes
 * to a tenth, "502 MB", "2.2 GB".
 */
fun sizeOf(res: Resources, bytes: Long): String =
    if (bytes < 1_000_000_000L) res.getString(R.string.setup_size, mbIn(res, bytes))
    else
        res.getString(
            R.string.setup_size_gb,
            String.format(res.configuration.locales[0], "%.1f", bytes / 1e9),
        )

/**
 * Select language: the app in another of its languages (Languages), from its keys or the L on
 * About's garden. Its own few words are English in every language, so that whoever is lost in one
 * they can't read finds the way back.
 */
@Composable
fun SelectLanguage(chosen: String?, onChoose: (String?) -> Unit, onClose: () -> Unit) {
    val p = pk
    val phones = Languages.own(Languages.phones(LocalContext.current))
    Modal(onClose) {
        Column(
            Modifier.widthIn(max = 360.dp.withText())
                .fillMaxWidth()
                .floating()
                .padding(vertical = 20.dp)
        ) {
            Text(
                "Select language",
                style = Type.ui,
                color = p.ink,
                modifier = Modifier.padding(horizontal = 24.dp).semantics { heading() },
            )
            Column(
                Modifier.weight(1f, fill = false)
                    .scrolls()
                    .padding(horizontal = 14.dp)
                    .padding(top = 8.dp)
                    .selectableGroup()
            ) {
                val check: @Composable () -> Unit = {
                    Icon(Icons.check, null, tint = p.ink, modifier = Modifier.size(16.dp))
                }
                for (tag in listOf(null) + Languages.have) Item(
                    if (tag == null) "System" else Languages.own(tag),
                    null,
                    hint = if (tag == chosen) check else null,
                    selected = tag == chosen,
                    note = if (tag == null) AnnotatedString(phones) else null,
                ) {
                    onChoose(tag)
                }
            }
        }
    }
}

/**
 * The person's languages to add or remove (Change, on the setup screen, in Manage models and in Add
 * a model): every language a model offered here writes, by its name, theirs ticked, in a Modal, as
 * About's sheets float. A tap takes effect at once; the last one ticked stays ticked, as one
 * language is always theirs. One added goes last, the one spoken most staying first.
 */
@Composable
fun LanguagesDialog(
    offers: List<Offer>,
    mine: List<String>,
    onChange: (List<String>) -> Unit,
    onClose: () -> Unit,
) {
    val p = pk
    Modal(onClose) {
        Column(
            Modifier.widthIn(max = 400.dp.withText())
                .fillMaxWidth()
                .floating()
                .padding(vertical = 20.dp)
        ) {
            Text(
                stringResource(R.string.models_langs_title),
                style = Type.ui,
                color = p.ink,
                modifier = Modifier.padding(horizontal = 24.dp).semantics { heading() },
            )
            Column(
                Modifier.weight(1f, fill = false)
                    .scrolls()
                    .padding(horizontal = 14.dp, vertical = 8.dp)
            ) {
                for (code in Redo.languages(offers)) {
                    val on = code in mine
                    Check(Redo.label(code), on) {
                        if (!on) onChange(mine + code) else if (mine.size > 1) onChange(mine - code)
                    }
                }
            }
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 24.dp),
                horizontalArrangement = Arrangement.End,
            ) {
                PkButton(
                    stringResource(R.string.sheet_close),
                    onClose,
                    Modifier.widthIn(min = 80.dp),
                )
            }
        }
    }
}
