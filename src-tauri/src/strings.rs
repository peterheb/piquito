//! The words the window shows, in one place: ui/locales/en.json, a key for
//! each, which the page reads (main.rs hands it over before the page's
//! scripts run) and Rust reads for the few things it draws itself: the menu
//! bar, the Windows system menu, the file dialogs' filters, macOS's password
//! prompt. A translation is another file of the same keys beside it,
//! ui/locales/<language>.json, which Weblate writes: the app takes the one
//! for the first of the system's languages that has one (lang), with
//! English under it for any key it lacks. A key of plural forms is several,
//! key_one, key_other and whichever others the language has (key_few,
//! key_many), as i18next names them, so that Weblate asks each language for
//! its own forms. piquito-cli and the engine stay English.
//!
//! What went wrong travels as a Problem, a key and its values, and the
//! particulars (an OS's error, a server's answer) apart from it, which stay
//! as they were said: the window words the one and folds the other away.

use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::sync::{OnceLock, RwLock};

const EN: &str = include_str!("../../ui/locales/en.json");

// LOCALES, each translation by its language's tag (build.rs, locales)
include!(concat!(env!("OUT_DIR"), "/locales.rs"));

/// The plural forms a key may have (Intl.PluralRules, CLDR's).
const FORMS: &[&str] = &["zero", "one", "two", "few", "many", "other"];

/// The words in scripts/pseudo.py's pseudo-language, which a debug build
/// run with PIQUITO_PSEUDO=1, or with en-XA chosen, takes for English: longer, accented and
/// bracketed, to show whether the window holds a language less compact
/// than English, a string cut short, and one hard-coded or put together
/// from pieces. Not in a release build.
#[cfg(debug_assertions)]
const PSEUDO: &str = include_str!("../../ui/locales/en-XA.json");

fn pseudo() -> bool {
    #[cfg(debug_assertions)]
    if std::env::var_os("PIQUITO_PSEUDO").is_some() {
        return true;
    }
    false
}

/// The languages there are words in: English, the translations, and in a
/// debug build the pseudo-language.
pub fn languages() -> Vec<&'static str> {
    let mut all = vec!["en"];
    all.extend(LOCALES.iter().map(|(tag, _)| *tag));
    if cfg!(debug_assertions) {
        all.push("en-XA");
    }
    all
}

fn parse(json: &str) -> Map<String, Value> {
    serde_json::from_str(json).expect("ui/locales' catalogs are JSON objects")
}

/// English's words.
fn english() -> &'static Map<String, Value> {
    static C: OnceLock<Map<String, Value>> = OnceLock::new();
    C.get_or_init(|| parse(EN))
}

/// The system's languages, its person's first choice first, as BCP 47 tags
/// (pt-BR); PIQUITO_LANG, where it is set, before them, to see a translation
/// without changing the system's.
fn preferred() -> Vec<String> {
    let mut tags: Vec<String> = std::env::var("PIQUITO_LANG").into_iter().collect();
    tags.extend(system_languages());
    tags
}

/// macOS's list (Language & Region), as NSLocale has it: the person's own,
/// which a Mac app's choice among its own translations would narrow to
/// English, the only one the bundle declares.
#[cfg(target_os = "macos")]
fn system_languages() -> Vec<String> {
    use objc2::{class, msg_send, runtime::AnyObject};
    use std::ffi::{c_char, CStr};
    let mut out = vec![];
    // SAFETY: NSLocale's class method returns an NSArray of NSStrings,
    // which the autorelease pool keeps while they are read here
    unsafe {
        let list: *mut AnyObject = msg_send![class!(NSLocale), preferredLanguages];
        if list.is_null() {
            return out;
        }
        let n: usize = msg_send![list, count];
        for i in 0..n {
            let tag: *mut AnyObject = msg_send![list, objectAtIndex: i];
            let c: *const c_char = msg_send![tag, UTF8String];
            if !c.is_null() {
                out.push(CStr::from_ptr(c).to_string_lossy().into_owned());
            }
        }
    }
    out
}

