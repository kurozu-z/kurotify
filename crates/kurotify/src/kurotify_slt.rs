//! [SLT] Multi-provider Spicy Lyric Translator with local disk cache, Syncify backup helpers,
//! and Spotify-style release-date formatting for Kurotify.

use kurotify_core::user_data;
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::Duration;

/// All supported translation backends for [SLT] Spicy Lyric Translator.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SltProvider {
    #[default]
    Google,
    Deepl,
    Gemini,
    OpenAi,
    OpenRouter,
    CustomOpenAi,
    Ollama,
    LibreTranslate,
}

impl SltProvider {
    pub const ALL: [Self; 8] = [
        Self::Google,
        Self::Deepl,
        Self::Gemini,
        Self::OpenAi,
        Self::OpenRouter,
        Self::CustomOpenAi,
        Self::Ollama,
        Self::LibreTranslate,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Deepl => "deepl",
            Self::Gemini => "gemini",
            Self::OpenAi => "openai",
            Self::OpenRouter => "openrouter",
            Self::CustomOpenAi => "custom_openai",
            Self::Ollama => "ollama",
            Self::LibreTranslate => "libretranslate",
        }
    }

    pub fn label(self, ru: bool) -> &'static str {
        match self {
            Self::Google => if ru { "Google Translate (бесплатно)" } else { "Google Translate (Free)" },
            Self::Deepl => "DeepL API",
            Self::Gemini => "Google Gemini",
            Self::OpenAi => "OpenAI",
            Self::OpenRouter => "OpenRouter",
            Self::CustomOpenAi => if ru { "Custom OpenAI API" } else { "Custom OpenAI-compatible" },
            Self::Ollama => if ru { "Ollama (локально)" } else { "Ollama (Local)" },
            Self::LibreTranslate => "LibreTranslate",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::Deepl => "DeepL",
            Self::Gemini => "Gemini",
            Self::OpenAi => "OpenAI",
            Self::OpenRouter => "OpenRouter",
            Self::CustomOpenAi => "Custom AI",
            Self::Ollama => "Ollama",
            Self::LibreTranslate => "LibreTranslate",
        }
    }

    pub fn hint(self, ru: bool) -> &'static str {
        match self {
            Self::Google => if ru {
                "Работает сразу без ключа. Хорошо подходит для быстрого перевода."
            } else {
                "Works out of the box without an API key."
            },
            Self::Deepl => if ru {
                "Ключи с окончанием :fx автоматически используют DeepL Free API."
            } else {
                "Keys ending in :fx automatically use the DeepL Free API endpoint."
            },
            Self::Gemini => if ru {
                "AI-перевод с учётом сленга и контекста песен. Нужен ключ Google AI Studio."
            } else {
                "Context-aware AI lyric translation. Requires a Google AI Studio key."
            },
            Self::OpenAi => if ru {
                "Использует OpenAI Chat Completions (по умолчанию gpt-4o-mini)."
            } else {
                "Uses OpenAI Chat Completions (defaults to gpt-4o-mini)."
            },
            Self::OpenRouter => if ru {
                "Доступ к любым LLM через один ключ OpenRouter."
            } else {
                "Access many LLMs through a single OpenRouter API key."
            },
            Self::CustomOpenAi => if ru {
                "Совместимо с DeepSeek, Groq, Together, LM Studio и любым /v1/chat/completions."
            } else {
                "Compatible with DeepSeek, Groq, Together, LM Studio, or any /v1/chat/completions API."
            },
            Self::Ollama => if ru {
                "Локальные модели на твоём ПК без интернета и API-ключа."
            } else {
                "Local models running on your machine with no API key required."
            },
            Self::LibreTranslate => if ru {
                "Свободный серверный переводчик (можно указать свой self-hosted URL)."
            } else {
                "Open-source translator (works with public or self-hosted endpoints)."
            },
        }
    }

    pub fn needs_api_key(self) -> bool {
        matches!(
            self,
            Self::Deepl | Self::Gemini | Self::OpenAi | Self::OpenRouter | Self::CustomOpenAi
        )
    }

    pub fn shows_api_key(self) -> bool {
        self.needs_api_key() || self == Self::LibreTranslate
    }

    pub fn shows_model(self) -> bool {
        matches!(
            self,
            Self::Gemini | Self::OpenAi | Self::OpenRouter | Self::CustomOpenAi | Self::Ollama
        )
    }

    pub fn shows_url(self) -> bool {
        matches!(self, Self::CustomOpenAi | Self::Ollama | Self::LibreTranslate)
    }

    pub fn default_model(self) -> &'static str {
        match self {
            Self::Gemini => "gemini-3.5-flash-lite",
            Self::OpenAi => "gpt-4o-mini",
            Self::OpenRouter => "openrouter/free",
            Self::CustomOpenAi => "deepseek-chat",
            Self::Ollama => "qwen2.5:7b",
            _ => "",
        }
    }

    /// Curated `(model_id, display_label)` options shown in the model dropdown for AI providers.
    pub fn model_presets(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Gemini => &[
                ("gemini-3.5-flash-lite", "Gemini 3.5 Flash Lite (500/day)"),
                ("gemini-3.1-flash-lite", "Gemini 3.1 Flash Lite (500/day)"),
                ("gemini-2.5-flash-lite", "Gemini 2.5 Flash Lite"),
                ("gemini-2.5-flash", "Gemini 2.5 Flash"),
                ("gemini-3-flash", "Gemini 3 Flash"),
                ("gemini-3.6-flash", "Gemini 3.6 Flash"),
                ("gemini-3.8-flash", "Gemini 3.8 Flash"),
                ("gemma-4-31b-it", "Gemma 4 31B (14.4K/day)"),
                ("gemma-4-26b-it", "Gemma 4 26B (14.4K/day)"),
            ],
            Self::OpenAi => &[
                ("gpt-4o-mini", "GPT-4o mini (Recommended)"),
                ("gpt-4.1-mini", "GPT-4.1 mini"),
                ("gpt-4.1-nano", "GPT-4.1 nano (Fastest)"),
                ("gpt-5-mini", "GPT-5 mini"),
                ("gpt-4o", "GPT-4o"),
            ],
            Self::OpenRouter => &[
                ("openrouter/free", "OpenRouter Free (Auto)"),
                ("google/gemini-2.5-flash", "Gemini 2.5 Flash"),
                ("deepseek/deepseek-chat-v3-0324:free", "DeepSeek V3 (Free)"),
                ("meta-llama/llama-3.3-70b-instruct:free", "Llama 3.3 70B (Free)"),
                ("qwen/qwen-2.5-72b-instruct:free", "Qwen 2.5 72B (Free)"),
                ("openai/gpt-4o-mini", "GPT-4o mini"),
                ("anthropic/claude-3.5-haiku", "Claude 3.5 Haiku"),
            ],
            Self::CustomOpenAi => &[
                ("deepseek-chat", "DeepSeek V3 (deepseek-chat)"),
                ("deepseek-reasoner", "DeepSeek R1 (deepseek-reasoner)"),
                ("llama-3.3-70b-versatile", "Groq · Llama 3.3 70B"),
                ("llama-3.1-8b-instant", "Groq · Llama 3.1 8B Instant"),
                ("qwen/qwen3-32b", "Groq · Qwen 3 32B"),
                ("grok-3-mini", "xAI · Grok 3 Mini"),
            ],
            Self::Ollama => &[
                ("qwen2.5:7b", "Qwen 2.5 7B (Recommended)"),
                ("qwen2.5:14b", "Qwen 2.5 14B"),
                ("qwen3:8b", "Qwen 3 8B"),
                ("gemma3:12b", "Gemma 3 12B"),
                ("gemma3:4b", "Gemma 3 4B (Fast)"),
                ("llama3.2:3b", "Llama 3.2 3B"),
                ("mistral:7b", "Mistral 7B"),
            ],
            _ => &[],
        }
    }

    pub fn default_url(self) -> &'static str {
        match self {
            Self::CustomOpenAi => "https://api.deepseek.com/v1/chat/completions",
            Self::Ollama => "http://127.0.0.1:11434",
            Self::LibreTranslate => "https://libretranslate.com/translate",
            _ => "",
        }
    }
}

