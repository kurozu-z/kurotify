//! Read public SoundCloud collection metadata via its documented API, never a player or web session.
use super::{auth, page_url, Group, Kind, Library, Result, Service};
use reqwest::{Client, Url};
use serde_json::Value;
use std::collections::HashSet;

const BAD_LINK: &str = "Use a public SoundCloud profile, likes or playlist URL.";
const NOT_FOUND: &str = "SoundCloud couldn't resolve that public link. Copy the full profile or playlist URL, or open a saved HTML file.";
const NO_GROUPS: &str = "No public playlists were visible at that link.";
const TOO_MANY: &str = "Too many collections in one import. Select a smaller batch.";

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
enum Scope {
    Profile,
    Likes,
    Sets,
    One,
    Short,
}

fn public_url(input: &str) -> Result<(Url, Scope)> {
    let raw = input.trim();
    if raw.len() > 4096 || raw.contains('\\') || raw.chars().any(char::is_control) {
        return Err(BAD_LINK);
    }
    let mut u = Url::parse(raw).map_err(|_| BAD_LINK)?;
    if u.scheme() != "https"
        || u.port().is_some()
        || !u.username().is_empty()
        || u.password().is_some()
        || u.query_pairs()
            .any(|(k, _)| k.eq_ignore_ascii_case("secret_token"))
    {
        return Err(BAD_LINK);
    }
    u.set_fragment(None);
    u.set_query(None);
    let segments: Vec<_> = u
        .path()
        .trim_end_matches('/')
        .trim_start_matches('/')
        .split('/')
        .collect();
    let slug = |s: &str| {
        !s.is_empty()
            && s.len() <= 256
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
    };
    match u.host_str() {
        Some("on.soundcloud.com") if matches!(&segments[..], [s] if slug(s)) => {
            Ok((u, Scope::Short))
        }
        Some("soundcloud.com" | "www.soundcloud.com") => {
            let (owner, scope) = match segments.as_slice() {
                [name] if slug(name) => (*name, Scope::Profile),
                [name, "likes"] if slug(name) => (*name, Scope::Likes),
                [name, "sets"] if slug(name) => (*name, Scope::Sets),
                [name, "sets", set] if slug(name) && slug(set) => (*name, Scope::One),
                _ => return Err(BAD_LINK),
            };
            if [
                "discover",
                "search",
                "stream",
                "you",
                "upload",
                "charts",
                "stations",
                "settings",
                "terms-of-use",
                "pages",
            ]
            .contains(&owner)
            {
                return Err(BAD_LINK);
            }
            let path = if scope == Scope::One {
                format!("/{owner}/sets/{}", segments[2])
            } else {
                format!("/{owner}")
            };
            u.set_host(Some("soundcloud.com")).map_err(|_| BAD_LINK)?;
            u.set_path(&path);
            Ok((u, scope))
        }
        _ => Err(BAD_LINK),
    }
}

fn urn(v: &Value, collection: &str) -> Option<String> {
    let prefix = format!("soundcloud:{collection}:");
    if let Some(raw) = v["urn"].as_str() {
        let n = raw.strip_prefix(&prefix)?;
        if !n.is_empty() && n.len() <= 20 && n.bytes().all(|c| c.is_ascii_digit()) {
            return Some(raw.into());
        }
        return None;
    }
    v["id"]
        .as_u64()
        .or_else(|| v["id"].as_str()?.parse::<u64>().ok())
        .map(|id| format!("{prefix}{id}"))
}

fn api_resource(location: &str) -> Result<Url> {
    let mut u = page_url(Service::SoundCloud, location).map_err(|_| NOT_FOUND)?;
    let path = u.path().replace("%3A", ":").replace("%3a", ":");
    let parts: Vec<_> = path.trim_start_matches('/').split('/').collect();
    let [coll, id] = parts.as_slice() else {
        return Err(NOT_FOUND);
    };
    if !matches!(*coll, "users" | "playlists") {
        return Err(NOT_FOUND);
    }
    let prefix = format!("soundcloud:{coll}:");
    let n = id.strip_prefix(&prefix).unwrap_or(id);
    if n.is_empty()
        || n.len() > 20
        || !n.bytes().all(|c| c.is_ascii_digit())
        || u.query_pairs()
            .any(|(k, _)| k.eq_ignore_ascii_case("secret_token"))
    {
        return Err(NOT_FOUND);
    }
    u.set_query(None);
    u.set_fragment(None);
    if *coll == "playlists" {
        u.query_pairs_mut().append_pair("show_tracks", "false");
    }
    Ok(u)
}

