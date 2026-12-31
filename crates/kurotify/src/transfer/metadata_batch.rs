//! Offline import manifest reader. HTML is treated as inert text: no JS, frames,
//! linked resources, cookies, media, or network requests are used.
use super::{LIMIT, List, MAX, Song};
use reqwest::Url;
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
type Result<T> = std::result::Result<T, &'static str>;
const BAD: &str = "No importable metadata. Paste public SoundCloud profile, /likes or /sets links, or supply track titles from a saved page/export.";
const TOO_BIG: &str = "Input exceeds the local 10 MiB or 50,000-item safety limit. Split the input; nothing was submitted.";
const BAD_URL: &str = "Unsupported or private link. Use a full public https://soundcloud.com profile, /likes or /sets/playlist URL.";
#[derive(Clone, Debug, Default)]
pub(crate) struct BatchSource {
    pub name: String,
    pub url: Option<String>,
    pub liked: bool,
    pub songs: Vec<Song>,
    pub incomplete: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Profile,
    Sets,
    Set,
    Likes,
    Track,
    Short,
}
fn part(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 256
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
}
fn sc(raw: &str, relative: bool) -> Option<(Page, Url)> {
    let raw = raw.trim();
    if raw.len() > 2048 || raw.bytes().any(|b| b <= 0x20 || b == b'\\') {
        return None;
    }
    let mut u = if relative && raw.starts_with('/') && !raw.starts_with("//") {
        Url::parse("https://soundcloud.com").ok()?.join(raw).ok()?
    } else {
        Url::parse(raw).ok()?
    };
    if u.scheme() == "https"
        && u.host_str() == Some("on.soundcloud.com")
        && u.username().is_empty()
        && u.password().is_none()
        && u.port().is_none()
        && !u.query_pairs().any(|(k, _)| {
            matches!(
                k.to_ascii_lowercase().as_str(),
                "secret_token" | "token" | "oauth_token" | "access_token"
            )
        })
    {
        let slug = u.path().trim_matches('/');
        if !part(slug) || slug.contains('/') || slug.len() > 128 {
            return None;
        }
        let path = format!("/{slug}");
        u.set_path(&path);
        u.set_query(None);
        u.set_fragment(None);
        return Some((Page::Short, u));
    }
    if u.scheme() != "https"
        || !matches!(
            u.host_str()?,
            "soundcloud.com" | "www.soundcloud.com" | "m.soundcloud.com"
        )
        || !u.username().is_empty()
        || u.password().is_some()
        || u.port().is_some()
        || u.query_pairs().any(|(k, _)| {
            matches!(
                k.to_ascii_lowercase().as_str(),
                "secret_token" | "token" | "access_token" | "oauth_token"
            )
        })
    {
        return None;
    }
    let path = u.path().trim_end_matches('/').trim_start_matches('/');
    let parts: Vec<_> = path.split('/').collect();
    if !parts.iter().all(|s| part(s))
        || matches!(
            parts[0],
            "discover"
                | "you"
                | "charts"
                | "search"
                | "pages"
                | "terms-of-use"
                | "settings"
                | "upload"
                | "stream"
                | "feed"
                | "company"
                | "stations"
                | "popular"
                | "mobile"
                | "signin"
                | "signup"
                | "tags"
                | "messages"
                | "people"
                | "jobs"
                | "notifications"
                | "go"
                | "press"
                | "imprint"
                | "legal"
                | "privacy"
        )
    {
        return None;
    }
    let kind = match &parts[..] {
        [_] => Page::Profile,
        [_, "likes"] => Page::Likes,
        [_, "sets"] => Page::Sets,
        [_, "sets", _] => Page::Set,
        [_, p]
            if !matches!(
                *p,
                "tracks"
                    | "popular-tracks"
                    | "albums"
                    | "reposts"
                    | "followers"
                    | "following"
                    | "comments"
                    | "spotlight"
                    | "stations"
            ) =>
        {
            Page::Track
        }
        _ => return None,
    };
    let clean = format!("/{}", parts.join("/"));
    u.set_host(Some("soundcloud.com")).ok()?;
    u.set_path(&clean);
    u.set_query(None);
    u.set_fragment(None);
    Some((kind, u))
}
pub(crate) fn profile_url(s: &str) -> Option<String> {
    let (kind, mut url) = sc(s, false)?;
    if !matches!(kind, Page::Sets | Page::Profile) {
        return None;
    }
    let profile = format!("/{}", url.path_segments()?.next()?);
    url.set_path(&profile);
    Some(url.to_string())
}
pub(crate) fn public_set_url(s: &str) -> Option<String> {
    let (kind, url) = sc(s, false)?;
    (kind == Page::Set).then(|| url.to_string())
}
fn label(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(180)
        .collect()
}
fn source(kind: Page, u: &Url, name: &str) -> BatchSource {
    let fallback = u.path().trim_start_matches('/');
    let name = label(if name.trim().is_empty() {
        fallback
    } else {
        name
    });
    BatchSource {
        name,
        url: Some(u.to_string()),
        liked: kind == Page::Likes,
        ..Default::default()
    }
}
fn local(name: &str, liked: bool) -> BatchSource {
    BatchSource {
        name: label(name),
        liked,
        ..Default::default()
    }
}
fn ready(list: List, fallback: &str, liked: bool) -> Option<BatchSource> {
    (!list.songs.is_empty()).then(|| BatchSource {
        name: if list.name.is_empty() {
            label(fallback)
        } else {
            label(&list.name)
        },
        liked,
        songs: list.songs,
        incomplete: list.incomplete,
        ..Default::default()
    })
}
fn selected_group(
    out: &mut Vec<BatchSource>,
    map: &mut HashMap<String, usize>,
    kind: Page,
    url: &Url,
    name: &str,
) -> Result<usize> {
    if let Some(&i) = map.get(url.as_str()) {
        return Ok(i);
    }
    if out.len() >= LIMIT {
        return Err(TOO_BIG);
    }
    let i = out.len();
    map.insert(url.to_string(), i);
    out.push(source(kind, url, name));
    Ok(i)
}
fn add(out: &mut BatchSource, song: Song, total: &mut usize) -> Result<()> {
    if song.title.is_empty() {
        out.incomplete = true;
        return Ok(());
    }
    if *total >= LIMIT {
        return Err(TOO_BIG);
    }
    out.songs.push(song);
    *total += 1;
    Ok(())
}
fn finish(out: Vec<BatchSource>) -> Result<Vec<BatchSource>> {
    let out: Vec<_> = out
        .into_iter()
        .filter(|s| s.url.is_some() || !s.songs.is_empty())
        .collect();
    if out.is_empty() { Err(BAD) } else { Ok(out) }
}
fn plain(raw: &str, fallback: &str) -> Result<Vec<BatchSource>> {
    let mut groups = Vec::new();
    let mut known = HashMap::new();
    let mut current = None;
    let mut total = 0;
    for raw_line in raw.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if [
            "cookie:",
            "set-cookie:",
            "authorization:",
            "bearer ",
            "access_token=",
            "client_secret=",
            "oauth_token=",
            "javascript:",
            "data:",
            "file:",
        ]
        .iter()
        .any(|p| lower.starts_with(p))
        {
            return Err(
                "Paste only public links or track labels, not browser, credential or executable data.",
            );
        }
        if line.len() > 16384 {
            return Err(TOO_BIG);
        }
        if line.starts_with("https:")
            || line.starts_with("http:")
            || line.contains("://")
            || line.starts_with("//")
            || line.starts_with("soundcloud.com/")
        {
            // A line of pasted links may be separated with spaces, tabs, or commas.
            for part in line
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|p| !p.is_empty())
            {
                let (kind, u) = sc(part, false).ok_or(BAD_URL)?;
                if kind == Page::Track {
                    return Err(
                        "A track URL alone has no title in an offline paste. Use a playlist link or paste artist and title.",
                    );
                }
                current = Some(selected_group(&mut groups, &mut known, kind, &u, "")?);
            }
            continue;
        }
        if let Some(name) = line.strip_prefix("# ") {
            let name = name.trim();
            if name.is_empty() {
                return Err(BAD);
            }
            if groups.len() >= LIMIT {
                return Err(TOO_BIG);
            }
            let likes = matches!(
                name.to_lowercase().as_str(),
                "likes" | "liked songs" | "лайки" | "любимые треки"
            );
            current = Some(groups.len());
            groups.push(local(name, likes));
            continue;
        }
        let idx = *current.get_or_insert_with(|| {
            let idx = groups.len();
            groups.push(local(fallback, false));
            idx
        });
        if groups[idx]
            .url
            .as_deref()
            .and_then(|s| sc(s, false))
            .is_some_and(|(k, _)| matches!(k, Page::Sets | Page::Profile))
        {
            return Err(
                "Paste each playlist link or # playlist name before its tracks; profile tracks are not automatically likes.",
            );
        }
        let song = if let Some((artist, title)) = line.split_once('\t') {
            Song::new(title, artist)
        } else {
            Song::split(line)
        };
        add(&mut groups[idx], song, &mut total)?;
    }
    finish(groups)
}
fn unescape(s: &str) -> String {
    let mut v = String::new();
    let mut tail = s;
    while let Some((pre, rest)) = tail.split_once('&') {
        v.push_str(pre);
        let end = rest.bytes().take(15).position(|b| b == b';');
        let ent = end.map(|i| &rest[..i]).unwrap_or("");
        let ch = match ent {
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "nbsp" => Some(' '),
            _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                u32::from_str_radix(&ent[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
            _ => None,
        };
        if let (Some(ch), Some(end)) = (ch, end) {
            v.push(ch);
            tail = &rest[end + 1..];
        } else {
            v.push('&');
            tail = rest;
        }
    }
    v.push_str(tail);
    v
}
// Minimal, bounded, non-executing tokenizer. Interested only in visible anchor
// labels and canonical metadata. Unknown or malformed markup is never evaluated.
fn tag_end(s: &str) -> Option<usize> {
    let mut quote = 0;
    for (i, b) in s.bytes().enumerate() {
        if quote != 0 {
            if b == quote {
                quote = 0;
            }
        } else if matches!(b, b'\'' | b'"') {
            quote = b;
        } else if b == b'>' {
            return Some(i);
        }
    }
    None
}
fn tag_parts(raw: &str) -> (&str, HashMap<String, String>) {
    let raw = raw.trim();
    let end = raw
        .find(|c: char| c.is_ascii_whitespace() || c == '/')
        .unwrap_or(raw.len());
    let tag = &raw[..end];
    let mut x = &raw[end..];
    let mut attrs = HashMap::new();
    let mut pending_meta_content: Option<&str> = None;
    while !x.is_empty() && attrs.len() < 48 {
        x = x.trim_start();
        if x.is_empty() || x.starts_with('/') {
            break;
        }
        let i = x
            .find(|c: char| c.is_ascii_whitespace() || c == '=' || c == '/')
            .unwrap_or(x.len());
        if i == 0 {
            break;
        }
        let k = x[..i].to_ascii_lowercase();
        let keep = matches!(
            k.as_str(),
            "hidden" | "aria-hidden" | "role" | "style" | "class"
        ) || (tag.eq_ignore_ascii_case("a")
            && matches!(k.as_str(), "href" | "data-artist"))
            || (tag.eq_ignore_ascii_case("link") && matches!(k.as_str(), "rel" | "href"))
            || (tag.eq_ignore_ascii_case("meta") && k == "property");
        x = x[i..].trim_start();
        if let Some(v) = x.strip_prefix('=') {
            let v = v.trim_start();
            let q = v.as_bytes().first().copied().unwrap_or_default();
            let (value, rest) = if matches!(q, b'\'' | b'"') {
                let v = &v[1..];
                let i = v.find(q as char).unwrap_or(v.len());
                (&v[..i], v.get(i + 1..).unwrap_or(""))
            } else {
                let i = v.find(char::is_whitespace).unwrap_or(v.len());
                (&v[..i], &v[i..])
            };
            if tag.eq_ignore_ascii_case("meta") && k == "content" && value.len() <= 4096 {
                pending_meta_content = Some(value);
            }
            if keep && value.len() <= 4096 {
                attrs.entry(k).or_insert_with(|| unescape(value));
            }
            x = rest;
        } else if keep {
            attrs.entry(k).or_insert_with(String::new);
        }
    }
    if attrs
        .get("property")
        .is_some_and(|v| matches!(v.as_str(), "og:url" | "og:title"))
    {
        if let Some(content) = pending_meta_content {
            attrs.insert("content".into(), unescape(content));
        }
    }
    (tag, attrs)
}
#[derive(Default)]
struct Html {
    page: Option<(Page, Url)>,
    foreign: bool,
    source_refs: Vec<(Page, Url)>,
    title: String,
    links: Vec<(Page, Url, String, String, Role)>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Normal,
    Artist,
    Title,
}
fn anchor_role(class: &str) -> Role {
    if class.split_whitespace().any(|c| {
        matches!(
            c,
            "soundTitle__username"
                | "soundTitle__usernameHero"
                | "trackItem__username"
                | "trackItem__artist"
                | "trackList__artist"
        )
    }) {
        Role::Artist
    } else if class.split_whitespace().any(|c| {
        matches!(
            c,
            "soundTitle__title"
                | "soundTitle__titleHero"
                | "trackItem__trackTitle"
                | "trackItem__title"
                | "trackList__title"
        )
    }) {
        Role::Title
    } else {
        Role::Normal
    }
}
fn gather(raw: &str) -> Result<Html> {
    let mut html = Html::default();
    let lower = raw.to_ascii_lowercase();
    let mut pos = 0;
    let mut anchor: Option<(Page, Url, String, String, Role)> = None;
    let mut skip: Vec<String> = Vec::new();
    let mut title_tag = false;
    // Chrome's "saved from url=(0041)https://..." comments help classify a saved /likes page.
    if let Some(i) = lower
        .get(..lower.len().min(4096))
        .and_then(|s| s.find("saved from url="))
    {
        let rest = &raw[i + 15..];
        if let Some((_, url)) = rest.split_once(')') {
            if let Some(u) = url
                .split(|c: char| c.is_whitespace() || c == '<' || c == '>')
                .next()
            {
                if let Some(page) = sc(u, false) {
                    html.source_refs.push(page.clone());
                    html.page = Some(page);
                } else if Url::parse(u).is_ok() {
                    html.foreign = true;
                }
            }
        }
    }
    let finalize =
        |a: &mut Option<(Page, Url, String, String, Role)>, h: &mut Html| -> Result<()> {
            if let Some((k, u, n, artist, role)) = a.take() {
                if h.links.len() >= LIMIT {
                    return Err(TOO_BIG);
                }
                h.links.push((k, u, label(&n), label(&artist), role));
            }
            Ok(())
        };
    while pos < raw.len() {
        let end = raw[pos..].find('<').map_or(raw.len(), |n| pos + n);
        if skip.is_empty() && end > pos {
            if let Some((_, _, v, _, _)) = anchor.as_mut() {
                if v.len() < 1024 {
                    v.push_str(&unescape(
                        &raw[pos..end].chars().take(1024).collect::<String>(),
                    ));
                }
            }
            if title_tag && html.title.len() < 512 {
                html.title.push_str(&unescape(
                    &raw[pos..end].chars().take(512).collect::<String>(),
                ));
            }
        }
        if end == raw.len() {
            break;
        }
        let rest = &raw[end + 1..];
        if rest.starts_with("!--") {
            pos = rest.find("-->").map_or(raw.len(), |i| end + 1 + i + 3);
            continue;
        }
        let Some(close) = tag_end(rest) else {
            break;
        };
        pos = end + close + 2;
        if close > 32000 {
            continue;
        }
        let tag = rest[..close].trim();
        if tag.starts_with(['!', '?']) {
            continue;
        }
        let closing = tag.starts_with('/');
        let (name, attrs) = tag_parts(tag.trim_start_matches('/'));
        let name = name.to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        if closing {
            if let Some(last) = skip.last() {
                if *last == name {
                    skip.pop();
                }
                continue;
            }
            if name == "a" {
                finalize(&mut anchor, &mut html)?;
            }
            if matches!(name.as_str(), "h1" | "title") {
                title_tag = false;
            }
            continue;
        }
        // Raw-text elements can contain '<' and fake anchor tags.
        if matches!(
            name.as_str(),
            "script" | "style" | "textarea" | "iframe" | "noscript" | "template"
        ) {
            let needle = format!("</{name}");
            pos = lower[pos..]
                .find(&needle)
                .and_then(|i| raw[pos + i..].find('>').map(|j| pos + i + j + 1))
                .unwrap_or(raw.len());
            continue;
        }
        let void = matches!(
            name.as_str(),
            "area"
                | "base"
                | "br"
                | "col"
                | "embed"
                | "hr"
                | "img"
                | "input"
                | "link"
                | "meta"
                | "param"
                | "source"
                | "track"
                | "wbr"
        ) || tag.ends_with('/');
        if let Some(last) = skip.last() {
            if *last == name && !void {
                if skip.len() >= 128 {
                    return Err(BAD);
                }
                skip.push(name);
            }
            continue;
        }
        if matches!(name.as_str(), "nav" | "footer" | "aside" | "button" | "svg")
            || attrs.contains_key("hidden")
            || attrs.get("style").is_some_and(|style| {
                let style: String = style
                    .chars()
                    .filter(|c| !c.is_ascii_whitespace())
                    .flat_map(char::to_lowercase)
                    .collect();
                style.split(';').any(|kv| {
                    matches!(
                        kv.trim_end_matches("!important"),
                        "display:none" | "visibility:hidden" | "visibility:collapse" | "opacity:0"
                    )
                })
            })
            || attrs
                .get("aria-hidden")
                .is_some_and(|x| x.eq_ignore_ascii_case("true"))
            || attrs.get("role").is_some_and(|r| {
                matches!(r.as_str(), "navigation" | "complementary" | "contentinfo")
            })
            || attrs.get("class").is_some_and(|v| {
                v.split_whitespace().any(|c| {
                    matches!(
                        c,
                        "relatedSounds"
                            | "sidebar"
                            | "userSidebar"
                            | "listenDetails__sidebar"
                            | "hidden"
                            | "d-none"
                            | "sc-hidden"
                            | "sc-visuallyhidden"
                            | "sr-only"
                    )
                })
            })
        {
            if !void {
                skip.push(name);
            }
            continue;
        }
        let attr = |k: &str| attrs.get(k).map(String::as_str).unwrap_or("");
        if (name == "link"
            && attr("rel")
                .split_whitespace()
                .any(|x| x.eq_ignore_ascii_case("canonical")))
            || (name == "meta" && attr("property") == "og:url")
        {
            let value = if name == "link" {
                attr("href")
            } else {
                attr("content")
            };
            if let Some(page) = sc(value, false) {
                if html.source_refs.len() >= 16 {
                    return Err(SCOPE);
                }
                html.source_refs.push(page.clone());
                html.page = Some(page);
            } else if Url::parse(value).is_ok() {
                html.foreign = true;
            }
        }
        if name == "meta" && attr("property") == "og:title" {
            html.title = label(attr("content"));
        }
        if name == "h1" {
            html.title.clear();
            title_tag = true;
        }
        if name == "title" && html.title.is_empty() {
            title_tag = true;
        }
        if name == "a" {
            finalize(&mut anchor, &mut html)?;
            if let Some((kind, u)) = sc(attr("href"), true) {
                let title = String::new();
                anchor = Some((
                    kind,
                    u,
                    title,
                    attr("data-artist").to_owned(),
                    anchor_role(attr("class")),
                ));
            }
        }
    }
    finalize(&mut anchor, &mut html)?;
    Ok(html)
}
// An artist is only inferred from a visible username-class anchor whose
// URL owner matches the track URL. Never infer artist from an arbitrary
// previous profile link (e.g. the user whose likes page was opened).
type VisibleLink = (Page, Url, String, String, Role);
fn track_labels(mut links: Vec<VisibleLink>) -> Vec<VisibleLink> {
    let artists: HashMap<String, String> = links
        .iter()
        .filter(|(kind, _, name, _, role)| {
            *kind == Page::Profile && *role == Role::Artist && !name.is_empty()
        })
        .map(|(_, url, name, _, _)| (url.path().trim_matches('/').to_owned(), name.clone()))
        .collect();
    // A track URL might occur in an artwork/play-count link and in its actual
    // title. Prefer title-class anchors and ignore generic duplicates only
    // when a genuine title exists for that same URL.
    let title_urls: HashSet<String> = links
        .iter()
        .filter(|(kind, _, name, _, role)| {
            *kind == Page::Track && *role == Role::Title && !name.is_empty()
        })
        .map(|(_, url, _, _, _)| url.to_string())
        .collect();
    links.retain(|(kind, url, _, _, role)| {
        *kind != Page::Track || *role == Role::Title || !title_urls.contains(url.as_str())
    });
    for (kind, url, _, artist, _) in &mut links {
        if *kind == Page::Track && artist.is_empty() {
            if let Some(owner) = url.path_segments().and_then(|mut s| s.next()) {
                if let Some(name) = artists.get(owner) {
                    artist.clone_from(name);
                }
            }
        }
    }
    links
}
fn snapshot(raw: &str, fallback: &str) -> Result<Vec<BatchSource>> {
    let html = gather(raw)?;
    if html.foreign {
        return Err("This saved page does not identify a public SoundCloud source.");
    }
    let mut out = Vec::new();
    let mut known = HashMap::new();
    let mut tracks = HashSet::new();
    let mut total = 0;
    let mut section = match html.page.as_ref() {
        Some((kind @ (Page::Set | Page::Likes), u)) => Some(source(*kind, u, &html.title)),
        _ => None,
    };
    let profile_index = matches!(
        html.page.as_ref().map(|p| p.0),
        Some(Page::Sets | Page::Profile)
    );
    let loose = !profile_index && section.is_none() && !html.links.iter().any(|l| l.0 == Page::Set);
    if loose {
        section = Some(local(
            if html.title.is_empty() {
                fallback
            } else {
                &html.title
            },
            false,
        ));
    }
    for (kind, u, name, artist, _) in track_labels(html.links) {
        if kind == Page::Track {
            if let Some(s) = section.as_mut() {
                if !name.is_empty() && tracks.insert(u.to_string()) {
                    let item = if artist.is_empty() {
                        Song::split(&name)
                    } else {
                        Song::new(&name, &artist)
                    };
                    add(s, item, &mut total)?;
                }
            }
        } else if matches!(kind, Page::Set | Page::Likes)
            && section.as_ref().is_none_or(|s| s.url.is_none())
        {
            // A profile's sidebar may also contain links to other users' likes.
            if kind == Page::Likes
                && html.page.as_ref().is_some_and(|(_, base)| {
                    u.path_segments().and_then(|mut it| it.next())
                        != base.path_segments().and_then(|mut it| it.next())
                })
            {
                continue;
            }
            selected_group(&mut out, &mut known, kind, &u, &name)?;
        }
    }
    if let Some(mut s) = section {
        if !s.songs.is_empty() || s.url.is_some() {
            s.incomplete = true;
            out.insert(0, s);
        }
    }
    for s in &mut out {
        s.incomplete = true;
    } // rendered snapshot, never guarantees every lazy-loaded row
    finish(out)
}

const SCOPE: &str = "This snapshot does not match the selected public SoundCloud page.";
const ROWS: &str = "No track rows found. Copy visible HTML or paste one 'artist - title' line per track (or artist<TAB>title).";
fn profile_target(raw: &str, liked: bool) -> Result<(Page, Url)> {
    let (kind, mut url) = sc(raw, false).ok_or(BAD_URL)?;
    let owner = url
        .path_segments()
        .and_then(|mut p| p.next())
        .ok_or(BAD_URL)?
        .to_owned();
    let kind = match (kind, liked) {
        (Page::Profile, true) | (Page::Likes, true) => Page::Likes,
        (Page::Profile, false) | (Page::Sets, false) => Page::Sets,
        (Page::Set, false) => Page::Set,
        _ => return Err(SCOPE),
    };
    match kind {
        Page::Likes => url.set_path(&format!("/{owner}/likes")),
        Page::Sets => url.set_path(&format!("/{owner}/sets")),
        _ => {}
    }
    Ok((kind, url))
}
fn owner(url: &Url) -> Option<&str> {
    url.path_segments()?.next()
}
fn matches_scope(expected: &(Page, Url), observed: &(Page, Url)) -> bool {
    owner(&expected.1) == owner(&observed.1)
        && (observed.0 == Page::Profile || expected.1.path() == observed.1.path())
}
fn scoped_name(target: &(Page, Url)) -> String {
    if target.0 == Page::Likes {
        "Liked Songs".into()
    } else {
        label(
            &target
                .1
                .path_segments()
                .and_then(|mut p| p.next_back())
                .unwrap_or("Playlist")
                .replace('-', " "),
        )
    }
}
fn scoped_group(target: &(Page, Url), name: &str) -> BatchSource {
    let mut s = source(target.0, &target.1, name);
    s.incomplete = true;
    s
}
fn snapshot_rows(input: &str, target: &(Page, Url)) -> Result<Vec<BatchSource>> {
    if target.0 == Page::Sets {
        let mut groups = plain(input, "Imported tracks")?;
        if groups.iter().any(|s| {
            s.liked
                || !s
                    .url
                    .as_deref()
                    .and_then(|u| sc(u, false))
                    .is_some_and(|(k, u)| k == Page::Set && owner(&u) == owner(&target.1))
        }) {
            return Err(SCOPE);
        }
        for s in &mut groups {
            s.incomplete = true;
        }
        return finish(groups);
    }
    let mut group = scoped_group(target, &scoped_name(target));
    let first = input
        .lines()
        .find(|s| !s.trim().is_empty())
        .unwrap_or("")
        .to_ascii_lowercase();
    // Accept structured copies/exports only when a clear title and artist header
    // exists. Arbitrary copied browser controls and standalone counters are not songs.
    let header = first
        .split([',', ';', '\t'])
        .map(str::trim)
        .collect::<Vec<_>>();
    let titled = header.iter().any(|s| {
        matches!(
            *s,
            "title" | "name" | "track" | "track title" | "track name" | "song"
        )
    });
    let artist = header.iter().any(|s| {
        matches!(
            *s,
            "artist" | "artist name" | "artists" | "artist names" | "artist name(s)"
        )
    });
    if header.len() >= 2 && titled && artist {
        let list = super::table(input, false);
        group.songs = list.songs;
    } else {
        let mut n = 0;
        for l in input.lines() {
            let l = l.trim();
            if l.is_empty() {
                continue;
            }
            if l.len() > 16384 {
                return Err(TOO_BIG);
            }
            let lower = l.to_ascii_lowercase();
            if l.contains("://")
                || l.starts_with('<')
                || l.starts_with('#')
                || [
                    "cookie:",
                    "authorization:",
                    "set-cookie:",
                    "bearer ",
                    "access_token=",
                    "client_secret=",
                    "oauth_token=",
                    "javascript:",
                    "data:",
                    "file:",
                ]
                .iter()
                .any(|p| lower.starts_with(p))
            {
                return Err(ROWS);
            }
            let (a, t) = ["\t", " - ", " – ", " — "]
                .iter()
                .find_map(|&sep| l.split_once(sep))
                .ok_or(ROWS)?;
            if a.trim().is_empty() || t.trim().is_empty() || a.contains('\t') || t.contains('\t') {
                return Err(ROWS);
            }
            add(&mut group, Song::new(t, a), &mut n)?;
        }
    }
    if group.songs.is_empty() {
        return Err(ROWS);
    }
    Ok(vec![group])
}
fn scoped_html(raw: &str, target: &(Page, Url)) -> Result<Vec<BatchSource>> {
    let h = gather(raw)?;
    if h.foreign || h.source_refs.iter().any(|p| !matches_scope(target, p)) {
        return Err(SCOPE);
    }
    let mut links = track_labels(h.links);
    if target.0 == Page::Sets {
        let mut out = Vec::new();
        let mut known = HashMap::new();
        for (k, u, n, _, _) in links {
            if k == Page::Set && owner(&u) == owner(&target.1) {
                selected_group(&mut out, &mut known, k, &u, &n)?;
            }
        }
        for s in &mut out {
            s.incomplete = true;
        }
        return finish(out);
    }
    // When there are explicit visible track-title elements, exclude miscellaneous
    // play/related links. If this is a compact fragment with plain anchors, the
    // user explicitly selected those track links and can review them.
    if links
        .iter()
        .any(|(k, _, n, _, r)| *k == Page::Track && *r == Role::Title && !n.is_empty())
    {
        links.retain(|(k, _, _, _, r)| *k != Page::Track || *r == Role::Title);
    }
    let name = if target.0 == Page::Set && !h.title.trim().is_empty() {
        label(&h.title)
    } else {
        scoped_name(target)
    };
    let mut group = scoped_group(target, &name);
    let mut seen = HashSet::new();
    let mut total = 0;
    for (k, u, n, a, _) in links {
        if k != Page::Track || n.trim().is_empty() || !seen.insert(u.to_string()) {
            continue;
        }
        let item = if a.is_empty() {
            Song::split(&n)
        } else {
            Song::new(&n, &a)
        };
        add(&mut group, item, &mut total)?;
    }
    if group.songs.is_empty() {
        return Err(ROWS);
    }
    Ok(vec![group])
}
/// Read user-provided visible track rows with an explicit source-page binding.
/// No network traffic or account reads. A browser snapshot is always partial
/// (the page may have dynamically loaded fewer rows than the actual collection).
pub(crate) fn profile_snapshot_text(
    input: &str,
    profile: &str,
    liked: bool,
) -> Result<Vec<BatchSource>> {
    if input.len() > MAX {
        return Err(TOO_BIG);
    }
    let target = profile_target(profile, liked)?;
    let raw = input.trim().trim_start_matches('\u{feff}').trim();
    if raw.is_empty() || raw.contains('\0') {
        return Err(ROWS);
    }
    // The raw Windows CF_HTML clipboard representation optionally contains a
    // SourceURL and a selected fragment. Restrict extraction to that fragment.
    if raw.starts_with("Version:") {
        let (header, html) = raw.split_at(raw.find('<').ok_or(ROWS)?);
        if let Some(src) = header.lines().find_map(|l| l.strip_prefix("SourceURL:")) {
            let page = sc(src.trim(), false).ok_or(SCOPE)?;
            if !matches_scope(&target, &page) {
                return Err(SCOPE);
            }
        }
        let (_, fragment) = html.split_once("<!--StartFragment-->").ok_or(ROWS)?;
        let (fragment, _) = fragment.split_once("<!--EndFragment-->").ok_or(ROWS)?;
        return scoped_html(fragment, &target);
    }
    if raw.starts_with('<') {
        scoped_html(raw, &target)
    } else {
        snapshot_rows(raw, &target)
    }
}
pub(crate) fn profile_snapshot_file(
    path: &Path,
    profile: &str,
    liked: bool,
) -> Result<Vec<BatchSource>> {
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .ok_or(ROWS)?
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "htm" | "html" | "txt" | "csv" | "tsv") {
        return Err("Choose a saved HTML, TXT, CSV or TSV snapshot of this public page.");
    }
    let raw = super::file_text(path).ok_or(
        "Cannot read the snapshot. Use UTF-8/UTF-16 and keep the local file under 10 MiB.",
    )?;
    profile_snapshot_text(&raw, profile, liked)
}

pub(crate) fn batch_text(input: &str) -> Result<Vec<BatchSource>> {
    if input.len() > MAX {
        return Err(TOO_BIG);
    }
    let s = input.trim().trim_start_matches('\u{feff}').trim();
    if s.is_empty() || s.contains('\0') {
        return Err(BAD);
    }
    if s.starts_with('<') {
        snapshot(s, "Saved tracks")
    } else {
        plain(s, "Imported tracks")
    }
}
fn json_batch(raw: &str, fallback: &str) -> Result<Vec<BatchSource>> {
    let v: serde_json::Value = serde_json::from_str(raw).map_err(|_| BAD)?;
    let array_lists = v
        .as_array()
        .filter(|a| !a.is_empty() && a.iter().all(|x| x.get("tracks").is_some()));
    let playlists = v
        .get("playlists")
        .and_then(|v| v.as_array())
        .or(array_lists);
    let likes = v.get("likes").filter(|v| v.is_array());
    if playlists.is_none() && likes.is_none() {
        return ready(super::soundcloud(&v), fallback, false)
            .map(|v| vec![v])
            .ok_or(BAD);
    }
    let mut out = Vec::new();
    let mut total = 0usize;
    if let Some(lists) = playlists {
        if lists.len() > LIMIT {
            return Err(TOO_BIG);
        }
        for p in lists {
            let url = p
                .get("permalink_url")
                .and_then(|v| v.as_str())
                .and_then(public_set_url);
            if let Some(mut item) = ready(super::soundcloud(p), fallback, false) {
                total = total.saturating_add(item.songs.len());
                if total > LIMIT {
                    return Err(TOO_BIG);
                }
                item.url = url;
                out.push(item);
            } else if let Some(url) = url {
                out.push(BatchSource {
                    name: p["title"]
                        .as_str()
                        .map(label)
                        .unwrap_or_else(|| url.clone()),
                    url: Some(url),
                    incomplete: true,
                    ..Default::default()
                });
            }
        }
    }
    if let Some(likes) = likes {
        if let Some(group) = ready(super::soundcloud(likes), "Likes", true) {
            if total.saturating_add(group.songs.len()) > LIMIT {
                return Err(TOO_BIG);
            }
            out.push(group);
        }
    }
    finish(out)
}
pub(crate) fn batch_file(path: &Path) -> Result<Vec<BatchSource>> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let raw = super::file_text(path).ok_or(
        "Cannot read this export. Use a local UTF-8/UTF-16 text file no larger than 10 MiB.",
    )?;
    let raw = raw.trim_start_matches('\u{feff}');
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Imported tracks");
    match ext.as_str() {
        "html" | "htm" => snapshot(raw, name),
        "txt" => {
            let header = raw.lines().next().unwrap_or("").to_ascii_lowercase();
            if (header.contains('\t') || header.contains(',') || header.contains(';'))
                && header.contains("artist")
                && (header.contains("title") || header.contains("track") || header.contains("name"))
            {
                ready(super::table(raw, true), name, false)
                    .map(|v| vec![v])
                    .ok_or(BAD)
            } else {
                plain(raw, name)
            }
        }
        "csv" | "tsv" => ready(super::table(raw, false), name, false)
            .map(|v| vec![v])
            .ok_or(BAD),
        "json" => json_batch(raw, name),
        _ => Err("Choose HTML, TXT, CSV, TSV or JSON."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an explicitly supplied public metadata-only fixture"]
    fn profile_real_public_snapshot() {
        let path = std::env::var_os("KUROTIFY_PROFILE_SNAPSHOT_TEST_FILE").expect("fixture path");
        let url = std::env::var("KUROTIFY_PROFILE_SNAPSHOT_TEST_URL").expect("public source URL");
        let count: usize = std::env::var("KUROTIFY_PROFILE_SNAPSHOT_TEST_COUNT")
            .expect("fixture row count")
            .parse()
            .expect("integer count");
        let path = Path::new(&path);
        let groups = profile_snapshot_file(path, &url, true).expect("parse public snapshot");
        assert_eq!(groups.len(), 1);
        assert!(groups[0].liked && groups[0].incomplete);
        assert_eq!(groups[0].songs.len(), count);
        let raw = super::super::file_text(path).expect("fixture text");
        let mut rows = raw.lines().filter(|s| !s.trim().is_empty());
        assert_eq!(rows.next(), Some("artist\ttitle"), "fixture header");
        // Compare each exact TSV row against the parsed result in source order.
        let expected = rows
            .map(|s| s.split_once('\t').expect("artist + title"))
            .collect::<Vec<_>>();
        assert_eq!(expected.len(), count);
        for (song, (artist, title)) in groups[0].songs.iter().zip(expected) {
            assert!(!song.title.is_empty() && !song.artist.is_empty());
            assert!(
                song.artist == artist && song.title == title,
                "fixture row mismatch"
            );
        }
    }

    #[test]
    fn selected_rendered_likes_maps_explicit_artist_links_and_does_not_import_chrome() {
        let html = r#"<main><link rel="canonical" href="https://soundcloud.com/fixture-account/likes">
        <div><a href="/artist/lights">Play</a><a href="/artist" class="soundTitle__username sc-link">Astral Unit</a><a class="soundTitle__title" href="/artist/lights"><span>North &amp; Light</span></a></div>
        <a class="soundTitle__username" href="/another">Paper City</a><a class="soundTitle__title" href="/another/arrival">Arrival</a>
        <a href="/unrelated/guess">Not selected</a>
        </main>"#;
        let out =
            profile_snapshot_text(html, "https://soundcloud.com/fixture-account", true).unwrap();
        assert_eq!(out.len(), 1);
        assert!(out[0].liked && out[0].incomplete);
        assert_eq!(
            out[0].url.as_deref(),
            Some("https://soundcloud.com/fixture-account/likes")
        );
        assert_eq!(out[0].songs.len(), 2);
        assert_eq!(out[0].songs[0].artist, "Astral Unit");
        assert_eq!(out[0].songs[1].artist, "Paper City");
        assert!(profile_snapshot_text(html, "https://soundcloud.com/not-fixture", true).is_err());
    }
    #[test]
    fn empty_initial_html_cannot_turn_counts_into_songs() {
        let html = r#"<link rel="canonical" href="https://soundcloud.com/fixture/likes"><script>window.fake={"likes_count":44}</script><h1>44 Likes</h1>"#;
        assert!(profile_snapshot_text(html, "https://soundcloud.com/fixture", true).is_err());
        assert!(
            profile_snapshot_text(
                "Likes\n44\nSoundCloud\nArtist unknown",
                "https://soundcloud.com/fixture",
                true
            )
            .is_err()
        );
    }
    #[test]
    fn exact_snapshot_scope_sets_and_explicit_plain_rows() {
        let target = "https://soundcloud.com/fixture/sets/night-drive";
        let g = profile_snapshot_text(
            "Astral Unit - Northern Lights\nPaper City — Arrival",
            target,
            false,
        )
        .unwrap();
        assert_eq!(g[0].songs.len(), 2);
        assert_eq!(g[0].name, "night drive");
        assert!(!g[0].liked);
        let g = profile_snapshot_text(
            "artist,title\nAstral Unit,Northern Lights",
            "https://soundcloud.com/fixture/likes",
            true,
        )
        .unwrap();
        assert!(g[0].liked && g[0].incomplete);
        assert_eq!(g[0].songs[0].artist, "Astral Unit");
        assert!(
            profile_snapshot_text(
                "https://soundcloud.com/another/sets/a",
                "https://soundcloud.com/fixture/sets",
                false
            )
            .is_err()
        );
        assert!(
            profile_snapshot_text(
                "https://soundcloud.com/fixture/sets/a",
                "https://soundcloud.com/fixture/sets",
                false
            )
            .is_ok()
        );
        let g=profile_snapshot_text("<link rel='canonical' href='https://soundcloud.com/fixture/sets'><a href='/fixture/sets/a'>A</a><a href='/another/sets/b'>B</a>","https://soundcloud.com/fixture",false).unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].name, "A");
    }
    #[test]
    fn cf_html_uses_selected_fragment_and_its_declared_page() {
        let s = "Version:1.0\r\nSourceURL:https://soundcloud.com/fixture/likes\r\n<html><a href='/fake/trick'>Bad</a><!--StartFragment--><a href='/artist/song' data-artist='Artist'>Song</a><!--EndFragment--></html>";
        let g = profile_snapshot_text(s, "https://soundcloud.com/fixture/likes", true).unwrap();
        assert_eq!(g[0].songs.len(), 1);
        assert_eq!(g[0].songs[0].artist, "Artist");
        assert!(profile_snapshot_text(s, "https://soundcloud.com/another/likes", true).is_err());
    }
    #[test]
    fn normalized_queue_separates_likes() {
        let groups=batch_text("https://www.soundcloud.com/u/sets/late?utm_source=x\nhttps://soundcloud.com/u/sets/late#dup\nhttps://soundcloud.com/u/likes\nA - B").unwrap();
        assert_eq!(groups.len(), 2);
        assert!(!groups[0].liked);
        assert!(groups[0].songs.is_empty());
        assert!(groups[1].liked);
        assert_eq!(groups[1].songs[0].artist, "A");
        assert_eq!(groups[1].songs[0].title, "B");
        assert_eq!(
            profile_url("https://soundcloud.com/a/sets/?foo=1").as_deref(),
            Some("https://soundcloud.com/a")
        );
        assert!(public_set_url("https://soundcloud.com/a/likes").is_none());
        assert!(batch_text("https://on.soundcloud.com/Ab3").is_ok());
    }
    #[test]
    fn ignores_unsafe_or_unattributed_urls() {
        for url in [
            "https://soundcloud.com.attacker.org/u/sets/a",
            "https://alice@soundcloud.com/u/sets/p",
            "http://soundcloud.com/x/likes",
            "https://soundcloud.com/me/sets/a?secret_token=z",
            "https://soundcloud.com/user/sets/name/s-secret",
            "https://example.test/q",
            "https://soundcloud.com/search",
            "https://soundcloud.com/a/my-track",
        ] {
            assert!(batch_text(url).is_err(), "{url}");
        }
        assert!(batch_text("https://soundcloud.com/user\nnot a playlist").is_err());
    }
    #[test]
    fn saved_likes_ignores_hidden_rows_and_deduplicates_visible_links() {
        let html = r#"<html><head><link REL="canonical" href="https://soundcloud.com/user/likes"></head><body>
        <nav><a href="/s/bogus">Nav</a></nav><script>let bogus='<a href="/q/r">Fake</a>'</script>
        <div aria-hidden="true"><a href="/s/hidden">Hidden</a></div>
        <meta name="csrf-token" content="fixture-do-not-copy"><div style="display: none!important"><a href="/s/hidden-two">Hidden 2</a></div>
        <div class="sc-visuallyhidden"><a href="/s/hidden-three">Hidden 3</a></div>
        <main><a href="/a/hello" onclick="unused()" data-account-token="fixture-do-not-copy" data-artist="Art &amp; Co"><span>Waves &amp; Rain</span></a>
        <a href="/a/hello">Duplicate label</a><a href="/b/next">B - Next</a></main>
        <aside><a href="/other/spam">Sponsored</a></aside></body></html>"#;
        let g = batch_text(html).unwrap();
        assert_eq!(g.len(), 1);
        assert!(g[0].liked && g[0].incomplete);
        assert_eq!(g[0].songs.len(), 2);
        assert!(!format!("{g:?}").contains("do-not-copy"));
        assert_eq!(g[0].songs[0].title, "Waves & Rain");
        assert_eq!(g[0].songs[0].artist, "Art & Co");
    }
    #[test]
    fn saved_profile_returns_sources_not_playlist_songs() {
        let html = r#"<link rel='canonical' href='https://soundcloud.com/me/sets'><a href='/me/sets/one'>One</a><a href='/me/sets/one#x'>Again</a><a href='/me/sets/two'>Two</a><a href='/me/likes'>Likes</a><a href='/other/likes'>Skip</a><a href='/me/track'>Not a playlist</a>"#;
        let g = batch_text(html).unwrap();
        assert_eq!(g.len(), 3);
        assert_eq!(g[0].name, "One");
        assert_eq!(g[1].name, "Two");
        assert!(g[2].liked);
        assert!(g.iter().all(|s| s.songs.is_empty()));
        assert!(
            batch_text(
                "<link rel='canonical' href='https://other.test'><a href='/someone/track'>bad"
            )
            .is_err()
        );
    }
    #[test]
    fn incomplete_input_and_json_boundaries() {
        assert!(batch_text("").is_err());
        assert!(batch_text("a\0b").is_err());
        assert!(batch_text("<script><a href='/u/sets/p'>").is_err());
        let j = r#"{"playlists":[{"title":"One","tracks":[{"title":"Song"}]},{"title":"Two","tracks":[{"title":"Other"}]}],"likes":[{"track":{"title":"Same"}}]}"#;
        let g = json_batch(j, "export").unwrap();
        assert_eq!(g.len(), 3);
        assert_eq!(g[0].name, "One");
        assert!(g[2].liked);
        assert_eq!(g[2].songs[0].title, "Same");
    }
    #[test]
    fn two_thousand_selected_tracks_restored_without_plan_limit() {
        let mut s = String::new();
        for i in 0..10 {
            s.push_str(&format!("# List {i}\n"));
            for j in 0..200 {
                s.push_str(&format!("Artist - Track {i}-{j}\n"));
            }
        }
        let groups = batch_text(&s).unwrap();
        assert_eq!(groups.len(), 10);
        assert_eq!(groups.iter().map(|s| s.songs.len()).sum::<usize>(), 2000);
        assert!(groups.iter().all(|s| !s.incomplete));
        let csv = format!(
            "title,artist\n{}",
            (0..750).map(|i| format!("T{i},A\n")).collect::<String>()
        );
        let one = super::super::table(&csv, false);
        assert_eq!(one.songs.len(), 750);
        assert!(!one.incomplete);
    }
}