/// Runtime translation configuration passed into background SLT tasks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SltConfig {
    pub provider: SltProvider,
    pub api_key: String,
    pub model: String,
    pub endpoint: String,
}

impl SltConfig {
    pub fn effective_model(&self) -> String {
        let m = self.model.trim();
        if m.is_empty() {
            self.provider.default_model().to_owned()
        } else {
            m.to_owned()
        }
    }

    pub fn effective_url(&self) -> String {
        let u = self.endpoint.trim();
        if u.is_empty() {
            self.provider.default_url().to_owned()
        } else {
            u.to_owned()
        }
    }

    /// Stable, filesystem-safe signature differentiating caches across providers/models.
    pub fn cache_tag(&self) -> String {
        if self.provider == SltProvider::Google {
            return "google".to_owned();
        }
        let mut h = DefaultHasher::new();
        self.provider.id().hash(&mut h);
        self.effective_model().hash(&mut h);
        if self.provider.shows_url() {
            self.effective_url().hash(&mut h);
        }
        format!("{}_{:08x}", self.provider.id(), (h.finish() & 0xffff_ffff) as u32)
    }
}

/// Supported target languages for SLT online translation.
pub const SLT_TARGETS: &[(&str, &str, &str)] = &[
    ("", "Auto (UI language)", "Авто (язык интерфейса)"),
    ("ru", "Russian", "Русский"),
    ("en", "English", "English"),
    ("uk", "Ukrainian", "Українська"),
    ("ja", "Japanese", "日本語"),
    ("ko", "Korean", "한국어"),
    ("zh-CN", "Chinese (Simplified)", "Китайский (简体)"),
    ("de", "German", "Deutsch"),
    ("es", "Spanish", "Español"),
    ("fr", "French", "Français"),
    ("it", "Italian", "Italiano"),
    ("pt", "Portuguese", "Português"),
    ("pl", "Polish", "Polski"),
    ("tr", "Turkish", "Türkçe"),
];

