//! Select a library before sending any track names to Spotify.
use super::{
    metadata::{self, Song},
    Message,
};
use reqwest::{Client, Url};
use serde_json::Value;
use std::sync::mpsc::Sender;
mod auth;
mod profile;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Service {
    SoundCloud,
    Apple,
    YouTube,
}
impl Service {
    pub fn name(self) -> &'static str {
        match self {
            Self::SoundCloud => "SoundCloud",
            Self::Apple => "Apple Music",
            Self::YouTube => "YouTube Music",
        }
    }
    fn host(self) -> &'static str {
        match self {
            Self::SoundCloud => "api.soundcloud.com",
            Self::Apple => "api.music.apple.com",
            Self::YouTube => "www.googleapis.com",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(super) enum Kind {
    Likes,
    Artists,
    Playlist,
}
#[derive(Clone)]
pub(super) struct Group {
    pub kind: Kind,
    pub name: String,
    pub selected: bool,
    path: String,
}
impl Group {
    pub fn playlist(name: String) -> Self {
        Self {
            kind: Kind::Playlist,
            name,
            selected: true,
            path: String::new(),
        }
    }
    pub fn likes(name: String) -> Self {
        Self {
            kind: Kind::Likes,
            name,
            selected: true,
            path: String::new(),
        }
    }
    fn new(kind: Kind, name: &str, path: &str) -> Self {
        Self {
            kind,
            name: name.chars().take(100).collect(),
            selected: false,
            path: path.into(),
        }
    }
}
pub(super) struct Library {
    pub service: Service,
    access: auth::Access,
    pub groups: Vec<Group>,
    pub partial: bool,
}
const LOAD: &str = "Couldn’t load the library. Check access or sign in again.";
type Result<T> = std::result::Result<T, &'static str>;
fn string<'a>(v: &'a Value, path: &str) -> &'a str {
    v.pointer(path).and_then(Value::as_str).unwrap_or("")
}
fn page_url(service: Service, path: &str) -> Result<Url> {
    let base = Url::parse(&format!("https://{}/", service.host())).map_err(|_| LOAD)?;
    let u = base.join(path).map_err(|_| LOAD)?;
    if u.origin() != base.origin() || !u.username().is_empty() || u.password().is_some() {
        return Err(LOAD);
    }
    Ok(u)
}
impl Library {
    async fn page(&self, c: &Client, u: Url) -> Result<Value> {
        if self.service == Service::SoundCloud && !profile::is_metadata_url(&u) {
            return Err(LOAD);
        }
        let req = c.get(u).header(reqwest::header::ACCEPT, "application/json");
        let req = match self.service {
            Service::YouTube => req.bearer_auth(&self.access.token),
            Service::Apple => req
                .bearer_auth(self.access.developer.as_ref().ok_or(LOAD)?)
                .header("Music-User-Token", &self.access.token),
            Service::SoundCloud => {
                req.header("Authorization", format!("OAuth {}", self.access.token))
            }
        };
        if self.service == Service::SoundCloud {
            return profile::json_body(req.send().await.map_err(|_| LOAD)?).await;
        }
        req.send()
            .await
            .map_err(|_| LOAD)?
            .error_for_status()
            .map_err(|_| LOAD)?
            .json()
            .await
            .map_err(|_| LOAD)
    }
    async fn pages(
        &self,
        c: &Client,
        path: &str,
        mut row: impl FnMut(&Value) -> Result<()>,
    ) -> Result<()> {
        let first = page_url(self.service, path)?;
        let mut next = first.clone();
        let mut seen = std::collections::HashSet::new();
        let mut total = 0usize;
        for _ in 0..2000 {
            if !seen.insert(next.clone()) {
                return Err(LOAD);
            }
            let data = self.page(c, next).await?;
            let items = match self.service {
                Service::Apple => data["data"].as_array(),
                Service::YouTube => data["items"].as_array(),
                Service::SoundCloud => data["collection"].as_array().or_else(|| data.as_array()),
            }
            .ok_or(LOAD)?;
            total = total.saturating_add(items.len());
            if total > metadata::LIMIT {
                return Err("Import exceeded the per-selection safety limit. Select fewer items.");
            }
            for v in items {
                row(v)?;
            }
            next = if self.service == Service::YouTube {
                let Some(token) = data["nextPageToken"].as_str() else {
                    return Ok(());
                };
                let mut u = first.clone();
                u.query_pairs_mut().append_pair("pageToken", token);
                u
            } else {
                let key = if self.service == Service::Apple {
                    "next"
                } else {
                    "next_href"
                };
                let Some(path) = data[key].as_str().filter(|s| !s.is_empty()) else {
                    return Ok(());
                };
                page_url(self.service, path)?
            };
        }
        Err(LOAD)
    }
    pub async fn connect(service: Service, c: &Client, tx: &Sender<Message>) -> Result<Self> {
        let access = auth::authorize(service, c, tx).await?;
        let mut lib = Self {
            service,
            access,
            groups: Vec::new(),
            partial: false,
        };
        let (likes, artists, lists) = match service {
            Service::SoundCloud => (
                "/me/likes/tracks?linked_partitioning=true&limit=100",
                "/me/followings?linked_partitioning=true&limit=100",
                "/me/playlists?linked_partitioning=true&limit=100&show_tracks=false",
            ),
            Service::Apple => (
                "/v1/me/library/songs?limit=100",
                "/v1/me/library/artists?limit=100",
                "/v1/me/library/playlists?limit=100",
            ),
            Service::YouTube => (
                "/youtube/v3/videos?part=snippet&myRating=like&maxResults=50",
                "/youtube/v3/subscriptions?part=snippet&mine=true&maxResults=50",
                "/youtube/v3/playlists?part=snippet&mine=true&maxResults=50",
            ),
        };
        let mut groups = vec![
            Group::new(
                Kind::Likes,
                if service == Service::Apple {
                    "Library songs"
                } else if service == Service::YouTube {
                    "Liked videos"
                } else {
                    "Liked Songs"
                },
                likes,
            ),
            Group::new(
                Kind::Artists,
                if service == Service::Apple {
                    "Library artists"
                } else {
                    "Artist subscriptions"
                },
                artists,
            ),
        ];
        let mut seen = std::collections::HashSet::new();
        let mut add = |v: &Value| {
            let v = v.get("playlist").unwrap_or(v);
            let (title, id) = match service {
                Service::YouTube => (string(v, "/snippet/title"), string(v, "/id").to_owned()),
                Service::Apple => (string(v, "/attributes/name"), string(v, "/id").to_owned()),
                Service::SoundCloud => (
                    string(v, "/title"),
                    v["urn"]
                        .as_str()
                        .map(str::to_owned)
                        .or_else(|| v["id"].as_u64().map(|n| n.to_string()))
                        .unwrap_or_default(),
                ),
            };
            if title.is_empty()
                || id.is_empty()
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b":._-".contains(&c))
                || !seen.insert(id.clone())
            {
                return Ok(());
            }
            let path = match service {
                Service::YouTube => {
                    format!("/youtube/v3/playlistItems?part=snippet&maxResults=50&playlistId={id}")
                }
                Service::Apple => format!("/v1/me/library/playlists/{id}/tracks?limit=100"),
                Service::SoundCloud => {
                    format!("/playlists/{id}/tracks?linked_partitioning=true&limit=100")
                }
            };
            if groups.len() >= metadata::LIMIT {
                return Err("Too many collections in one import. Select a smaller batch.");
            }
            groups.push(Group::new(Kind::Playlist, title, &path));
            Ok(())
        };
        lib.pages(c, lists, &mut add).await?;
        if service == Service::SoundCloud {
            lib.partial = lib
                .pages(
                    c,
                    "/me/likes/playlists?linked_partitioning=true&limit=100",
                    &mut add,
                )
                .await
                .is_err();
        }
        lib.groups = groups;
        Ok(lib)
    }
    pub async fn collect(
        &self,
        c: &Client,
        tx: &Sender<Message>,
    ) -> Result<(Vec<Group>, Vec<(usize, Song)>, bool)> {
        let mut groups = Vec::new();
        let mut entries = Vec::new();
        let mut partial = self.partial;
        let mut failure = None;
        for group in self.groups.iter().filter(|g| g.selected) {
            let index = groups.len();
            let before = entries.len();
            let result = self
                .pages(c, &group.path, |v| {
                    if entries.len() >= metadata::LIMIT {
                        return Err(
                            "Import exceeded the per-selection safety limit. Select fewer items.",
                        );
                    }
                    if let Some(song) = parse(self.service, group.kind, v) {
                        entries.push((index, song));
                    } else {
                        partial = true;
                    }
                    Ok(())
                })
                .await;
            if let Err(e) = result {
                if e == "Import exceeded the per-selection safety limit. Select fewer items." {
                    return Err(e);
                }
                failure = Some(e);
                partial = true;
            }
            if entries.len() != before {
                groups.push(group.clone());
            }
            tx.send(Message::Count(entries.len())).map_err(|_| LOAD)?;
        }
        if entries.is_empty() {
            return Err(failure.unwrap_or(
                "No items found in the selected sections. Check access or select other playlists.",
            ));
        }
        Ok((groups, entries, partial))
    }
}