pub(super) fn is_metadata_url(u: &Url) -> bool {
    if u.scheme() != "https"
        || u.host_str() != Some("api.soundcloud.com")
        || u.port().is_some()
        || !u.username().is_empty()
        || u.password().is_some()
    {
        return false;
    }
    let path = u.path().trim_start_matches('/');
    let segments: Vec<_> = path.split('/').collect();
    matches!(
        segments.as_slice(),
        ["me", "likes", "tracks" | "playlists"]
            | ["me", "playlists" | "followings"]
            | ["users" | "playlists", _]
            | ["users", _, "likes", "tracks" | "playlists"]
            | ["users", _, "playlists"]
            | ["playlists", _, "tracks"]
            | ["users" | "tracks" | "playlists"]
    )
}
fn sc_error(status: reqwest::StatusCode) -> &'static str {
    match status.as_u16() {
        401 => "SoundCloud rejected the app credentials or the session expired. Check the credentials and reopen the import.",
        403|404 => NOT_FOUND,
        429 => "SoundCloud rate limit reached. Wait and try the import again.",
        _ => "SoundCloud didn't return the requested public metadata. Try again or open a saved file.",
    }
}
pub(super) async fn json_body(mut r: reqwest::Response) -> Result<Value> {
    const MAX: usize = 10 << 20;
    if !r.status().is_success() {
        return Err(sc_error(r.status()));
    }
    if r.content_length().is_some_and(|n| n > MAX as u64) {
        return Err("The metadata page is too large.");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = r.chunk().await.map_err(|_| super::LOAD)? {
        if chunk.len() > MAX - bytes.len() {
            return Err("The metadata page is too large.");
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| super::LOAD)
}

#[derive(Default)]
struct Groups {
    rows: Vec<Group>,
    paths: HashSet<String>,
    partial: bool,
}
impl Groups {
    fn add(&mut self, kind: Kind, name: &str, path: String) -> Result<()> {
        if !self.paths.contains(&path) {
            if self.rows.len() >= super::metadata::LIMIT {
                return Err(TOO_MANY);
            }
            self.paths.insert(path.clone());
            self.rows.push(Group::new(kind, name, &path));
        }
        Ok(())
    }
    fn playlist(&mut self, item: &Value) -> Result<()> {
        let p = item.get("playlist").unwrap_or(item);
        if p["sharing"].as_str() == Some("private") {
            return Ok(());
        }
        let (Some(id), Some(title)) = (
            urn(p, "playlists"),
            p["title"].as_str().filter(|s| !s.is_empty()),
        ) else {
            self.partial = true;
            return Ok(());
        };
        self.add(
            Kind::Playlist,
            title,
            format!(
                "/playlists/{id}/tracks?linked_partitioning=true&access=playable,preview,blocked"
            ),
        )
    }
}

impl Library {
    async fn resolved(&self, c: &Client, permalink: &Url) -> Result<Value> {
        let mut endpoint = page_url(Service::SoundCloud, "/resolve")?;
        endpoint
            .query_pairs_mut()
            .append_pair("url", permalink.as_str());
        let response = c
            .get(endpoint)
            .header(reqwest::header::ACCEPT, "application/json")
            .header(
                reqwest::header::AUTHORIZATION,
                format!("OAuth {}", self.access.token),
            )
            .send()
            .await
            .map_err(|_| super::LOAD)?;
        if response.status().is_redirection() {
            let target = api_resource(
                response
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|v| v.to_str().ok())
                    .ok_or(NOT_FOUND)?,
            )?;
            self.page(c, target).await
        } else {
            json_body(response).await
        }
    }

    async fn discover(
        &self,
        c: &Client,
        source: &Url,
        scope: Scope,
        groups: &mut Groups,
    ) -> Result<()> {
        let v = self.resolved(c, source).await?;
        match v["kind"].as_str() {
            Some("playlist") if matches!(scope, Scope::One | Scope::Short) => {
                if v["sharing"].as_str() == Some("private") || urn(&v, "playlists").is_none() {
                    return Err(NOT_FOUND);
                }
                groups.playlist(&v)?;
            }
            Some("user") if !matches!(scope, Scope::One) => {
                let id = urn(&v, "users").ok_or(NOT_FOUND)?;
                let name = v["username"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or("SoundCloud");
                let lists = format!("/users/{id}/playlists?show_tracks=false&linked_partitioning=true&limit=100&access=playable,preview,blocked");
                let liked =
                    format!("/users/{id}/likes/playlists?linked_partitioning=true&limit=100");
                if scope != Scope::Sets {
                    groups.add(Kind::Likes, &format!("{name} · Liked tracks"),
                        format!("/users/{id}/likes/tracks?linked_partitioning=true&limit=100&access=playable,preview,blocked"))?;
                }
                if scope != Scope::Likes {
                    self.pages(c, &lists, |row| groups.playlist(row)).await?;
                }
                if matches!(scope, Scope::Profile | Scope::Short) {
                    if let Err(error) = self.pages(c, &liked, |row| groups.playlist(row)).await {
                        if error == TOO_MANY {
                            return Err(error);
                        }
                        groups.partial = true;
                    }
                }
            }
            _ => return Err(NOT_FOUND),
        }
        Ok(())
    }

    pub async fn soundcloud_sources(urls: &[String], c: &Client) -> Result<Self> {
        if urls.is_empty() {
            return Err(BAD_LINK);
        }
        if urls.len() > 2000 {
            return Err(TOO_MANY);
        }
        let input = urls
            .iter()
            .map(|s| public_url(s))
            .collect::<Result<Vec<_>>>()?;
        let mut seen = HashSet::new();
        let mut lib = Self {
            service: Service::SoundCloud,
            access: auth::public_soundcloud(c).await?,
            groups: Vec::new(),
            partial: false,
        };
        let mut groups = Groups::default();
        let mut error = None;
        for (u, k) in input {
            if !seen.insert((u.clone(), k)) {
                continue;
            }
            if let Err(e) = lib.discover(c, &u, k, &mut groups).await {
                if e == TOO_MANY {
                    return Err(e);
                }
                error = Some(e);
                groups.partial = true;
            }
        }
        if groups.rows.is_empty() {
            return Err(error.unwrap_or(NO_GROUPS));
        }
        lib.groups = groups.rows;
        lib.partial = groups.partial;
        Ok(lib)
    }

    pub async fn soundcloud_profile(url: &str, c: &Client) -> Result<Self> {
        Self::soundcloud_sources(&[url.to_owned()], c).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn scopes_preserve_choice_and_strip_tracking() {
        let samples = [
            ("https://soundcloud.com/alex/", Scope::Profile, "/alex"),
            (
                "https://www.soundcloud.com/alex/likes?utm_source=x",
                Scope::Likes,
                "/alex",
            ),
            ("https://soundcloud.com/alex/sets", Scope::Sets, "/alex"),
            (
                "https://soundcloud.com/alex/sets/night",
                Scope::One,
                "/alex/sets/night",
            ),
            ("https://on.soundcloud.com/xyz", Scope::Short, "/xyz"),
        ];
        for (s, sc, path) in samples {
            let (u, k) = public_url(s).unwrap();
            assert_eq!(sc, k);
            assert_eq!(path, u.path());
            assert!(u.query().is_none());
        }
        for s in [
            "http://soundcloud.com/alex",
            "https://soundcloud.com.evil.test/alex",
            "https://localhost/x",
            "https://u@soundcloud.com/alex",
            "https://soundcloud.com:444/alex",
            "https://soundcloud.com/alex/other",
            "https://soundcloud.com/alex/sets/a?secret_token=test",
            "https://soundcloud.com/alex/sets/a/s-secret",
            "https://soundcloud.com/alex/%2f",
        ] {
            assert!(public_url(s).is_err(), "{s}");
        }
    }
    #[test]
    fn follow_only_canonical_metadata_resource() {
        for s in [
            "/playlists/123",
            "https://api.soundcloud.com/users/soundcloud%3Ausers%3A123",
        ] {
            assert!(api_resource(s).is_ok());
        }
        for s in [
            "https://else.example/users/1",
            "//api.soundcloud.com.evil.test/playlists/1",
            "/tracks/1",
            "/users/1/anything",
            "/users/..",
            "/playlists/1?secret_token=s-test",
        ] {
            assert!(api_resource(s).is_err(), "{s}");
        }
    }
    #[test]
    fn deduplicates_source_ids_not_names_and_keeps_selection_off() {
        let mut g = Groups::default();
        for item in [
            json!({"id":1,"title":"Same"}),
            json!({"playlist":{"urn":"soundcloud:playlists:1","title":"Renamed"}}),
            json!({"id":2,"title":"Same"}),
            json!({"id":3,"title":"Hidden","sharing":"private"}),
        ] {
            g.playlist(&item).unwrap();
        }
        assert_eq!(g.rows.len(), 2);
        assert!(g.rows.iter().all(|x| !x.selected));
        assert!(!g.partial);
        g.playlist(&json!({"title":"Broken","urn":"soundcloud:playlists:../x"}))
            .unwrap();
        assert!(g.partial);
    }
}