pub fn resolve_target_lang(pref: &str, ui_russian: bool) -> &'static str {
    match pref {
        "ru" => "ru",
        "en" => "en",
        "uk" => "uk",
        "ja" => "ja",
        "ko" => "ko",
        "zh-CN" | "zh" => "zh-CN",
        "de" => "de",
        "es" => "es",
        "fr" => "fr",
        "it" => "it",
        "pt" => "pt",
        "pl" => "pl",
        "tr" => "tr",
        _ => {
            if ui_russian {
                "ru"
            } else {
                "en"
            }
        }
    }
}

fn target_lang_english_name(code: &str) -> &'static str {
    match code {
        "ru" => "Russian",
        "en" => "English",
        "uk" => "Ukrainian",
        "ja" => "Japanese",
        "ko" => "Korean",
        "zh-CN" | "zh" => "Simplified Chinese",
        "de" => "German",
        "es" => "Spanish",
        "fr" => "French",
        "it" => "Italian",
        "pt" => "Portuguese",
        "pl" => "Polish",
        "tr" => "Turkish",
        _ => "Russian",
    }
}

fn deepl_target_code(code: &str) -> &'static str {
    match code {
        "ru" => "RU",
        "en" => "EN-US",
        "uk" => "UK",
        "ja" => "JA",
        "ko" => "KO",
        "zh-CN" | "zh" => "ZH-HANS",
        "de" => "DE",
        "es" => "ES",
        "fr" => "FR",
        "it" => "IT",
        "pt" => "PT-BR",
        "pl" => "PL",
        "tr" => "TR",
        _ => "RU",
    }
}

fn libre_target_code(code: &str) -> &'static str {
    match code {
        "zh-CN" => "zh",
        other => {
            for &(c, _, _) in SLT_TARGETS {
                if c == other {
                    return c;
                }
            }
            "ru"
        }
    }
}

/// Validates and extracts a safe cache key from a Spotify track URI or local track URI.
fn safe_cache_key(uri: &str) -> String {
    if let Some(id) = uri.strip_prefix("spotify:track:") {
        if id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return id.to_owned();
        }
    }
    let mut h = DefaultHasher::new();
    uri.hash(&mut h);
    format!("u_{:016x}", h.finish())
}

pub fn slt_cache_dir() -> PathBuf {
    user_data::data_dir().join("slt-cache")
}

fn cache_path(uri: &str, target_lang: &str, provider_tag: &str) -> PathBuf {
    let safe_lang: String = target_lang
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(8)
        .collect();
    let safe_tag: String = provider_tag
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(28)
        .collect();
    slt_cache_dir().join(format!("{}_{}_{}.json", safe_cache_key(uri), safe_lang, safe_tag))
}

