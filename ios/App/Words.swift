import Foundation
import UIKit

/// A line on the console in a debug build, its time first: what a device
/// run is followed by (devicectl --console).
func trace(_ s: @autoclosure () -> String) {
    #if DEBUG
        print(
            String(
                format: "%.3f ", Date().timeIntervalSince1970.truncatingRemainder(dividingBy: 1000))
                + s())
        fflush(stdout)
    #endif
}

/// The dot between two things on a line, a no-break space before it, so
/// that a line breaking there ends with the dot rather than the next one
/// starting with it, as the catalog's strings have it (app.js, DOT).
let dot = "\u{00A0}· "

/// Megabytes as the desktop counts them, a million bytes, whole (app.js, mb).
func mb(_ bytes: Int64) -> String { String(Int64((Double(bytes) / 1e6).rounded())) }

/// The same with the locale's grouping, as a row of Manage models says
/// them: "Stopped at 10 of 2,186 MB" (app.js, num(mb())).
func megabytes(_ bytes: Int64) -> String {
    Int64((Double(bytes) / 1e6).rounded()).formatted(.number.locale(AppLanguage.shared.locale))
}

/// The fraction done, as a whole percent, down (app.js, percent).
func percent(_ x: Double) -> Int { Int(min(max(x, 0), 1) * 100) }

/// About how long is left, to 5 s under a minute, else to the minute
/// (app.js, timeLeft).
func timeLeft(_ s: Double) -> String {
    guard s >= 0, s.isFinite else { return "" }
    if s < 50 {
        return L("time_left_seconds", max(5, Int((s / 5).rounded() * 5)))
    }
    return L("time_left_minutes", Int((s / 60).rounded()))
}

/// "iPhone" or "iPad", for the words that name this device's kind.
var deviceKind: String { UIDevice.current.model }

/// A problem's words, the desktop's for its key (strings.rs, Problem; ui/
/// locales/en.json; Android's Models.kt, words): a download's, a model
/// file's, and anything else as something gone wrong. host is the server's
/// name, for the words that say it.
func words(_ key: String?, host: String = "") -> String {
    switch key {
    case "download.damaged": return L("download_damaged")
    case "download.not_answering": return L("download_not_answering", host)
    case "download.not_found": return L("download_not_found")
    case "download.cant_reach": return L("download_cant_reach", host)
    case "download.connection_lost": return L("download_connection_lost")
    case "download.too_much": return L("download_too_much", host)
    case "download.cant_check": return L("download_cant_check")
    case "download.disk_full": return L("download_disk_full")
    case "download.cant_save": return L("download_cant_save")
    case "model_file.newer": return L("model_file_newer")
    case "model_file.not_model": return L("model_file_not_model")
    case "model_file.cant_open": return L("model_file_cant_open")
    case "model_file.damaged": return L("model_file_damaged")
    case "problem.memory": return L("problem_memory")
    case "decode.unreadable": return L("decode_unreadable")
    case "decode.not_media": return L("decode_not_media")
    case "decode.no_audio": return L("decode_no_audio")
    case "decode.not_found": return L("decode_not_found")
    case "decode.cant_convert": return L("decode_cant_convert")
    default: return L("problem_unexpected")
    }
}

/// A model's names by its offer: the retired v3's its own, by its name,
/// since its key is Parakeet Ultra's ("multilingual") and its row and its
/// question had read "Parakeet Ultra" (the desktop's catalog.NAME); else its
/// key's.
func label(_ o: Offer) -> String {
    o.name == retiredV3 ? L("catalog_parakeet_v3") : label(o.key)
}

func full(_ o: Offer) -> String {
    o.name == retiredV3 ? L("catalog_parakeet_v3_full") : full(o.key)
}

private let retiredV3 = "parakeet-tdt-0.6b-v3"

/// A catalog model's words, as the desktop's window has them (catalog.KEY).
func label(_ key: String) -> String {
    switch key {
    case "english": return L("catalog_english")
    case "multilingual": return L("catalog_multilingual")
    case "cohere-nano": return L("catalog_cohere_nano")
    case "cohere": return L("catalog_cohere")
    case "gigaam": return L("catalog_gigaam")
    case "haas": return L("catalog_haas")
    default: return key
    }
}

/// A catalog model's full name, a list's: the model menu's rows, Manage
/// models' and the cards' (catalog.KEY.full): "Cohere Transcribe 2 Nano",
/// where the menu's button and a sentence say "Cohere nano".
func full(_ key: String) -> String {
    switch key {
    case "english": return L("catalog_english_full")
    case "multilingual": return L("catalog_multilingual_full")
    case "cohere-nano": return L("catalog_cohere_nano_full")
    case "cohere": return L("catalog_cohere_full")
    case "gigaam": return L("catalog_gigaam_full")
    case "haas": return L("catalog_haas_full")
    default: return label(key)
    }
}

func about(_ key: String) -> String {
    switch key {
    case "english": return L("catalog_english_about")
    case "multilingual": return L("catalog_multilingual_about")
    case "cohere-nano": return L("catalog_cohere_nano_about")
    case "cohere": return L("catalog_cohere_about")
    case "gigaam": return L("catalog_gigaam_about")
    case "haas": return L("catalog_haas_about")
    default: return ""
    }
}
