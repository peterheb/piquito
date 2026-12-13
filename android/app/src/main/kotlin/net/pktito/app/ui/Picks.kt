package net.pktito.app.ui

import android.content.res.Resources
import android.icu.text.ListFormatter
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalResources
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import net.pktito.app.Download
import net.pktito.app.Downloads
import net.pktito.app.Models
import net.pktito.app.Offer
import net.pktito.app.R
import net.pktito.app.Redo
import net.pktito.app.mb

/**
 * Language names as one list in the screen's language, "English and Spanish" (ICU's ListFormatter,
 * which Android has had since 8.0), each name as Redo.name gives it.
 */
fun listOfLanguages(res: Resources, langs: List<String>): String =
    ListFormatter.getInstance(res.configuration.locales[0]).format(langs.map { Redo.name(it) })

/**
 * A model's size as the cards give it (app.js, sizeOf): megabytes under a gigabyte, else gigabytes
 * to a tenth, "502 MB", "2.2 GB".
 */
fun sizeOf(res: Resources, bytes: Long): String =
    if (bytes < 1_000_000_000L) res.getString(R.string.setup_size, mb(bytes))
    else
        res.getString(
            R.string.setup_size_gb,
            String.format(res.configuration.locales[0], "%.1f", bytes / 1e9),
        )

/** The line under a model of a family with another size (Models.otherSize); null for none. */
fun otherSizeLine(res: Resources, o: Offer, lang: String): String? {
    val other = Models.otherSize(o, lang) ?: return null
    return res.getString(
        if (other.bytes > o.bytes) R.string.models_larger else R.string.models_smaller,
        Models.label(res, other.key),
    )
}

/**
 * The person's languages to add or remove (Manage models' More languages, first run's Change):
 * every language a model offered here writes, by its name, theirs ticked, in a Modal, as About's
 * sheets float. A tap takes effect at once; the last one ticked stays ticked, as one language is
 * always theirs (the first's model is the one in use). One added goes last.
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
                    Check(Redo.name(code), on) {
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

/**
 * Manage models' choice, by language (the 1.0 mock PhoneModels; the desktop's modelsHtml): the
 * person's languages as chips, one shown at a time, as a phone has the width for one list, and More
 * languages, which opens their list; under the chips that language's models as radio cards, ranked
 * as Transcribe again ranks them (Redo.models), two shown, or down to the chosen one, and the rest
 * behind "N more for". The radio is the model for that language (Models.usedFor): for the first,
 * the model in use; for another, what Transcribe again starts on for a transcript in it
 * (Models.chosen). A model not here downloads in its card when chosen, with Cancel, and is the
 * language's once it lands (Models.pick). Under the list, the other size of the chosen one's
 * family.
 */
@Composable
fun ModelPicks(offers: List<Offer>, download: Download?, running: Boolean) {
    val p = pk
    val res = LocalResources.current
    val context = LocalContext.current
    val langs = Models.languages
    var shown by rememberSaveable { mutableStateOf("") }
    val lang = shown.takeIf { it in langs } ?: langs.firstOrNull() ?: return
    var more by rememberSaveable(lang) { mutableStateOf(false) }
    var picking by rememberSaveable { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(
            Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).selectableGroup(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            for (l in langs) Chip(Redo.name(l), l == lang) { shown = l }
            Chip(stringResource(R.string.models_more_langs), null) { picking = true }
        }
        val all = Models.forLanguage(lang)
        val on = Models.usedFor(lang)
        val list = Redo.shown(all, on, more)
        Column(Modifier.selectableGroup(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (o in list) {
                val d = download?.takeIf { it.name == o.name }
                ModelCard(
                    o,
                    lang,
                    on = o.name == on,
                    d = d,
                    // one download at a time, and the model in use stays while a transcription has
                    // it
                    enabled = (download == null || d != null) && !running,
                ) {
                    Models.pick(context, lang, o)
                }
                if (d != null)
                    Row(
                        Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End),
                    ) {
                        PkButton(
                            stringResource(R.string.download_cancel),
                            { Downloads.cancel(context) },
                        )
                        if (d.step == "failed" && !d.retry)
                            PkButton(
                                stringResource(R.string.download_try_again),
                                { Downloads.retry(context) },
                                kind = Kind.Primary,
                            )
                    }
            }
            val left = all.size - list.size
            if (left > 0)
                PkButton(
                    stringResource(R.string.models_more, left, Redo.name(lang)),
                    { more = true },
                    kind = Kind.Ghost,
                    trailing = Icons.down,
                )
        }
        val chosen = all.find { it.name == on }
        val note = all.find { it.name == on }?.let { otherSizeLine(res, it, lang) }
        if (note != null)
            Text(
                note,
                style = Type.small,
                color = p.inkMuted,
                modifier = Modifier.padding(horizontal = 4.dp),
            )
    }
    if (picking)
        LanguagesDialog(offers, langs, { Models.setLanguages(context, it) }, { picking = false })
}