/// Returns `(cached_track_count, total_bytes)` for the SLT disk cache.
pub fn slt_cache_stats() -> (usize, u64) {
    let mut count = 0usize;
    let mut bytes = 0u64;
    if let Ok(entries) = fs::read_dir(slt_cache_dir()) {
        for entry in entries.flatten() {
            if entry.path().extension().is_some_and(|e| e == "json") {
                count += 1;
                bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    (count, bytes)
}

/// Removes all cached SLT translation files from disk and returns how many were deleted.
pub fn clear_slt_cache() -> usize {
    let mut removed = 0usize;
    if let Ok(entries) = fs::read_dir(slt_cache_dir()) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().is_some_and(|e| e == "json") && fs::remove_file(p).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

#[derive(Serialize, Deserialize)]
struct CachedTranslation {
    lines: Vec<Option<String>>,
}

pub fn load_cached(
    uri: &str,
    target_lang: &str,
    provider_tag: &str,
    expected_len: usize,
) -> Option<Vec<Option<String>>> {
    let path = cache_path(uri, target_lang, provider_tag);
    let bytes = fs::read(&path).ok()?;
    let cached: CachedTranslation = serde_json::from_slice(&bytes).ok()?;
    if cached.lines.len() != expected_len {
        return None;
    }
    // Never serve a poisoned all-empty cache file; clean it up so the track translates properly.
    if cached.lines.iter().all(Option::is_none) {
        let _ = fs::remove_file(&path);
        return None;
    }
    Some(cached.lines)
}

fn save_cached(uri: &str, target_lang: &str, provider_tag: &str, lines: &[Option<String>]) {
    if lines.iter().all(Option::is_none) {
        return;
    }
    let path = cache_path(uri, target_lang, provider_tag);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(bytes) = serde_json::to_vec(&CachedTranslation {
        lines: lines.to_vec(),
    }) {
        let _ = fs::write(path, bytes);
    }
}

fn is_skippable_line(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return true;
    }
    !trimmed.chars().any(|c| c.is_alphanumeric())
}

/// Returns true if the whole song is already predominantly Cyrillic when translating into Russian/Ukrainian.
fn predominantly_cyrillic(lines: &[String]) -> bool {
    let mut letters = 0usize;
    let mut cyrillic = 0usize;
    for l in lines {
        for c in l.chars() {
            if c.is_alphabetic() {
                letters += 1;
                if ('\u{0400}'..='\u{04FF}').contains(&c) {
                    cyrillic += 1;
                }
            }
        }
    }
    letters > 12 && (cyrillic * 100 / letters) >= 75
}

fn parse_gtx_response(val: &serde_json::Value) -> Option<String> {
    let segments = val.get(0)?.as_array()?;
    let mut out = String::new();
    for seg in segments {
        if let Some(piece) = seg.get(0).and_then(serde_json::Value::as_str) {
            out.push_str(piece);
        }
    }
    Some(out)
}

/// Parses numbered/bracketed lines robustly even when translators convert `[0]` into
/// CJK fullwidth `【0】`, `［0］`, `(0)`, `0.`, or `0:`.
fn parse_indexed_lines(full: &str, count: usize) -> Vec<Option<String>> {
    let mut mapped: Vec<Option<String>> = vec![None; count];
    let mut matched = 0usize;
    for raw_line in full.lines() {
        let trimmed = raw_line
            .trim()
            .trim_start_matches('\u{feff}')
            .trim_start_matches('\u{200b}');
        if trimmed.is_empty() {
            continue;
        }
        // Extract optional leading bracket/paren (`[`, `【`, `［`, `(`) then digits then closing delim.
        let mut chars = trimmed.chars().peekable();
        let open = chars.peek().copied();
        let had_open = matches!(open, Some('[' | '【' | '［' | '(' | '（'));
        if had_open {
            chars.next();
        }
        while matches!(chars.peek(), Some(c) if c.is_whitespace()) {
            chars.next();
        }
        let mut digits = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() {
                digits.push(c);
                chars.next();
            } else {
                break;
            }
        }
        if !digits.is_empty() {
            while matches!(chars.peek(), Some(c) if c.is_whitespace()) {
                chars.next();
            }
            let close = chars.peek().copied();
            let valid_close = if had_open {
                matches!(close, Some(']' | '】' | '］' | ')' | '）'))
            } else {
                matches!(close, Some('.' | ':' | ')' | '）' | ']' | '-' | '—'))
            };
            if valid_close {
                chars.next();
                if let Ok(local_idx) = digits.parse::<usize>() {
                    if local_idx < count {
                        let body: String = chars.collect();
                        let cleaned = body.trim().to_owned();
                        if !cleaned.is_empty() {
                            mapped[local_idx] = Some(cleaned);
                            matched += 1;
                            continue;
                        }
                    }
                }
            }
        }
    }
    if matched < (count + 1) / 2 {
        let non_empty: Vec<&str> = full
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if non_empty.len() == count {
            for (i, text) in non_empty.into_iter().enumerate() {
                mapped[i] = Some(text.to_owned());
            }
        }
    }
    mapped
}

/// Parses an LLM translation response: accepts a JSON array `["..."]`, an object
/// `{"translations": ["..."]}`, markdown-fenced JSON, or numbered lines.
fn parse_llm_response(raw: &str, count: usize) -> Vec<Option<String>> {
    let trimmed = raw.trim();
    let stripped = if let Some(rest) = trimmed.strip_prefix("```") {
        let body = rest
            .split_once('\n')
            .map(|(_, b)| b)
            .unwrap_or(rest);
        body.rsplit_once("```").map(|(b, _)| b).unwrap_or(body).trim()
    } else {
        trimmed
    };

    // Try direct JSON parse, or locate the first `[` / `{` inside prose.
    let candidate = if stripped.starts_with('[') || stripped.starts_with('{') {
        stripped
    } else if let Some(idx) = stripped.find('{').or_else(|| stripped.find('[')) {
        &stripped[idx..]
    } else {
        stripped
    };

    if let Ok(val) = serde_json::from_str::<serde_json::Value>(candidate) {
        let arr = val
            .as_array()
            .or_else(|| val.get("translations").and_then(|v| v.as_array()))
            .or_else(|| val.get("lines").and_then(|v| v.as_array()));
        if let Some(items) = arr {
            let mut out = vec![None; count];
            for (i, item) in items.iter().take(count).enumerate() {
                if let Some(s) = item.as_str() {
                    let s = s.trim();
                    if !s.is_empty() {
                        out[i] = Some(s.to_owned());
                    }
                }
            }
            if out.iter().any(Option::is_some) {
                return out;
            }
        }
    }

    parse_indexed_lines(stripped, count)
}

fn finalize_chunk(items: &[(usize, &str)], mut mapped: Vec<Option<String>>) -> Vec<(usize, String)> {
    let mut out = Vec::with_capacity(items.len());
    for (local_idx, (orig_idx, orig_text)) in items.iter().enumerate() {
        if let Some(tr_text) = mapped.get_mut(local_idx).and_then(Option::take) {
            let cleaned = tr_text.trim().to_owned();
            if !cleaned.is_empty() && !cleaned.eq_ignore_ascii_case(orig_text.trim()) {
                out.push((*orig_idx, cleaned));
            }
        }
    }
    out
}

/// Google Translate via POST form body (avoids HTTP 414 URI Too Long on Japanese/CJK UTF-8 text!).
async fn translate_google_chunk(
    http: &reqwest::Client,
    target_lang: &str,
    items: &[(usize, &str)],
) -> Result<Vec<(usize, String)>, String> {
    if items.is_empty() {
        return Ok(Vec::new());
    }
    // Use newline-only payload first (cleanest for CJK because Google preserves `\n` 1-to-1).
    let plain_payload: String = items
        .iter()
        .map(|(_, text)| text.replace('\n', " "))
        .collect::<Vec<_>>()
        .join("\n");

    let resp = http
        .post("https://translate.googleapis.com/translate_a/single")
        .query(&[
            ("client", "gtx"),
            ("sl", "auto"),
            ("tl", target_lang),
            ("dt", "t"),
        ])
        .form(&[("q", plain_payload.as_str())])
        .send()
        .await
        .map_err(|e| format!("Google Translate network error: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Google Translate HTTP {}", resp.status().as_u16()));
    }
    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Google Translate parse error: {e}"))?;
    let full = parse_gtx_response(&json).ok_or_else(|| "Google Translate empty response".to_owned())?;

    let split_lines: Vec<&str> = full.lines().map(str::trim).collect();
    if split_lines.len() == items.len() {
        let mapped: Vec<Option<String>> = split_lines
            .into_iter()
            .map(|s| (!s.is_empty()).then(|| s.to_owned()))
            .collect();
        return Ok(finalize_chunk(items, mapped));
    }

    // Fallback: numbered markers with CJK-safe bracket parser.
    let numbered: String = items
        .iter()
        .enumerate()
        .map(|(i, (_, text))| format!("[{i}] {}", text.replace('\n', " ")))
        .collect::<Vec<_>>()
        .join("\n");
    let resp2 = http
        .post("https://translate.googleapis.com/translate_a/single")
        .query(&[
            ("client", "gtx"),
            ("sl", "auto"),
            ("tl", target_lang),
            ("dt", "t"),
        ])
        .form(&[("q", numbered.as_str())])
        .send()
        .await
        .map_err(|e| format!("Google Translate network error: {e}"))?;
    if !resp2.status().is_success() {
        return Err(format!("Google Translate HTTP {}", resp2.status().as_u16()));
    }
    let json2: serde_json::Value = resp2
        .json()
        .await
        .map_err(|e| format!("Google Translate parse error: {e}"))?;
    let full2 = parse_gtx_response(&json2).ok_or_else(|| "Google Translate empty response".to_owned())?;
    let mapped = parse_indexed_lines(&full2, items.len());
    Ok(finalize_chunk(items, mapped))
}

async fn translate_deepl_chunk(
    http: &reqwest::Client,
    cfg: &SltConfig,
    target_lang: &str,
    items: &[(usize, &str)],
) -> Result<Vec<(usize, String)>, String> {
    let key = cfg.api_key.trim();
    if key.is_empty() {
        return Err("DeepL API key is missing".into());
    }
    let url = if key.ends_with(":fx") {
        "https://api-free.deepl.com/v2/translate"
    } else {
        "https://api.deepl.com/v2/translate"
    };
    let texts: Vec<String> = items.iter().map(|(_, t)| t.replace('\n', " ")).collect();
    let body = serde_json::json!({
        "text": texts,
        "target_lang": deepl_target_code(target_lang),
    });
    let resp = http
        .post(url)
        .header("Authorization", format!("DeepL-Auth-Key {key}"))
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("DeepL network error: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        let msg = resp.text().await.unwrap_or_default();
        return Err(format!("DeepL HTTP {}: {}", status.as_u16(), msg.chars().take(120).collect::<String>()));
    }
    let val: serde_json::Value = resp.json().await.map_err(|e| format!("DeepL JSON error: {e}"))?;
    let mut mapped = vec![None; items.len()];
    if let Some(arr) = val.get("translations").and_then(|v| v.as_array()) {
        for (i, item) in arr.iter().take(items.len()).enumerate() {
            if let Some(t) = item.get("text").and_then(|v| v.as_str()) {
                mapped[i] = Some(t.trim().to_owned());
            }
        }
    }
    Ok(finalize_chunk(items, mapped))
}

fn build_llm_prompt(target_lang: &str, items: &[(usize, &str)]) -> (String, String) {
    let lang_name = target_lang_english_name(target_lang);
    let system = format!(
        "You are an expert song-lyrics translator. Translate every line naturally and idiomatically into {lang_name}, preserving tone, slang, and poetic meaning. Return ONLY a JSON object with a single key \"translations\" containing an array of strings with the EXACT same length and order as the input array. Do not add explanations."
    );
    let input: Vec<&str> = items.iter().map(|(_, t)| *t).collect();
    let user = serde_json::to_string(&input).unwrap_or_default();
    (system, user)
}

async fn translate_gemini_chunk(
    http: &reqwest::Client,
    cfg: &SltConfig,
    target_lang: &str,
    items: &[(usize, &str)],
) -> Result<Vec<(usize, String)>, String> {
    let key = cfg.api_key.trim();
    if key.is_empty() {
        return Err("Gemini API key is missing".into());
    }
    let model = cfg.effective_model();
    let (system, user) = build_llm_prompt(target_lang, items);
    let is_gemma = model.to_ascii_lowercase().starts_with("gemma");
    let body = if is_gemma {
        serde_json::json!({
            "contents": [{ "role": "user", "parts": [{ "text": format!("{system}\n\nInput JSON array:\n{user}") }] }],
            "generationConfig": { "temperature": 0.2 }
        })
    } else {
        serde_json::json!({
            "systemInstruction": { "parts": [{ "text": system }] },
            "contents": [{ "role": "user", "parts": [{ "text": user }] }],
            "generationConfig": {
                "temperature": 0.2,
                "responseMimeType": "application/json"
            }
        })
    };
    let send_req = |model_name: &str| {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model_name}:generateContent"
        );
        http.post(url).query(&[("key", key)]).json(&body).send()
    };
    let mut resp = send_req(&model)
        .await
        .map_err(|e| format!("Gemini network error: {e}"))?;
    // Some newer Google AI Studio models are exposed under a `-preview` suffix.
    if resp.status().as_u16() == 404 && !model.ends_with("-preview") {
        let preview = format!("{model}-preview");
        if let Ok(r2) = send_req(&preview).await {
            if r2.status().is_success() {
                resp = r2;
            }
        }
    }
    let status = resp.status();
    if !status.is_success() {
        let msg = resp.text().await.unwrap_or_default();
        return Err(format!("Gemini HTTP {}: {}", status.as_u16(), msg.chars().take(120).collect::<String>()));
    }
    let val: serde_json::Value = resp.json().await.map_err(|e| format!("Gemini JSON error: {e}"))?;
    let text = val
        .pointer("/candidates/0/content/parts/0/text")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Gemini returned no text".to_owned())?;
    let mapped = parse_llm_response(text, items.len());
    Ok(finalize_chunk(items, mapped))
}

