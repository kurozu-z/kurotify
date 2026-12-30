//! UI language: system detection, persistence and a small JSON catalog (RU / EN).
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

/// Every language but English: its files, its tag, its own name, what groups its thousands and how
/// it writes a date. The picker shows them in this order.
macro_rules! languages {
    ($($id:ident $file:literal $tag:literal $name:literal $group:literal $date:literal;)*) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum Language {
            #[default]
            English,
            $($id,)*
        }

        const COUNT: usize = 1 + [$($file),*].len();

        impl Language {
            pub const ALL: [Self; COUNT] = [Self::English, $(Self::$id,)*];

            fn info(self) -> Info {
                let (file, tag, name, group, date) = match self {
                    Self::English => ("en", "en-US", "English", ',', ""),
                    $(Self::$id => ($file, $tag, $name, $group, $date),)*
                };
                Info { file, tag, name, group, date }
            }

            fn texts(self) -> Option<[&'static str; 2]> {
                match self {
                    Self::English => None,
                    $(Self::$id => Some([
                        include_str!(concat!($file, "_a.json")),
                        include_str!(concat!($file, "_b.json")),
                    ]),)*
                }
            }
        }
    };
}
struct Info {
    file: &'static str,
    tag: &'static str,
    name: &'static str,
    group: char,
    date: &'static str,
}
languages! {
    Russian "ru" "ru-RU" "Русский" '\u{a0}' "d.m.y";
}

impl Language {
    /// Name shown in the language picker, always in that language.
    pub fn native_name(self) -> &'static str {
        self.info().name
    }

    /// Between the whole part of a number and its fraction.
    pub fn decimal(self) -> char {
        if self.info().group == ',' { '.' } else { ',' }
    }

    /// The locale that decides between the Chinese, Japanese and Korean forms of a character.
    pub fn glyphs(self) -> &'static str {
        "en-US"
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> Self {
        Self::ALL.get(i).copied().unwrap_or_default()
    }

    pub fn from_locale(locale: &str) -> Self {
        let locale = locale.trim().to_ascii_lowercase();
        let code = locale.split(['_', '-', '.', '@']).next().unwrap_or("");
        match code {
            "ru" | "be" | "kk" => Self::Russian,
            _ => Self::English,
        }
    }

    /// Best-effort system UI locale on a first launch.
    pub fn detect() -> Self {
        if cfg!(test) {
            return Self::English;
        }
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            extern "system" {
                fn GetUserDefaultUILanguage() -> u16;
                fn LCIDToLocaleName(id: u32, name: *mut u16, len: i32, flags: u32) -> i32;
            }
            let mut name = [0u16; 85];
            let len = unsafe {
                LCIDToLocaleName(GetUserDefaultUILanguage().into(), name.as_mut_ptr(), name.len() as i32, 0)
            };
            // The length counts the zero at the end.
            return Self::from_locale(&String::from_utf16_lossy(&name[..(len.max(1) - 1) as usize]));
        }
        #[cfg(not(windows))]
        {
            let env = ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"]
                .iter()
                .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
                .unwrap_or_default();
            let locale = if env.is_empty() || env == "C" || env == "POSIX" {
                #[cfg(target_os = "macos")]
                {
                    std::process::Command::new("defaults")
                        .args(["read", "-g", "AppleLanguages"])
                        .output()
                        .map(|o| first_language(&String::from_utf8_lossy(&o.stdout)).to_owned())
                        .unwrap_or_default()
                }
                #[cfg(not(target_os = "macos"))]
                String::new()
            } else {
                env
            };
            Self::from_locale(&locale)
        }
    }
}

/// The first entry of a list as `defaults` prints it, one quoted language on each line.
#[cfg(any(target_os = "macos", test))]
fn first_language(list: &str) -> &str {
    list.split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_').find(|s| !s.is_empty()).unwrap_or("")
}

type Catalog = HashMap<String, String>;

fn catalog(lang: Language) -> Option<&'static Catalog> {
    static CATALOGS: [OnceLock<Catalog>; COUNT] = [const { OnceLock::new() }; COUNT];
    let [a, b] = lang.texts()?;
    Some(CATALOGS[lang.index()].get_or_init(|| {
        let mut map: Catalog = serde_json::from_str(a).expect("language catalog a");
        let more: Catalog = serde_json::from_str(b).expect("language catalog b");
        map.extend(more);
        map
    }))
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn current() -> Language {
    Language::from_index(CURRENT.load(Ordering::Relaxed) as usize)
}

pub fn set(language: Language) {
    CURRENT.store(language.index() as u8, Ordering::Relaxed);
    let tag = language.info().tag;
    let short = tag.split('-').next().unwrap_or(tag);
    let more = if language == Language::English { "" } else { ",en;q=0.8" };
    kurotify_core::client::set_accept_language(Some(format!("{tag},{short};q=0.9{more}")));
}