/**
 * A chip (the mock's): a language, on in ink where it is the one shown; More languages (on null)
 * without a fill. 36 dp drawn, 48 to a finger.
 */
@Composable
private fun Chip(text: String, on: Boolean?, onClick: () -> Unit) {
    val p = pk
    val shape = RoundedCornerShape(999.dp)
    Box(
        Modifier.heightIn(min = 48.dp)
            .then(
                if (on != null) Modifier.selectable(on, role = Role.Tab, onClick = onClick)
                else Modifier.control(shape, onClick = onClick)
            ),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text,
            style = Type.ui.copy(fontSize = 15.sp),
            color = if (on == true) p.ground else p.ink,
            maxLines = 1,
            modifier =
                Modifier.clip(shape)
                    .background(
                        when (on) {
                            true -> p.ink
                            false -> p.sunk
                            null -> androidx.compose.ui.graphics.Color.Transparent
                        }
                    )
                    .heightIn(min = 36.dp)
                    .padding(horizontal = if (on == null) 12.dp else 16.dp, vertical = 8.dp),
        )
    }
}

/**
 * A model's radio card (the mock's): its radio and name, and under them its dots in the language
 * and that it is here or what its download takes, and how many languages it writes; while its
 * download goes, how far, and a bar. The one chosen in an ink ring.
 */
@Composable
fun ModelCard(
    o: Offer,
    lang: String,
    on: Boolean,
    d: Download?,
    enabled: Boolean,
    onChoose: () -> Unit,
) {
    val p = pk
    val res = LocalResources.current
    val langs =
        if (o.languages.size > 1) stringResource(R.string.models_n_languages, o.languages.size)
        else Redo.name(o.languages.first())
    val pct = d?.let { if (it.total > 0) (100 * it.got / it.total).toInt() else 0 }
    val sub =
        when {
            d == null ->
                buildAnnotatedString {
                    if (o.have) append(stringResource(R.string.redo_installed))
                    else
                        withStyle(SpanStyle(fontFamily = Fonts.mono, fontSize = 13.sp)) {
                            append(sizeOf(res, o.bytes - o.partial))
                        }
                    append(DOT)
                    append(langs)
                }
            d.step == "failed" ->
                buildAnnotatedString {
                    append(stringResource(R.string.download_stopped_at, mb(d.got), mb(d.total)))
                }
            d.step == "checking" ->
                buildAnnotatedString { append(stringResource(R.string.download_checking)) }
            d.step == "downloading" && !Downloads.online ->
                buildAnnotatedString { append(stringResource(R.string.download_waiting)) }
            else ->
                buildAnnotatedString {
                    append(stringResource(R.string.models_downloading, pct ?: 0))
                }
        }
    Row(
        Modifier.fillMaxWidth()
            .heightIn(min = 48.dp)
            .clip(Corner)
            .background(p.surface)
            .then(if (on) Modifier.border(2.dp, p.ink, Corner) else Modifier)
            .selectable(on, enabled = enabled, role = Role.RadioButton, onClick = onChoose)
            .semantics { selected = on }
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        RadioDot(on)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(
                Models.label(res, o.key),
                style = Type.body.copy(fontSize = 17.sp, fontWeight = FontWeight.W700),
                color = p.ink,
            )
            Text(sub, style = Type.body.copy(fontSize = 14.sp), color = p.inkMuted)
            if (d != null && d.step != "failed") {
                val said = stringResource(R.string.download_bar)
                Box(
                    Modifier.fillMaxWidth()
                        .height(4.dp)
                        .clip(RoundedCornerShape(2.dp))
                        .background(p.sunk)
                        .semantics { contentDescription = said }
                ) {
                    Box(Modifier.fillMaxWidth((pct ?: 0) / 100f).height(4.dp).background(p.plume))
                }
            }
        }
        Dots(Redo.dots(Models.offers, o, lang))
    }
}