async fn translate_openai_compat_chunk(
    http: &reqwest::Client,
    cfg: &SltConfig,
    url: &str,
    target_lang: &str,
    items: &[(usize, &str)],
    openrouter: bool,
) -> Result<Vec<(usize, String)>, String> {
    let key = cfg.api_key.trim();
    if key.is_empty() && cfg.provider != SltProvider::CustomOpenAi {
        return Err(format!("{} API key is missing", cfg.provider.short_name()));
    }
    let model = cfg.effective_model();
    let (system, user) = build_llm_prompt(target_lang, items);
    let body = serde_json::json!({
        "model": model,
        "temperature": 0.2,
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user }
        ]
    });
    let mut req = http.post(url).json(&body);
    if !key.is_empty() {
        req = req.header("Authorization", format!("Bearer {key}"));
    }
    if openrouter {
        req = req
            .header("HTTP-Referer", "https://kurotify.local")
            .header("X-Title", "Kurotify");
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("{} network error: {e}", cfg.provider.short_name()))?;
    let status = resp.status();
    if !status.is_success() {
        let msg = resp.text().await.unwrap_or_default();
        return Err(format!(
            "{} HTTP {}: {}",
            cfg.provider.short_name(),
            status.as_u16(),
            msg.chars().take(120).collect::<String>()
        ));
    }
    let val: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("{} JSON error: {e}", cfg.provider.short_name()))?;
    let text = val
        .pointer("/choices/0/message/content")
        .and_then(|v| v.as_str())
        .ok_or_else(|| format!("{} returned no content", cfg.provider.short_name()))?;
    let mapped = parse_llm_response(text, items.len());
    Ok(finalize_chunk(items, mapped))
}

