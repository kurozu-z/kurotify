//! Read public song metadata only. Never forward login state or follow media links.
use reqwest::{Client, Url};
use serde_json::Value;
use std::{path::Path, time::Duration};

#[path = "metadata_batch.rs"]
mod batch;
#[allow(unused_imports)]
pub(super) use batch::{batch_file, batch_text, profile_url, public_set_url, profile_snapshot_file, profile_snapshot_text, BatchSource};

// Bound hostile exports by memory, not by a paid-plan allowance.
pub(super) const LIMIT: usize = 50_000;
const MAX: usize = 10 << 20;
#[derive(Clone, Debug, Default)]
pub(super) struct Song {
    pub title: String,
    pub artist: String,
    pub video: Option<String>,
}
impl Song {
    pub fn label(&self) -> String {
        if self.artist.is_empty() {
            self.title.clone()
        } else {
            format!("{} — {}", self.artist, self.title)
        }
    }
    pub(super) fn new(title: &str, artist: &str) -> Self {
        Self {
            title: title.trim().chars().take(250).collect(),
            artist: artist
                .trim()
                .trim_end_matches(" - Topic")
                .chars()
                .take(160)
                .collect(),
            video: None,
        }
    }
    pub(super) fn split(s: &str) -> Self {
        for sep in [" — ", " – ", " - "] {
            if let Some((artist, title)) = s.split_once(sep) {
                return Self::new(title, artist);
            }
        }
        Self::new(s, "")
    }
    fn video(id: &str) -> Option<Self> {
        if id.len() != 11 || !valid_id(id) {
            return None;
        }
        Some(Self {
            title: format!("YouTube · {}", id),
            video: Some(id.into()),
            ..Self::default()
        })
    }
}

#[derive(Default, Debug)]
pub(super) struct List {
    pub name: String,
    pub songs: Vec<Song>,
    pub incomplete: bool,
}
impl List {
    fn push(&mut self, s: Song) {
        if self.songs.len() >= LIMIT || s.title.is_empty() {
            self.incomplete = true;
        } else {
            self.songs.push(s);
        }
    }
    fn finish(mut self) -> Option<Self> {
        if self.songs.is_empty() {
            return None;
        }
        self.name = self.name.trim().chars().take(80).collect();
        Some(self)
    }
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}

fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn cells(line: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut v = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            if quoted && chars.peek() == Some(&'"') {
                v.push(c);
                chars.next();
            } else if quoted || v.is_empty() {
                quoted = !quoted;
            } else {
                v.push(c);
            }
        } else if c == sep && !quoted {
            out.push(std::mem::take(&mut v));
        } else {
            v.push(c);
        }
    }
    out.push(v);
    out
}
fn table(s: &str, plain: bool) -> List {
    let mut list = List::default();
    let mut lines = s
        .trim_start_matches('\u{feff}')
        .split(['\n', '\r'])
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    let Some(first) = lines.next() else {
        return list;
    };
    let sep = if first.contains('\t') {
        '\t'
    } else if first.contains(';') {
        ';'
    } else {
        ','
    };
    let head = cells(first, sep);
    let col = |names: &[&str]| head.iter().position(|x| names.contains(&norm(x).as_str()));
    let title = col(&[
        "name",
        "track",
        "title",
        "song",
        "tracktitle",
        "trackname",
        "songname",
        "название",
        "имя",
        "трек",
        "названиетрека",
    ]);
    let artist = col(&[
        "artist",
        "artistname",
        "artists",
        "artistnames",
        "trackartist",
        "исполнитель",
        "артист",
        "автор",
    ]);
    let video = col(&["videoid", "идентификаторвидео", "idвидео", "кодвидео"]);
    let header = title.is_some() || video.is_some();
    for line in std::iter::once(first).chain(lines).skip(header as usize) {
        if list.songs.len() >= LIMIT {
            list.incomplete = true;
            break;
        }
        if line.len() > 16384 {
            list.incomplete = true;
            continue;
        }
        if !header && plain && !line.contains('\t') {
            list.push(Song::split(line));
            continue;
        }
        let row = cells(line, sep);
        let at = |i: usize| row.get(i).map_or("", |s| s.trim());
        if let Some(i) = title {
            let performer = artist.map_or("", at);
            list.push(if performer.is_empty() {
                Song::split(at(i))
            } else {
                Song::new(at(i), performer)
            });
        } else if let Some(i) = video {
            if let Some(song) = Song::video(at(i)) {
                list.push(song)
            } else {
                list.incomplete = true;
            }
        } else if row.len() > 1 {
            list.push(Song::new(at(1), at(0)));
        } else {
            list.push(Song::split(line));
        }
    }
    list
}