pub fn lookup(language: Language, key: &str) -> Option<&'static str> {
    catalog(language)?.get(key).map(String::as_str)
}

/// Every key with its text in this language.
#[cfg(all(test, feature = "lab"))]
pub fn texts(language: Language) -> Vec<(&'static str, &'static str)> {
    let keys = catalog(Language::Russian).into_iter().flatten().map(|(key, _)| key.as_str());
    keys.map(|key| (key, lookup(language, key).unwrap_or_else(|| key.split('|').next().unwrap_or(key)))).collect()
}

/// Keys that render as `text` in the current language. Used by in-app search
/// so both the shown translation and the original English label match.
pub fn keys_for(text: &str) -> Vec<&'static str> {
    let mut keys = Vec::new();
    if let Some(map) = catalog(current()) {
        for (key, value) in map {
            if value.as_str() == text {
                keys.push(key.as_str());
            }
        }
    }
    keys
}

/// Translates a static UI key in the current language. What follows a `|` tells apart uses of one
/// English text that other languages word differently, and is not shown.
pub fn tr<'a>(key: &'a str) -> &'a str {
    match lookup(current(), key) {
        Some(s) => s,
        None => key.split('|').next().unwrap_or(key),
    }
}

/// Which form of a noun goes with `n`: for one, for a few, or for many.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plural {
    One,
    Few,
    Many,
}
pub fn plural(language: Language, n: u64) -> Plural {
    let (ten, hundred) = (n % 10, n % 100);
    let teen = (11..=19).contains(&hundred);
    let (one, few) = match language {
        Language::Russian => (ten == 1 && !teen, (2..=4).contains(&ten) && !teen),
        Language::English => (n == 1, false),
    };
    if one {
        Plural::One
    } else if few {
        Plural::Few
    } else {
        Plural::Many
    }
}
/// A number with its noun, from the templates `one` and `many`, where `{count}` is the number. The
/// form for a few is in the catalogs under `many` with `|few` behind it.
pub fn tn(one: &str, many: &str, n: u64) -> String {
    let count = format_count(n);
    let args = [("count", count.as_str())];
    match plural(current(), n) {
        Plural::One => tf(one, &args),
        Plural::Few => tf(&format!("{many}|few"), &args),
        Plural::Many => tf(many, &args),
    }
}