async fn translate_ollama_chunk(
    http: &reqwest::Client,
    cfg: &SltConfig,
    target_lang: &str,
    items: &[(usize, &str)],
) -> Result<Vec<(usize, String)>, String> {
    let base = cfg.effective_url();
    let url = format!("{}/api/chat", base.trim_end_matches('/'));
    let model = cfg.effective_model();
    let (system, user) = build_llm_prompt(target_lang, items);
    let body = serde_json::json!({
        "model": model,
        "stream": false,
        "format": "json",
        "messages": [
            { "role": "system", "content": system },
            { "role": "user", "content": user }
        ]
    });
    let resp = http
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("Ollama connection error ({url}): {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        let msg = resp.text().await.unwrap_or_default();
        return Err(format!("Ollama HTTP {}: {}", status.as_u16(), msg.chars().take(120).collect::<String>()));
    }
    let val: serde_json::Value = resp.json().await.map_err(|e| format!("Ollama JSON error: {e}"))?;
    let text = val
        .pointer("/message/content")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Ollama returned no content".to_owned())?;
    let mapped = parse_llm_response(text, items.len());
    Ok(finalize_chunk(items, mapped))
}

async fn translate_libre_chunk(
    http: &reqwest::Client,
    cfg: &SltConfig,
    target_lang: &str,
    items: &[(usize, &str)],
) -> Result<Vec<(usize, String)>, String> {
    let url = cfg.effective_url();
    let texts: Vec<String> = items.iter().map(|(_, t)| t.replace('\n', " ")).collect();
    let mut body = serde_json::json!({
        "q": texts,
        "source": "auto",
        "target": libre_target_code(target_lang),
        "format": "text"
    });
    if !cfg.api_key.trim().is_empty() {
        body["api_key"] = serde_json::Value::String(cfg.api_key.trim().to_owned());
    }
    let resp = http
        .post(&url)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("LibreTranslate error: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        let msg = resp.text().await.unwrap_or_default();
        return Err(format!("LibreTranslate HTTP {}: {}", status.as_u16(), msg.chars().take(120).collect::<String>()));
    }
    let val: serde_json::Value = resp.json().await.map_err(|e| format!("LibreTranslate JSON error: {e}"))?;
    let mut mapped = vec![None; items.len()];
    if let Some(arr) = val.get("translatedText").and_then(|v| v.as_array()) {
        for (i, item) in arr.iter().take(items.len()).enumerate() {
            if let Some(t) = item.as_str() {
                mapped[i] = Some(t.trim().to_owned());
            }
        }
    } else if let Some(single) = val.get("translatedText").and_then(|v| v.as_str()) {
        mapped = parse_indexed_lines(single, items.len());
    }
    Ok(finalize_chunk(items, mapped))
}