/// Windows's display languages (Settings, Time & language), the first the
/// one its menus are in.
#[cfg(windows)]
fn system_languages() -> Vec<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserPreferredUILanguages(
            flags: u32,
            n: *mut u32,
            buf: *mut u16,
            len: *mut u32,
        ) -> i32;
    }
    const MUI_LANGUAGE_NAME: u32 = 0x8;
    let (mut n, mut len) = (0u32, 0u32);
    // SAFETY: the first call asks only for the length, the second fills a
    // buffer of that length: a list of tags, each ended by a NUL
    unsafe {
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, std::ptr::null_mut(), &mut len)
            == 0
        {
            return vec![];
        }
        let mut buf = vec![0u16; len as usize];
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, buf.as_mut_ptr(), &mut len) == 0 {
            return vec![];
        }
        buf.split(|&c| c == 0)
            .filter(|t| !t.is_empty())
            .map(String::from_utf16_lossy)
            .collect()
    }
}

/// Linux's, as gettext reads them: LANGUAGE's list, then the locale's
/// (LC_ALL, LC_MESSAGES, LANG), pt_BR.UTF-8 as pt-BR; C and POSIX are none.
#[cfg(not(any(target_os = "macos", windows)))]
fn system_languages() -> Vec<String> {
    let mut out = vec![];
    for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        let Ok(v) = std::env::var(var) else { continue };
        for one in v.split(':') {
            let tag = one.split(['.', '@']).next().unwrap_or("").replace('_', "-");
            if !tag.is_empty() && tag != "C" && tag != "POSIX" {
                out.push(tag);
            }
        }
    }
    out
}

/// The translation's tag for one of the system's languages: its whole tag,
/// then fewer subtags (zh-Hans-CN, zh-Hans, zh), then another of its
/// language's (pt-BR for pt-PT, where only Brazil's is here); "en" for
/// English, which every key is in.
fn translation_for(tag: &str, have: &[&'static str]) -> Option<&'static str> {
    let tag = tag.replace('_', "-");
    let lang = tag.split('-').next().unwrap_or("").to_ascii_lowercase();
    if lang == "en" {
        return Some("en");
    }
    let mut t = tag.as_str();
    loop {
        if let Some(h) = have.iter().find(|h| h.eq_ignore_ascii_case(t)) {
            return Some(h);
        }
        match t.rfind('-') {
            Some(i) => t = &t[..i],
            None => break,
        }
    }
    have.iter()
        .find(|h| {
            h.split('-')
                .next()
                .is_some_and(|l| l.eq_ignore_ascii_case(&lang))
        })
        .copied()
}

/// The window's language and its words, as they are now.
#[derive(Clone, Copy)]
struct Now {
    lang: &'static str,
    words: &'static Map<String, Value>,
}

static NOW: RwLock<Option<Now>> = RwLock::new(None);

fn now() -> Now {
    if let Some(n) = *NOW.read().unwrap() {
        return n;
    }
    choose(None);
    NOW.read().unwrap().expect("choose sets it")
}

/// The system's: the translation for the first of its languages that has
/// one, else English.
pub fn system() -> &'static str {
    let have: Vec<&'static str> = LOCALES.iter().map(|(tag, _)| *tag).collect();
    preferred()
        .iter()
        .find_map(|t| translation_for(t, &have))
        .unwrap_or("en")
}

/// The window's language from now on: tag, one of languages(), or the
/// system's, for None or for one there are no words in (a translation this
/// build hasn't). Chosen in the page's Select language (app.js), which looks
/// at a translation without a change to the system's, and kept in the
/// settings for the next start. PIQUITO_LANG and PIQUITO_PSEUDO are for one
/// run, and are over it at the start (main.rs).
pub fn choose(tag: Option<&str>) {
    let lang = if pseudo() {
        "en-XA"
    } else {
        languages()
            .into_iter()
            .find(|l| Some(*l) == tag)
            .unwrap_or_else(system)
    };
    // each choice's words are kept for the run: a few hundred KB for each
    // time a tester changes it
    let words = Box::leak(Box::new(words_in(lang)));
    *NOW.write().unwrap() = Some(Now { lang, words });
}

/// The window's language, as the page and its formats take it: the
/// pseudo-language's window is English's.
pub fn lang() -> &'static str {
    match now().lang {
        "en-XA" => "en",
        l => l,
    }
}