fn file_text(p: &Path) -> Option<String> {
    use std::io::Read;
    let f = std::fs::File::open(p).ok()?;
    if !f.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    f.take(MAX as u64 + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() > MAX {
        return None;
    }
    let data = if bytes.starts_with(&[0xff, 0xfe]) || bytes.starts_with(&[0xfe, 0xff]) {
        let be = bytes[0] == 0xfe;
        let chars: Vec<_> = bytes[2..]
            .chunks_exact(2)
            .map(|c| {
                if be {
                    u16::from_be_bytes([c[0], c[1]])
                } else {
                    u16::from_le_bytes([c[0], c[1]])
                }
            })
            .collect();
        String::from_utf16(&chars).ok()?
    } else {
        String::from_utf8(bytes).ok()?
    };
    if data.contains('\0') {
        return None;
    }
    Some(data)
}

pub(super) fn file(p: &Path) -> Option<List> {
    let data = file_text(p)?;
    let ext = p.extension()?.to_str()?.to_lowercase();
    let mut list = match ext.as_str() {
        "csv" | "tsv" | "txt" => table(&data, ext == "txt"),
        "json" => soundcloud(&serde_json::from_str(&data).ok()?),
        _ => return None,
    };
    if list.name.is_empty() {
        list.name = p.file_stem()?.to_string_lossy().into_owned();
    }
    list.finish()
}

fn string<'a>(v: &'a Value, p: &str) -> &'a str {
    v.pointer(p).and_then(Value::as_str).unwrap_or_default()
}
pub(super) fn soundcloud(v: &Value) -> List {
    let mut out = List::default();
    let tracks = if let Some(items) = v.get("tracks").and_then(Value::as_array) {
        out.name = string(v, "/title").into();
        out.incomplete = v["track_count"]
            .as_u64()
            .is_some_and(|n| n > items.len() as u64);
        items.as_slice()
    } else if let Some(items) = v.as_array() {
        items.as_slice()
    } else {
        std::slice::from_ref(v)
    };
    for t in tracks {
        let t = t.get("track").unwrap_or(t);
        let title = string(t, "/title");
        let artist = string(t, "/publisher_metadata/artist");
        let mut song = Song::split(title);
        if !artist.is_empty() {
            song.artist = artist.chars().take(160).collect();
        } else if song.artist.is_empty() {
            song = Song::new(title, string(t, "/user/username"));
        }
        out.push(song);
    }
    out
}