async fn translate_chunk(
    http: &reqwest::Client,
    cfg: &SltConfig,
    target_lang: &str,
    items: &[(usize, &str)],
) -> Result<Vec<(usize, String)>, String> {
    match cfg.provider {
        SltProvider::Google => translate_google_chunk(http, target_lang, items).await,
        SltProvider::Deepl => translate_deepl_chunk(http, cfg, target_lang, items).await,
        SltProvider::Gemini => translate_gemini_chunk(http, cfg, target_lang, items).await,
        SltProvider::OpenAi => {
            translate_openai_compat_chunk(
                http,
                cfg,
                "https://api.openai.com/v1/chat/completions",
                target_lang,
                items,
                false,
            )
            .await
        }
        SltProvider::OpenRouter => {
            translate_openai_compat_chunk(
                http,
                cfg,
                "https://openrouter.ai/api/v1/chat/completions",
                target_lang,
                items,
                true,
            )
            .await
        }
        SltProvider::CustomOpenAi => {
            let url = cfg.effective_url();
            translate_openai_compat_chunk(http, cfg, &url, target_lang, items, false).await
        }
        SltProvider::Ollama => translate_ollama_chunk(http, cfg, target_lang, items).await,
        SltProvider::LibreTranslate => translate_libre_chunk(http, cfg, target_lang, items).await,
    }
}

/// Translates all lyric lines for a track into `target_lang` using the configured SLT provider,
/// consulting the local disk cache first.
pub async fn translate_track_lyrics(
    uri: &str,
    target_lang: &str,
    cfg: &SltConfig,
    lines: &[String],
    skip_native: bool,
) -> Result<Vec<Option<String>>, String> {
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    let tag = cfg.cache_tag();
    if let Some(cached) = load_cached(uri, target_lang, &tag, lines.len()) {
        return Ok(cached);
    }
    if skip_native && matches!(target_lang, "ru" | "uk") && predominantly_cyrillic(lines) {
        return Ok(vec![None; lines.len()]);
    }

    let timeout_secs = match cfg.provider {
        SltProvider::Ollama => 45,
        SltProvider::Gemini | SltProvider::OpenAi | SltProvider::OpenRouter | SltProvider::CustomOpenAi => 30,
        _ => 15,
    };
    let http = kurotify_core::proxy::client_builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent("Kurotify/0.3")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    // LLM providers handle larger lyric context cleanly (better poetic coherence);
    // Google/Libre work best in compact char-counted batches so lines stay aligned.
    let (max_batch_lines, max_batch_chars) = match cfg.provider {
        SltProvider::Gemini | SltProvider::OpenAi | SltProvider::OpenRouter | SltProvider::CustomOpenAi => (36usize, 2400usize),
        SltProvider::Ollama => (20, 1200),
        SltProvider::Deepl => (32, 2000),
        SltProvider::Google | SltProvider::LibreTranslate => (16, 650),
    };

    let mut result: Vec<Option<String>> = vec![None; lines.len()];
    let mut batch: Vec<(usize, &str)> = Vec::new();
    let mut batch_chars = 0usize;
    let mut any_translated = false;
    let mut last_err: Option<String> = None;

    for (idx, line) in lines.iter().enumerate() {
        if is_skippable_line(line) {
            continue;
        }
        let add_chars = line.chars().count() + 4;
        if !batch.is_empty() && (batch_chars + add_chars > max_batch_chars || batch.len() >= max_batch_lines) {
            match translate_chunk(&http, cfg, target_lang, &batch).await {
                Ok(done) => {
                    for (i, t) in done {
                        result[i] = Some(t);
                        any_translated = true;
                    }
                }
                Err(err) => {
                    last_err = Some(err);
                    if !any_translated {
                        // Fail fast on auth/endpoint errors instead of repeating failed chunks.
                        break;
                    }
                }
            }
            batch.clear();
            batch_chars = 0;
        }
        batch.push((idx, line.as_str()));
        batch_chars += add_chars;
    }
    if !batch.is_empty() && (any_translated || last_err.is_none()) {
        match translate_chunk(&http, cfg, target_lang, &batch).await {
            Ok(done) => {
                for (i, t) in done {
                    result[i] = Some(t);
                    any_translated = true;
                }
            }
            Err(err) => last_err = Some(err),
        }
    }

    if any_translated {
        save_cached(uri, target_lang, &tag, &result);
        Ok(result)
    } else if let Some(err) = last_err {
        Err(err)
    } else {
        Ok(result)
    }
}