/// Translates a template key containing `{name}` placeholders and fills them.
pub fn tf(pattern: &str, args: &[(&str, &str)]) -> String {
    let mut out = tr(pattern).to_owned();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// Translates a generic label that `kurotify_core` produces in English in place
/// of Spotify metadata. Any other text is a real name and stays untouched.
pub fn label(text: &str) -> &str {
    match text {
        "Album" | "Artist" | "Audiobook" | "Author" | "Chapter" | "Collection" | "Compilation"
        | "EP" | "Episode" | "Genre" | "Item" | "Listen now" | "Other" | "Playlist" | "Podcast"
        | "Profile" | "Show" | "Single" | "Track" | "Unavailable" | "Unknown"
        | "Unknown artist" | "You" => tr(text),
        _ => text,
    }
}

/// Translates the generic part of a card subtitle: `Album`, `Track · Artist`, `2024 · Single`
/// or `12 followers`.
pub fn subtitle(text: &str) -> String {
    if let Some(n) = text.strip_suffix(" followers").and_then(|n| n.parse().ok()) {
        return tn("{count} follower", "{count} followers", n);
    }
    match text.split_once(" · ") {
        Some((year, kind)) if year.bytes().all(|b| b.is_ascii_digit()) => {
            format!("{year} · {}", label(kind))
        }
        Some((kind, detail)) => format!("{} · {detail}", label(kind)),
        None => label(text).to_owned(),
    }
}

/// Groups thousands the way the current language does.
pub fn format_count(n: u64) -> String {
    count_in(current(), n)
}
fn count_in(language: Language, n: u64) -> String {
    let text = kurotify_core::catalog::format_count(n);
    text.replace(',', language.info().group.encode_utf8(&mut [0; 4]))
}

/// A date in the numbers of the current language, with its year if there is one.
pub fn format_date(year: Option<&str>, month: usize, day: usize) -> String {
    date_in(current(), year, month, day)
}
fn date_in(language: Language, year: Option<&str>, month: usize, day: usize) -> String {
    let order = match language {
        Language::English => "y-m-d",
        language => language.info().date,
    };
    let between = ['.', '/', '-', ' '];
    let order = match (year, order.strip_prefix('y'), order.strip_suffix('y')) {
        (None, Some(rest), _) => rest.trim_start_matches(between),
        (None, _, Some(rest)) => rest.trim_end_matches(between),
        _ => order,
    };
    let (day, month) = (format!("{day:02}"), format!("{month:02}"));
    order.replace('d', &day).replace('m', &month).replace('y', year.unwrap_or_default())
}

pub fn format_duration_long(ms: u64) -> String {
    let minutes = ms / 60_000;
    let (h, m) = ((minutes / 60).to_string(), (minutes % 60).to_string());
    if minutes >= 60 {
        tf("{h} hr {m} min", &[("h", &h), ("m", &m)])
    } else {
        tf("{m} min", &[("m", &m)])
    }
}

pub fn stored_language() -> Option<Language> {
    let path = kurotify_core::user_data::data_dir().join("interface.json");
    let bytes = std::fs::read(path).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    serde_json::from_value(value.get("language")?.clone()).ok()
}

/// Persists the chosen UI language before a full session is active (e.g. first-launch screen).
pub fn store_language(language: Language) {
    let path = kurotify_core::user_data::data_dir().join("interface.json");
    let old = kurotify_core::user_data::read_settings(&path);
    let mut all = old
        .as_ref()
        .and_then(|b| serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(b).ok())
        .unwrap_or_default();
    all.insert("language".into(), serde_json::json!(language));
    let _ = kurotify_core::user_data::write_settings(
        &path,
        serde_json::Value::Object(all).to_string().as_bytes(),
    );
}

/// Called once when the app starts, before the welcome/login screen is drawn.
/// Defaults to English until the user explicitly chooses a language.
pub fn init_for_launch() -> Language {
    let language = stored_language().unwrap_or(Language::English);
    set(language);
    language
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locales_map_to_supported_languages() {
        assert_eq!(Language::from_locale("ru_RU.UTF-8"), Language::Russian);
        assert_eq!(Language::from_locale("en_US"), Language::English);
        assert_eq!(Language::from_locale("de_DE"), Language::English);
        assert_eq!(Language::from_locale(""), Language::English);
        for language in Language::ALL {
            assert_eq!(Language::from_locale(language.info().tag), language);
        }
    }

    #[test]
    fn a_saved_language_is_still_known() {
        assert_eq!(serde_json::from_value::<Language>("english".into()).unwrap(), Language::English);
        assert_eq!(serde_json::from_value::<Language>("russian".into()).unwrap(), Language::Russian);
    }

    #[test]
    fn dates_and_numbers_follow_the_language() {
        let of = |l, n| (date_in(l, Some("2026"), 2, 9), date_in(l, None, 2, 9), count_in(l, n));
        let is = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        assert_eq!(of(Language::Russian, 1234), is("09.02.2026", "09.02", "1\u{a0}234"));
        assert_eq!(of(Language::English, 1234), is("2026-02-09", "02-09", "1,234"));
    }

    #[test]
    fn the_first_language_of_macos_counts() {
        let first = |list| Language::from_locale(first_language(list));
        assert_eq!(first("(\n    \"en-US\",\n    \"ru-RU\"\n)\n"), Language::English);
        assert_eq!(first("(\n    \"ru-RU\",\n    en\n)\n"), Language::Russian);
        assert_eq!(first(""), Language::English);
    }

    #[test]
    fn native_names_and_indices_round_trip() {
        assert_eq!(Language::Russian.native_name(), "Русский");
        assert_eq!(Language::English.native_name(), "English");
        for (i, language) in Language::ALL.into_iter().enumerate() {
            assert_eq!(language.index(), i);
            assert_eq!(Language::from_index(i), language);
        }
    }

    #[test]
    fn nouns_follow_their_number() {
        use Plural::*;
        let ru = [1, 2, 5, 11, 12, 21, 22, 111, 112].map(|n| plural(Language::Russian, n));
        assert_eq!(ru, [One, Few, Many, Many, Many, One, Few, Many, Many]);
        assert_eq!([0, 1, 2].map(|n| plural(Language::English, n)), [Many, One, Many]);
        assert_eq!(lookup(Language::Russian, "{count} followers|few"), Some("{count} подписчика"));
    }

    #[test]
    fn no_letter_became_a_question_mark() {
        for language in Language::ALL {
            for (key, text) in catalog(language).into_iter().flatten() {
                let letters: Vec<char> = text.chars().collect();
                let lost = letters.windows(2).any(|w| w[0] == '?' && (w[1] == '?' || w[1].is_alphabetic()));
                assert!(!lost, "{language:?} {key:?}: {text:?}");
            }
        }
    }

    #[test]
    fn translates_core_labels_and_templates() {
        assert_eq!(lookup(Language::Russian, "Settings"), Some("Настройки"));
        assert_eq!(lookup(Language::Russian, "Welcome to Kurotify"), Some("Добро пожаловать в Kurotify"));
        assert_eq!(lookup(Language::Russian, "About Kurotify"), Some("О Kurotify"));
    }
}
