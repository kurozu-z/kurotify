//! Local companion files for the native Kurotify lyrics view. No requests and no audio.
use super::{lyrics, Arc, Page};
use std::{cell::RefCell, collections::BTreeMap, fs, io::Read, path::Path, rc::Rc};

#[derive(Default)]
pub(super) struct Book {
    pub(super) page: Option<Arc<Page>>,
    translations: BTreeMap<u64, String>,
    readings: BTreeMap<u64, String>,
}

impl Book {
    pub(super) fn translation(&self, at: u64) -> Option<&str> {
        self.translations.get(&at).map(String::as_str)
    }
    pub(super) fn reading(&self, at: u64) -> Option<&str> {
        self.readings.get(&at).map(String::as_str)
    }
}

fn track_id(uri: &str) -> Option<&str> {
    uri.strip_prefix("spotify:track:").filter(|s| s.len() == 22 && s.bytes().all(|b| b.is_ascii_alphanumeric()))
}

fn local_file(path: &Path) -> Option<lyrics::Lyrics> {
    let meta = fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 131_072 { return None; }
    let mut bytes = Vec::new();
    fs::File::open(path).ok()?.take(131_073).read_to_end(&mut bytes).ok()?;
    if bytes.len() > 131_072 { return None; }
    let l = lyrics::parse_lrc(true, &bytes)?;
    (l.sync_type != "UNSYNCED").then_some(l)
}

fn side(lines: Option<lyrics::Lyrics>) -> BTreeMap<u64, String> {
    lines.into_iter().flat_map(|l| l.lines).filter(|l| !l.words.trim().is_empty())
        .map(|l| (l.start_ms, l.words)).collect()
}

fn load_at(root: &Path, id: &str) -> Option<Book> {
    // The caller only supplies a validated Spotify ID; no URI is ever treated as a path.
    if !fs::symlink_metadata(root).ok()?.is_dir() { return None; }
    let dir = root.join(id);
    if !fs::symlink_metadata(&dir).ok()?.is_dir() { return None; }
    let page = local_file(&dir.join("lyrics.lrc")).map(|mut l| {
        l.provider_display_name = Some("Local LRC".into());
        Arc::new(Page::Lyrics(l))
    });
    let translations = side(local_file(&dir.join("translation.lrc")));
    let readings = side(local_file(&dir.join("reading.lrc")));
    (page.is_some() || !translations.is_empty() || !readings.is_empty())
        .then_some(Book { page, translations, readings })
}

thread_local! {
    static LAST: RefCell<Option<(String, Option<Rc<Book>>)>> = const { RefCell::new(None) };
}

/// File reads occur once per new song, not every paint. Change songs to reread edited files.
pub(super) fn book(uri: &str) -> Option<Rc<Book>> {
    let id = track_id(uri)?;
    LAST.with(|cell| {
        let mut last = cell.borrow_mut();
        if let Some((old, book)) = last.as_ref() {
            if old == id { return book.clone(); }
        }
        let current = load_at(&kurotify_core::user_data::data_dir().join("lyrics-local"), id).map(Rc::new);
        *last = Some((id.into(), current.clone()));
        current
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn filesystem_ids_are_not_input_paths() {
        assert_eq!(track_id("spotify:track:aaaaabbbbbcccccdddddee"), Some("aaaaabbbbbcccccdddddee"));
        assert!(track_id("spotify:track:../../../../../../evil").is_none());
        assert!(track_id("spotify:episode:aaaaabbbbbcccccdddddee").is_none());
    }
    #[test] fn sidecars_match_time_not_row_number() {
        let lines = side(lyrics::parse_lrc(true, b"[00:01.50]Test marker A\n[00:03.00]Test marker B"));
        assert_eq!(lines.get(&1500).map(String::as_str), Some("Test marker A"));
        assert!(lines.get(&2000).is_none());
    }
}