/// key, or a plural form of a key English has: what a translation may say.
fn known(english: &Map<String, Value>, key: &str) -> bool {
    english.contains_key(key)
        || key.rsplit_once('_').is_some_and(|(base, form)| {
            FORMS.contains(&form) && english.contains_key(&format!("{base}_other"))
        })
}

/// A language's words: English's, with the translation's over them, each
/// key it says that English has, or a plural form English's language lacks.
fn words_in(lang: &str) -> Map<String, Value> {
    #[cfg(debug_assertions)]
    if lang == "en-XA" {
        return parse(PSEUDO);
    }
    let mut words = english().clone();
    if let Some((_, theirs)) = LOCALES.iter().find(|(tag, _)| *tag == lang) {
        for (k, v) in parse(theirs) {
            if v.as_str().is_some_and(|s| !s.is_empty()) && known(english(), &k) {
                words.insert(k, v);
            }
        }
    }
    words
}

/// The window's words.
fn catalog() -> &'static Map<String, Value> {
    now().words
}

/// The catalog, as JSON, for the page.
pub fn json() -> String {
    serde_json::to_string(catalog()).expect("the catalog as JSON")
}

/// key's words in words, {name} filled from args; a key it lacks is
/// itself, which the tests (all_keys_are_in_the_catalog) keep from
/// happening. A plural key's "other" form: Rust words nothing by count.
fn fill(words: &Map<String, Value>, key: &str, args: &[(&str, &str)]) -> String {
    let found = words
        .get(key)
        .or_else(|| words.get(&format!("{key}_other")))
        .and_then(Value::as_str)
        .unwrap_or(key);
    let mut out = found.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// key's words in the window's language.
pub fn tf(key: &str, args: &[(&str, &str)]) -> String {
    fill(catalog(), key, args)
}

pub fn t(key: &str) -> String {
    tf(key, &[])
}

/// What went wrong: the catalog's key for it, the values its words take, and
/// the particulars, as whatever reported it put them ("" for none).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Problem {
    pub key: &'static str,
    pub args: BTreeMap<&'static str, String>,
    pub detail: String,
}

impl Problem {
    pub fn new(key: &'static str) -> Problem {
        Problem {
            key,
            ..Default::default()
        }
    }

    pub fn with(mut self, name: &'static str, value: impl Into<String>) -> Problem {
        self.args.insert(name, value.into());
        self
    }

    pub fn detail(mut self, detail: impl ToString) -> Problem {
        self.detail = detail.to_string();
        self
    }

    /// Its words, in English, for piquito-cli.
    pub fn words(&self) -> String {
        let args: Vec<(&str, &str)> = self.args.iter().map(|(k, v)| (*k, v.as_str())).collect();
        fill(english(), self.key, &args)
    }

    /// Its words and its particulars, in a line, for piquito-cli.
    pub fn line(&self) -> String {
        match self.detail.as_str() {
            "" => self.words(),
            d => format!("{} ({})", self.words(), d.replace('\n', "; ")),
        }
    }
}

/// What should not happen and has no words of its own: "Something went
/// wrong", and what said so as the particulars.
impl From<String> for Problem {
    fn from(detail: String) -> Problem {
        Problem::new("problem.unexpected").detail(detail)
    }
}