fn apple(v: &Value) -> List {
    let mut out = List::default();
    let seq = v.get("track").or_else(|| v.get("tracks")).unwrap_or(v);
    let tracks = seq.get("itemListElement").unwrap_or(seq);
    let items = if let Some(a) = tracks.as_array() {
        out.name = string(v, "/name").into();
        out.incomplete = seq["numberOfItems"]
            .as_u64()
            .is_some_and(|n| n > a.len() as u64);
        a.as_slice()
    } else if v["@type"] == "MusicRecording" || v["@type"] == "Song" {
        std::slice::from_ref(v)
    } else {
        return out;
    };
    for item in items {
        let t = item.get("item").unwrap_or(item);
        let artist = [
            string(t, "/byArtist/name"),
            string(t, "/byArtist/0/name"),
            string(t, "/artist/name"),
            string(v, "/byArtist/name"),
        ]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or("");
        out.push(Song::new(string(t, "/name"), artist));
    }
    out
}
fn youtube(v: &Value, out: &mut List) {
    if let Some(lockup) = v.get("lockupViewModel") {
        if lockup["contentType"] == "LOCKUP_CONTENT_TYPE_VIDEO" {
            let meta = &lockup["metadata"]["lockupMetadataViewModel"];
            let title = string(meta, "/title/content");
            let mut song = Song::split(title);
            if song.artist.is_empty() {
                song=Song::new(title,string(meta,"/metadata/contentMetadataViewModel/metadataRows/0/metadataParts/0/text/content"));
            }
            out.push(song);
        }
    } else if let Some(row) = v.get("playlistVideoRenderer") {
        if row["isPlayable"] == false {
            out.incomplete = true;
            return;
        }
        let title = string(row, "/title/runs/0/text");
        let mut song = Song::split(title);
        if song.artist.is_empty() {
            song = Song::new(title, string(row, "/shortBylineText/runs/0/text"));
        }
        out.push(song);
    } else if let Some(items) = v.as_array() {
        for val in items {
            youtube(val, out);
        }
    } else if let Some(obj) = v.as_object() {
        if obj.contains_key("continuationItemRenderer") {
            out.incomplete = true;
        }
        for val in obj.values() {
            youtube(val, out);
        }
    }
}
fn value_after(s: &str, marker: &str) -> Option<Value> {
    serde_json::Deserializer::from_str(s.split_once(marker)?.1.trim_start())
        .into_iter::<Value>()
        .next()?
        .ok()
}
fn parse_html(host: &str, html: &str) -> Option<List> {
    if host == "soundcloud.com" {
        let data = value_after(html, "window.__sc_hydration =")
            .or_else(|| value_after(html, "window.__sc_hydration="))?;
        let row = data
            .as_array()?
            .iter()
            .find(|r| matches!(r["hydratable"].as_str(), Some("playlist" | "sound")))?;
        return soundcloud(&row["data"]).finish();
    }
    if host == "music.apple.com" {
        if let Some(script) = html.split("<script").skip(1).find(|s| {
            s.split_once('>')
                .is_some_and(|(h, _)| h.contains("serialized-server-data"))
        }) {
            if let Some(data) = value_after(script, ">") {
                if let Some(sections) = data
                    .pointer("/data/0/data/sections")
                    .and_then(Value::as_array)
                {
                    let mut out = List {
                        name: string(&data, "/data/0/data/sections/0/items/0/title").to_owned(),
                        ..Default::default()
                    };
                    for section in sections {
                        for item in section["items"].as_array().into_iter().flatten() {
                            if item.get("artistName").is_some() && item.get("duration").is_some() {
                                out.push(Song::new(
                                    string(item, "/title"),
                                    string(item, "/artistName"),
                                ));
                            }
                        }
                    }
                    out.incomplete |= data
                        .pointer("/data/0/data/sections/0/items/0/trackCount")
                        .and_then(Value::as_u64)
                        .is_some_and(|n| n > out.songs.len() as u64);
                    if let Some(list) = out.finish() {
                        return Some(list);
                    }
                }
            }
        }
        for tag in html.split("<script").skip(1) {
            let Some((head, body)) = tag.split_once('>') else {
                continue;
            };
            if !head.contains("application/ld+json") {
                continue;
            }
            let Some(data) = value_after(body, "") else {
                continue;
            };
            if let Some(list) = apple(&data).finish() {
                return Some(list);
            }
            if let Some(a) = data["@graph"].as_array() {
                for v in a {
                    if let Some(list) = apple(v).finish() {
                        return Some(list);
                    }
                }
            }
        }
        return None;
    }
    let data =
        value_after(html, "ytInitialData =").or_else(|| value_after(html, "ytInitialData="))?;
    let mut list = List {
        name: string(&data, "/metadata/playlistMetadataRenderer/title").into(),
        ..Default::default()
    };
    youtube(&data["contents"], &mut list);
    list.finish()
}