const MONTHS_RU: [&str; 12] = [
    "янв.", "февр.", "мар.", "апр.", "мая", "июн.", "июл.", "авг.", "сент.", "окт.", "нояб.", "дек.",
];
const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Formats an album ISO release date (`2025-10-17T00:00:00Z`) in Spotify's clean style
/// (`17 окт. 2025 г.` in Russian, `Oct 17, 2025` in English).
pub fn format_release_date(iso: &str, precision: Option<&str>, russian: bool) -> Option<String> {
    let day = iso.split('T').next().unwrap_or(iso).trim();
    if day.len() < 4 || !day[..4].bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if matches!(precision, Some("YEAR")) || day.len() < 7 {
        return Some(day[..4].to_owned());
    }
    let parts: Vec<&str> = day.split('-').collect();
    if parts.len() >= 3 && !matches!(precision, Some("MONTH")) {
        let y = parts[0];
        let m: usize = parts[1].parse().ok()?;
        let d: usize = parts[2].parse().ok()?;
        if y.len() == 4 && (1..=12).contains(&m) && (1..=31).contains(&d) {
            return Some(if russian {
                format!("{d} {} {y} г.", MONTHS_RU[m - 1])
            } else {
                format!("{} {d}, {y}", MONTHS_EN[m - 1])
            });
        }
    }
    if parts.len() >= 2 {
        let y = parts[0];
        let m: usize = parts[1].parse().ok()?;
        if y.len() == 4 && (1..=12).contains(&m) {
            return Some(if russian {
                format!("{} {y} г.", MONTHS_RU[m - 1])
            } else {
                format!("{} {y}", MONTHS_EN[m - 1])
            });
        }
    }
    Some(day[..4].to_owned())
}

/// Path for Syncify settings export/import JSON inside Kurotify's data directory.
pub fn backup_file_path() -> PathBuf {
    user_data::data_dir().join("kurotify-backup.json")
}

/// Human-readable status of the Syncify snapshot on disk.
pub fn backup_status(russian: bool) -> String {
    let path = backup_file_path();
    match fs::metadata(&path) {
        Ok(meta) if meta.is_file() => {
            let kb = (meta.len() + 1023) / 1024;
            if russian {
                format!("Снимок готов · kurotify-backup.json ({kb} КБ)")
            } else {
                format!("Everything is backed up · kurotify-backup.json ({kb} KB)")
            }
        }
        _ => {
            if russian {
                "Снимок ещё не создан".into()
            } else {
                "No snapshot created yet".into()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gtx_segments() {
        let sample = serde_json::json!([
            [
                ["[0] Привет мир\n", "[0] Hello world\n", null, null, 1],
                ["[1] Ночь\n", "[1] Night", null, null, 1]
            ],
            null,
            "en"
        ]);
        assert_eq!(
            parse_gtx_response(&sample).as_deref(),
            Some("[0] Привет мир\n[1] Ночь\n")
        );
    }

    #[test]
    fn parses_cjk_fullwidth_and_ascii_indexed_lines() {
        let raw = "【0】Что такое любовь?\n［1］Поцелуй от партнёра — нет-нет!\n(2) Третья строка";
        let out = parse_indexed_lines(raw, 3);
        assert_eq!(
            out,
            vec![
                Some("Что такое любовь?".into()),
                Some("Поцелуй от партнёра — нет-нет!".into()),
                Some("Третья строка".into()),
            ]
        );
    }

    #[test]
    fn parses_llm_json_and_fenced_responses() {
        let fenced = "```json\n{\"translations\": [\"Строка один\", \"Строка два\"]}\n```";
        assert_eq!(
            parse_llm_response(fenced, 2),
            vec![Some("Строка один".into()), Some("Строка два".into())]
        );
        let arr = "[\"One\", \"Two\"]";
        assert_eq!(
            parse_llm_response(arr, 2),
            vec![Some("One".into()), Some("Two".into())]
        );
    }

    #[test]
    fn formats_iso_release_dates_like_spotify() {
        assert_eq!(
            format_release_date("2025-10-17T00:00:00Z", Some("DAY"), true).as_deref(),
            Some("17 окт. 2025 г.")
        );
        assert_eq!(
            format_release_date("2025-10-17T00:00:00Z", Some("DAY"), false).as_deref(),
            Some("Oct 17, 2025")
        );
        assert_eq!(
            format_release_date("2019-01-01T00:00:00Z", Some("YEAR"), true).as_deref(),
            Some("2019")
        );
    }

    #[test]
    fn detects_predominantly_cyrillic_lyrics() {
        let ru = vec!["Привет, как твои дела сегодня".into(), "Мы идём вперёд".into()];
        let en = vec!["Hello, how are you doing today".into(), "Moving forward".into()];
        assert!(predominantly_cyrillic(&ru));
        assert!(!predominantly_cyrillic(&en));
    }
}