fn parse(service: Service, kind: Kind, v: &Value) -> Option<Song> {
    let artist = kind == Kind::Artists;
    let mut song = match service {
        Service::SoundCloud => {
            if artist {
                Song::new(string(v, "/username"), "")
            } else {
                metadata::soundcloud(v).songs.into_iter().next()?
            }
        }
        Service::YouTube => {
            let title = string(v, "/snippet/title");
            if matches!(title, "Private video" | "Deleted video") {
                return None;
            }
            if artist {
                Song::new(title, "")
            } else {
                let mut song = Song::split(title);
                if song.artist.is_empty() {
                    let by = if kind == Kind::Playlist {
                        string(v, "/snippet/videoOwnerChannelTitle")
                    } else {
                        string(v, "/snippet/channelTitle")
                    };
                    song = Song::new(title, by);
                }
                song
            }
        }
        Service::Apple => Song::new(
            string(v, "/attributes/name"),
            string(v, "/attributes/artistName"),
        ),
    };
    if artist {
        song.title = song.title.trim_end_matches(" - Topic").to_string();
    }
    (!song.title.is_empty()).then_some(song)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn account_metadata() {
        assert_eq!(
            parse(
                Service::YouTube,
                Kind::Artists,
                &json!({"snippet":{"title":"Test - Topic"}})
            )
            .unwrap()
            .title,
            "Test"
        );
        assert_eq!(
            parse(
                Service::Apple,
                Kind::Playlist,
                &json!({"attributes":{"name":"One","artistName":"Test"}})
            )
            .unwrap()
            .artist,
            "Test"
        );
        assert_eq!(
            parse(
                Service::SoundCloud,
                Kind::Likes,
                &json!({"track":{"title":"Test - One"}})
            )
            .unwrap()
            .label(),
            "Test — One"
        );
        assert!(page_url(Service::Apple, "//example.org").is_err());
        assert!(page_url(Service::Apple, "/v1/me/library/songs?offset=100").is_ok());
    }
}

#[cfg(all(test, feature = "lab"))]
impl Library {
    pub fn fixture() -> Self {
        let mut likes = Group::new(Kind::Likes, "Liked Songs", "");
        likes.selected = true;
        let artists = Group::new(Kind::Artists, "Artist subscriptions", "");
        let mut playlist = Group::playlist("Night Ferry".into());
        playlist.selected = false;
        Self {
            service: Service::SoundCloud,
            access: auth::Access {
                token: String::new(),
                developer: None,
            },
            groups: vec![
                likes,
                artists,
                Group::playlist("Дорога домой".into()),
                playlist,
                Group::playlist("Kitchen radio".into()),
            ],
            partial: false,
        }
    }
}