pub(super) fn client() -> Option<Client> {
    kurotify_core::proxy::client_builder()
        .user_agent(concat!("Kurotify/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .build()
        .ok()
}
async fn get(client: &Client, url: Url) -> Option<String> {
    let mut r = client.get(url).send().await.ok()?;
    if !r.status().is_success() || r.content_length().is_some_and(|n| n > MAX as u64) {
        return None;
    }
    let mime = r
        .headers()
        .get(reqwest::header::CONTENT_TYPE)?
        .to_str()
        .ok()?;
    if !mime.starts_with("text/html") && !mime.starts_with("application/json") {
        return None;
    }
    let mut data = Vec::new();
    while let Some(chunk) = r.chunk().await.ok()? {
        if data.len() + chunk.len() > MAX {
            return None;
        }
        data.extend_from_slice(&chunk);
    }
    String::from_utf8(data).ok()
}
pub(super) async fn video(client: &Client, id: &str) -> Option<Song> {
    Song::video(id)?;
    let url = Url::parse_with_params(
        "https://www.youtube.com/oembed",
        &[
            ("url", format!("https://www.youtube.com/watch?v={id}")),
            ("format", "json".into()),
        ],
    )
    .ok()?;
    let json: Value = serde_json::from_str(&get(client, url).await?).ok()?;
    let title = json["title"].as_str()?;
    let mut song = Song::split(title);
    if song.artist.is_empty() {
        song = Song::new(title, string(&json, "/author_name"));
    }
    Some(song)
}
enum Source {
    Page(Url),
    Video(String),
}
fn source(input: &str) -> Option<Source> {
    let mut url = Url::parse(input.trim()).ok()?;
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return None;
    }
    let param = |k: &str| {
        url.query_pairs()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.into_owned())
            .filter(|v| valid_id(v))
    };
    match url.host_str()? {
        "music.youtube.com" | "www.youtube.com" | "youtube.com" | "youtu.be" => {
            if url.path() == "/playlist" {
                let id = param("list")?;
                return Some(Source::Page(
                    Url::parse(&format!("https://www.youtube.com/playlist?list={id}")).ok()?,
                ));
            }
            let id = if url.host_str() == Some("youtu.be") {
                url.path().trim_matches('/').into()
            } else {
                param("v")?
            };
            Song::video(&id)?;
            return Some(Source::Video(id));
        }
        "music.apple.com" => {
            if !["/album/", "/song/", "/playlist/"]
                .iter()
                .any(|part| url.path().contains(part))
            {
                return None;
            }
            let id = param("i");
            url.set_query(None);
            if let Some(id) = id {
                url.query_pairs_mut().append_pair("i", &id);
            }
        }
        "soundcloud.com" | "www.soundcloud.com" => {
            if url.path().trim_matches('/').split('/').count() < 2 {
                return None;
            }
            url.set_host(Some("soundcloud.com")).ok()?;
            url.set_query(None);
        }
        _ => return None,
    }
    url.set_fragment(None);
    Some(Source::Page(url))
}
pub(super) async fn link(client: &Client, input: &str) -> Option<List> {
    match source(input)? {
        Source::Video(id) => Some(List {
            songs: vec![video(client, &id).await?],
            ..Default::default()
        }),
        Source::Page(url) => {
            let host = url.host_str()?;
            let html = get(client, url.clone()).await?;
            let mut list = parse_html(host, &html)?;
            if host == "music.apple.com" {
                if let Some((_, id)) = url.query_pairs().find(|(key, _)| key == "i") {
                    // A song link often leads to an entire album. Never import the other songs.
                    let mut selected = None;
                    for script in html
                        .split("<script")
                        .filter(|s| s.contains("application/ld+json"))
                    {
                        if let Some(v) = value_after(script, ">") {
                            let seq = v.get("track").or_else(|| v.get("tracks")).unwrap_or(&v);
                            if let Some(items) =
                                seq.get("itemListElement").unwrap_or(seq).as_array()
                            {
                                selected = items.iter().position(|v| {
                                    let item = v.get("item").unwrap_or(v);
                                    let uri = string(item, "/url");
                                    uri.ends_with(&format!("?i={id}"))
                                        || uri.ends_with(&format!("/{id}"))
                                });
                            }
                        }
                    }
                    if list.songs.len() > 1 {
                        let song = list.songs.get(selected?)?.clone();
                        list.songs = vec![song];
                        list.name.clear();
                    }
                }
            }
            Some(list)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn export_formats() {
        let csv = table(
            "\u{feff}Track Name,Artist Name(s)\r\n\"Day, night\",\"Doe, Joe\"",
            false,
        );
        assert_eq!(csv.songs[0].label(), "Doe, Joe — Day, night");
        assert_eq!(
            table("Имя\tИсполнитель\rПесня\tГруппа", false).songs[0].label(),
            "Группа — Песня"
        );
        assert_eq!(
            table("Video ID,Time Added\nabcdefghijk,2024", false).songs[0]
                .video
                .as_deref(),
            Some("abcdefghijk")
        );
        assert_eq!(table("Test - Title", true).songs[0].title, "Title");
    }
    #[test]
    fn public_metadata() {
        let sc=parse_html("soundcloud.com",r#"window.__sc_hydration = [{"hydratable":"playlist","data":{"title":"List","tracks":[{"title":"A - B"},{"id":2}]}}];"#).unwrap();
        assert!(sc.incomplete);
        assert_eq!(sc.songs[0].label(), "A — B");
        let am=parse_html("music.apple.com",r#"<script type="application/ld+json">{"name":"Album","track":{"itemListElement":[{"item":{"name":"Title","byArtist":{"name":"Artist"}}}]}}</script>"#).unwrap();
        assert_eq!(am.songs[0].label(), "Artist — Title");
        let yt=parse_html("www.youtube.com",r#"var ytInitialData = {"contents":[{"playlistVideoRenderer":{"title":{"runs":[{"text":"Song"}]},"shortBylineText":{"runs":[{"text":"Band - Topic"}]}}}]};"#).unwrap();
        assert_eq!(yt.songs[0].label(), "Band — Song");
    }
    #[test]
    fn allowed_links() {
        assert!(
            matches!(source("https://music.youtube.com/playlist?list=P1&si=abc"),Some(Source::Page(u)) if u.as_str()=="https://www.youtube.com/playlist?list=P1")
        );
        assert!(matches!(
            source("https://music.youtube.com/watch?v=abcdefghijk&list=playlist"),
            Some(Source::Video(_))
        ));
        for url in [
            "https://soundcloud.com.example.org/a/b",
            "http://soundcloud.com/a/b",
            "https://localhost/a",
            "file:///etc/hosts",
            "https://x@music.apple.com/a/album/b",
        ] {
            assert!(source(url).is_none());
        }
    }
}
