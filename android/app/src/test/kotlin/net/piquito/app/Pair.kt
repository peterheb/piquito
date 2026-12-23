package net.piquito.app

import java.io.File

// The catalog of a phone that runs its models on the CPU, with the sizes models.json gives, for the
// tests of a general model and Haas beside it (editions.rs, beside and recommend_set).

const val NANO = "cohere-transcribe-2.0-nano"
const val TWO_B = "cohere-transcribe-2.0"
const val ULTRA = "parakeet-ultra"
const val GIGAAM = "gigaam-multilingual-v2"
const val HAAS = "haas-ja-v1.5"
const val V2 = "parakeet-tdt-0.6b-v2"

private val COHERE =
    listOf("ar", "de", "el", "en", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt", "vi", "zh")

/** Its models in its order, those of here downloaded, kept bytes of Haas's stopped download. */
fun pairOffers(vararg here: String, kept: Long = 0): List<Offer> {
    fun offer(name: String, key: String, by: String, bytes: Long, languages: List<String>): Offer {
        val have = name in here
        return Offer(
            name,
            key,
            languages,
            "",
            "cpu",
            if (have) Runs("cpu", File("$name.pkf"), null) else null,
            null,
            if (have) null
            else Get(Get.DOWNLOAD, bytes, if (name == HAAS) kept else 0, listOf("$name.pkf")),
            bytes,
            listOf(File("$name.pkf")),
            Part(File("$name.pkf"), bytes, ""),
            taken = if (have) bytes else 0,
            by = by,
            clean = key.startsWith("cohere"),
            beside =
                if (key.startsWith("cohere")) listOf(Beside("ja", HAAS, HAAS in here))
                else emptyList(),
        )
    }
    return listOf(
        offer(NANO, "cohere-nano", "Cohere", 479_008_068, COHERE),
        offer(TWO_B, "cohere", "Cohere", 2_186_342_916, COHERE),
        offer(ULTRA, "multilingual", "NVIDIA", 647_552_900, listOf("de", "en", "es", "fr", "ru")),
        offer(GIGAAM, "gigaam", "ai-sage", 791_869_316, listOf("en", "kk", "ru")),
        offer(HAAS, "haas", "Third Intelligence", 626_432_004, listOf("ja")),
        offer(V2, "english", "NVIDIA", 624_480_196, listOf("en")),
    )
}

/**
 * The core's list for languages (editions.rs, ranked) as such a phone has it: nano recommended, and
 * with Japanese and another language Haas beside it, or Haas alone for Japanese alone; then those
 * that take more of the languages. Units are 5 for the two of Cohere's and Haas, 4 for the others.
 */
fun pairRank(offers: List<Offer>, languages: List<String>): List<Ranked> {
    val first = if (languages == listOf("ja")) HAAS else NANO
    return offers
        .map { o ->
            val units = if (o.name in listOf(NANO, TWO_B, HAAS)) 5 else 4
            Ranked(
                o.name,
                o.name == first,
                if (o.name == first) "accurate" else null,
                languages.map { l -> l to if (l in o.languages) units else null },
                emptyList(),
                if (o.name == TWO_B) 1 else 3,
                o.bytes,
                if (o.name == HAAS && first == NANO && "ja" in languages) "ja" else null,
            )
        }
        .sortedWith(
            compareByDescending<Ranked> { it.recommended }
                .thenByDescending { it.beside != null }
                .thenBy { it.lacks.size }
        )
}