impl From<&str> for Problem {
    fn from(detail: &str) -> Problem {
        Problem::from(detail.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// Keys put together at run time, which no file names whole: each catalog
    /// model's name and languages (model.rs, Entry::key; app.js, labelOf),
    /// what a credited model does, by its task (app.js, the Models sheet),
    /// a GPU's arithmetic, by the engine's tier (app.js, About's tooltip),
    /// and a language's name where the system has none (app.js, langName).
    const MADE: &[&str] = &["catalog.", "credits.task.", "about.gpu_tier", "lang."];

    /// How a key is named, up to its opening quote: the page's data-t
    /// attributes and t calls, and Rust's t, tf, Problem::new and Unreadable.
    /// A call's key may be on the next line, where a formatter puts it.
    const NAMED: &[&str] = &[
        "data-t=",
        "data-t-html=",
        "data-t-aria-label=",
        "data-t-title=",
        "data-t-placeholder=",
        "t(",
        "tf(",
        "Problem::new(",
        "Unreadable(",
    ];

    /// The keys named in text: after each of NAMED, not inside a longer name
    /// (set( is not t(), past any white space, the key in quotes.
    fn named(text: &str) -> Vec<String> {
        let mut out = vec![];
        for pre in NAMED {
            let mut at = 0;
            while let Some(i) = text[at..].find(pre) {
                let (begin, after) = (at + i, at + i + pre.len());
                at = after;
                let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == ':';
                if text[..begin].chars().next_back().is_some_and(word) {
                    continue;
                }
                let rest = text[after..].trim_start();
                let Some(rest) = rest.strip_prefix('"') else {
                    continue;
                };
                let key: String = rest
                    .chars()
                    .take_while(|c| {
                        c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_' || *c == '.'
                    })
                    .collect();
                if !key.is_empty() && rest[key.len()..].starts_with('"') {
                    out.push(key);
                }
            }
        }
        out
    }

    /// Every language Select language offers has words, English's under it.
    #[test]
    fn every_language_has_words() {
        let all = languages();
        assert_eq!(all[0], "en");
        for l in &all {
            let w = words_in(l);
            assert!(w.len() >= english().len(), "{l}: {} words", w.len());
            assert_eq!(w == *english(), *l == "en", "{l}");
        }
        assert!(all.contains(&system()));
    }

    /// The pseudo-language has every key English has, and no other: it is
    /// made again (scripts/pseudo.py) whenever English changes.
    #[cfg(debug_assertions)]
    #[test]
    fn pseudo_language_is_current() {
        let keys = |s: &str| -> BTreeSet<String> {
            serde_json::from_str::<Map<String, Value>>(s)
                .unwrap()
                .keys()
                .cloned()
                .collect()
        };
        assert_eq!(
            keys(EN),
            keys(PSEUDO),
            "ui/locales/en-XA.json is stale: run scripts/pseudo.py"
        );
    }

    /// Every key the page (ui/index.html, ui/app.js) and the app's Rust name
    /// is in the catalog, and the catalog has none that nothing names.
    #[test]
    fn all_keys_are_in_the_catalog() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut files = vec![root.join("ui/index.html"), root.join("ui/app.js")];
        for e in std::fs::read_dir(root.join("src-tauri/src"))
            .unwrap()
            .flatten()
        {
            if e.path().extension().is_some_and(|x| x == "rs") {
                files.push(e.path());
            }
        }
        let texts: Vec<String> = files
            .iter()
            .map(|f| std::fs::read_to_string(f).unwrap())
            .collect();
        let used: BTreeSet<String> = texts.iter().flat_map(|t| named(t)).collect();
        // a key of plural forms by the name its callers give it
        let base = |k: &str| -> String {
            match k.rsplit_once('_') {
                Some((b, f))
                    if FORMS.contains(&f) && english().contains_key(&format!("{b}_other")) =>
                {
                    b.to_string()
                }
                _ => k.to_string(),
            }
        };
        let have: BTreeSet<String> = english().keys().map(|k| base(k)).collect();
        let missing: Vec<_> = used.difference(&have).collect();
        assert!(
            missing.is_empty(),
            "named but not in ui/locales/en.json: {missing:?}"
        );
        // a key chosen among others (t(on ? "a" : "b"), a match's arms) is
        // named only as its quoted self
        let quoted = |k: &str| texts.iter().any(|t| t.contains(&format!("\"{k}\"")));
        let unused: Vec<_> = have
            .iter()
            .filter(|k| !quoted(k) && !MADE.iter().any(|m| k.starts_with(m)))
            .collect();
        assert!(
            unused.is_empty(),
            "in ui/locales/en.json but named nowhere: {unused:?}"
        );
    }

    /// The Mac's bundle declares English and every translation, so that
    /// macOS's own parts of the window are in the window's language.
    #[test]
    fn the_store_packages_name_every_translation() {
        let plist = include_str!("../Info.plist");
        let at = plist
            .find("<key>CFBundleLocalizations</key>")
            .expect("CFBundleLocalizations");
        let list = &plist[at..plist[at..].find("</array>").map(|e| at + e).unwrap()];
        let named: Vec<&str> = list
            .split("<string>")
            .skip(1)
            .filter_map(|s| s.split("</string>").next())
            .collect();
        let mut have = vec!["en"];
        have.extend(LOCALES.iter().map(|(tag, _)| *tag));
        assert_eq!(
            named, have,
            "src-tauri/Info.plist's CFBundleLocalizations is not ui/locales'"
        );
        // and the Microsoft Store's package, by which the store lists them
        let manifest = include_str!("../windows/msix/AppxManifest.xml");
        let named: Vec<&str> = manifest
            .split("<Resource Language=\"")
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .collect();
        have[0] = "en-us";
        assert_eq!(
            named, have,
            "AppxManifest.xml's Resources are not ui/locales'"
        );
    }

    #[test]
    fn a_language_finds_its_translation() {
        let have = ["de", "pt-BR", "zh-Hans"];
        assert_eq!(translation_for("de-AT", &have), Some("de"));
        assert_eq!(translation_for("pt_PT", &have), Some("pt-BR"));
        assert_eq!(translation_for("zh-Hans-CN", &have), Some("zh-Hans"));
        assert_eq!(translation_for("en-GB", &have), Some("en"));
        assert_eq!(translation_for("fr-FR", &have), None);
    }

    #[test]
    fn a_translation_says_only_what_english_has() {
        let en = parse(r#"{"a": "A", "n_one": "{n} file", "n_other": "{n} files"}"#);
        assert!(known(&en, "a"));
        // Polish's forms, which English has no use for
        assert!(known(&en, "n_few") && known(&en, "n_many"));
        assert!(!known(&en, "b") && !known(&en, "a_few"));
        assert_eq!(fill(&en, "n", &[("n", "2")]), "2 files");
    }

    /// A key named as a plural's form (key_one, key_many) is one, beside
    /// its key_other: i18next and Weblate's i18next v4 read every such name
    /// as a form, so setup.why_accurate_many would have been a form of
    /// setup.why_accurate, and credits.task_other one of credits.task.
    #[test]
    fn only_a_plural_is_named_as_its_forms() {
        let en = parse(EN);
        let odd: Vec<&String> = en
            .keys()
            .filter(|k| {
                k.rsplit_once('_').is_some_and(|(base, form)| {
                    FORMS.contains(&form) && !en.contains_key(&format!("{base}_other"))
                })
            })
            .collect();
        assert!(
            odd.is_empty(),
            "named as a plural's form, with no key_other beside it: {odd:?}"
        );
    }

    #[test]
    fn values_fill_and_unknown_keys_are_themselves() {
        let unknown = "no.such.key";
        assert_eq!(tf(unknown, &[]), unknown);
        let p = Problem::new("problem.unexpected").detail("a\nb");
        assert!(p.line().ends_with("(a; b)"), "{}", p.line());
    }
}
