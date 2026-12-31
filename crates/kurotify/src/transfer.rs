//! Review an external track list before creating anything on Spotify.
use super::*;
mod account;
mod metadata;
#[cfg(windows)]
mod native_preview;
#[cfg(windows)]
mod tunemymusic_preview;
use account::{Group, Kind, Library, Service};
use metadata::{BatchSource, Song};

#[derive(Clone)]
struct Match {
    group: usize,
    song: Song,
    options: Vec<Track>,
    index: usize,
    checked: bool,
    auto: bool,
}
fn normalized(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn ranked(song: Song, tracks: Vec<Track>) -> Match {
    let title = normalized(&song.title);
    let artist = normalized(&song.artist);
    let score = |t: &Track| {
        let same = normalized(&t.title) == title;
        let by = !artist.is_empty()
            && (normalized(&t.artist_names) == artist
                || t.artists.iter().any(|a| normalized(&a.name) == artist));
        2 * same as u8 + by as u8
    };
    let mut seen = HashSet::new();
    let mut options: Vec<_> = tracks
        .into_iter()
        .filter(|t| t.playable && t.uri.starts_with("spotify:track:") && seen.insert(t.uri.clone()))
        .collect();
    options.sort_by_key(|t| std::cmp::Reverse(score(t)));
    let checked = !title.is_empty() && options.iter().filter(|t| score(t) == 3).count() == 1;
    options.truncate(6);
    Match {
        song,
        options,
        index: 0,
        checked,
        auto: checked,
        group: 0,
    }
}

fn artist_match(song: Song, artists: Vec<Card>) -> Match {
    let mut options: Vec<_> = artists
        .into_iter()
        .filter(|a| a.uri.starts_with("spotify:artist:"))
        .take(6)
        .map(|a| Track {
            uri: a.uri,
            title: a.title,
            playable: true,
            ..Default::default()
        })
        .collect();
    let exact = |t: &Track| normalized(&t.title) == normalized(&song.title);
    options.sort_by_key(|t| !exact(t));
    let checked = !normalized(&song.title).is_empty() && options.iter().filter(|t| exact(t)).count() == 1;
    Match {
        song,
        options,
        index: 0,
        checked,
        auto: checked,
        group: 0,
    }
}

struct Choice {
    source: BatchSource,
    selected: bool,
}

enum Message {
    #[cfg(windows)]
    NativeSources(Vec<BatchSource>, bool),
    SnapshotLoaded(usize, Result<Vec<BatchSource>, &'static str>),
    Sources(Vec<BatchSource>, Option<Arc<Library>>, Option<&'static str>),
    Open(String),
    Connected(Arc<Library>),
    Count(usize),
    Loaded(Vec<Group>, usize, bool),
    Found(Box<Match>),
    Done,
    Failed(&'static str),
    Cancelled,
    Saved(String, usize, usize),
}
#[derive(Default)]
pub struct Transfer {
    url: String,
    name: String,
    rows: Vec<Match>,
    total: usize,
    partial: bool,
    rx: Option<mpsc::Receiver<Message>>,
    task: Option<tokio::task::JoinHandle<()>>,
    saving: bool,
    note: Option<&'static str>,
    playlist: Option<(String, usize, usize)>,
    account_mode: bool,
    library: Option<Arc<Library>>,
    groups: Vec<Group>,
    browsing: bool,
    choices: Vec<Choice>,
    source_note: Option<&'static str>,
    snapshot: Option<SnapshotEditor>,
    #[cfg(windows)]
    native_request: Option<NativeRequest>,
    #[cfg(windows)]
    native_active: Option<NativeActive>,
    #[cfg(windows)]
    tune_active: Option<TuneActive>,
    #[cfg(windows)]
    tune_entered: bool,
    #[cfg(windows)]
    tune_requested: bool,
    #[cfg(windows)]
    tune_bounds: Option<(i32,i32,u32,u32)>,
    #[cfg(windows)]
    tune_notice: Option<String>,
    #[cfg(windows)]
    tune_generation: u64,
    signing_in: bool,
    imported: usize,
}

enum Input {
    Link(String),
    File(Option<PathBuf>),
    Connect(Service),
    Selected(Vec<BatchSource>, Option<Arc<Library>>),
}

async fn review(input: Input, api: ApiClient, tx: mpsc::Sender<Message>) {
    let Some(client) = metadata::client() else {
        let _ = tx.send(Message::Failed("Could not connect"));
        return;
    };
    let (groups, songs, partial) = match input {
        Input::Connect(service) => {
            let result = Library::connect(service, &client, &tx).await;
            let _ = tx.send(match result {
                Ok(lib) => Message::Connected(Arc::new(lib)),
                Err(msg) => Message::Failed(msg),
            });
            return;
        }
        Input::Selected(sources, lib) => {
            let (mut groups, mut songs, mut partial) = (Vec::new(), Vec::new(), false);
            for source in sources {
                if source.songs.is_empty() { continue; }
                let idx = groups.len();
                let name = if source.name.trim().is_empty() { tr("Imported tracks").to_owned() } else { source.name };
                groups.push(if source.liked { Group::likes(name) } else { Group::playlist(name) });
                songs.extend(source.songs.into_iter().map(|s| (idx, s)));
                partial |= source.incomplete;
            }
            if let Some(lib) = lib {
                if lib.groups.iter().any(|g| g.selected) {
                    match lib.collect(&client, &tx).await {
                        Ok((remote, items, incomplete)) => {
                            let offset = groups.len();
                            groups.extend(remote);
                            songs.extend(items.into_iter().map(|(g,s)| (g+offset,s)));
                            partial |= incomplete || lib.partial;
                        }
                        Err(msg) => {
                            let _ = tx.send(Message::Failed(msg));
                            return;
                        }
                    }
                }
            }
            (groups, songs, partial)
        }
        input => {
            #[cfg(windows)]
            let was_link=matches!(&input,Input::Link(_));
            let batch = match input {
                Input::Link(text) => {
                    let text = text.trim();
                    // One explicitly pasted public playlist can expose track labels in its public page.
                    // Profile discovery and link collections always use the official metadata API.
                    let legacy = reqwest::Url::parse(text).ok().is_some_and(|u|
                        u.scheme()=="https" && matches!(u.host_str(), Some("youtube.com" | "www.youtube.com" | "music.youtube.com" | "youtu.be" | "music.apple.com")));
                    let explicit_public_set = metadata::public_set_url(text)
                        .filter(|u| u == text.trim_end_matches('/'));
                    if legacy || (explicit_public_set.is_some() && !cfg!(windows)) {
                        let page = explicit_public_set.as_deref().unwrap_or(text);
                        metadata::link(&client, page).await
                            .map(|l| vec![BatchSource {name:l.name, songs:l.songs, url:None, liked:false, incomplete:l.incomplete}])
                            .ok_or("Couldn't read that source. Open a saved export instead.")
                    } else {
                        metadata::batch_text(text)
                    }
                }
                Input::File(path) => {
                    let file = tokio::task::spawn_blocking(move || {
                        path.or_else(|| native::pick_list().map(PathBuf::from))
                    }).await.ok().flatten();
                    let Some(file) = file else { let _ = tx.send(Message::Cancelled); return; };
                    tokio::task::spawn_blocking(move || metadata::batch_file(&file)).await
                        .unwrap_or(Err("Couldn't read that source. Open a saved export instead."))
                }
                _ => unreachable!(),
            };
            let mut batch = match batch {
                Ok(batch) if !batch.is_empty() => batch,
                Ok(_) => { let _ = tx.send(Message::Failed("No playlists or tracks in this source.")); return; }
                Err(msg) => { let _ = tx.send(Message::Failed(msg)); return; }
            };
            let links: Vec<String> = batch.iter().filter(|s| s.songs.is_empty())
                .filter_map(|s| s.url.clone()).collect();
            #[cfg(windows)]
            if !links.is_empty() && links.iter().all(|u|metadata::profile_url(u).is_some() || capture_browser_target(u).is_some()) {
                let auto=was_link && batch.len()==1 && links.len()==1 && capture_browser_target(&links[0]).is_some();
                let _=tx.send(Message::NativeSources(batch,auto));
                return;
            }
            let (lib, warning) = if links.is_empty() {
                (None, None)
            } else {
                match Library::soundcloud_sources(&links, &client).await {
                    Ok(lib) => {
                        batch.retain(|s| !s.songs.is_empty() || s.url.is_none());
                        (Some(Arc::new(lib)), None)
                    }
                    Err(msg) => (None, Some(msg))
                }
            };
            let _ = tx.send(Message::Sources(batch, lib, warning));
            return;
        }
    };
    if groups.is_empty() || songs.is_empty() {
        let _ = tx.send(Message::Failed("No playlists or tracks in this source."));
        return;
    }
    if tx
        .send(Message::Loaded(groups.clone(), songs.len(), partial))
        .is_err()
    {
        return;
    }
    let pf = Pathfinder::new(api);
    let mut errors = 0;
    let mut any_error = false;
    let mut cache = HashMap::new();
    for (group, mut song) in songs {
        if let Some(id) = &song.video {
            if let Some(s) = metadata::video(&client, id).await {
                song = s;
            }
        }
        let artist = groups[group].kind == Kind::Artists;
        let key = (artist, song.title.clone(), song.artist.clone());
        let mut result = if song.video.is_some() {
            any_error = true;
            ranked(song, Vec::new())
        } else if let Some(m) = cache.get(&key) {
            Match::clone(m)
        } else {
            let query = format!("{} {}", song.artist, song.title);
            let row =
                match tokio::time::timeout(Duration::from_secs(20), load_search(&pf, query.trim()))
                    .await
                {
                    Ok(Ok(data)) => {
                        errors = 0;
                        if artist {
                            artist_match(song, data.artists)
                        } else {
                            ranked(song, data.tracks)
                        }
                    }
                    _ => {
                        errors += 1;
                        any_error = true;
                        ranked(song, Vec::new())
                    }
                };
            cache.insert(key, row.clone());
            tokio::time::sleep(Duration::from_millis(260)).await;
            row
        };
        result.group = group;
        if tx.send(Message::Found(Box::new(result))).is_err() {
            return;
        }
        if errors >= 3 {
            break;
        }
    }
    let _ = tx.send(if any_error {
        Message::Failed("Some searches failed. Check the list before saving.")
    } else {
        Message::Done
    });
}

enum Picker {
    Back,
    Review,
    Snapshot(usize, String, bool, Option<String>),
    #[cfg(windows)]
    BrowserCapture(usize, String, bool),
    #[cfg(windows)]
    OpenCaptureBrowser(String),
    #[cfg(windows)]
    NativeCapture(usize, String, bool),
}
struct SnapshotEditor {
    index: usize,
    url: String,
    liked: bool,
    text: String,
}
fn browser_choices(sources: Vec<BatchSource>) -> Vec<BatchSource> {
    let mut choices = Vec::new();
    for source in sources {
        if source.songs.is_empty() {
            if let Some(url) = source.url.as_deref() {
                if let Some(root) = metadata::profile_url(url) {
                    if root.trim_end_matches('/') == url.trim_end_matches('/') {
                        let root = root.trim_end_matches('/');
                        choices.push(BatchSource { name:"Liked Songs".into(), url:Some(format!("{root}/likes")),
                            liked:true, songs:Vec::new(),incomplete:true });
                        choices.push(BatchSource { name:"Playlists".into(), url:Some(format!("{root}/sets")),
                            liked:false,songs:Vec::new(),incomplete:true });
                        continue;
                    }
                }
            }
        }
        choices.push(source);
    }
    let mut seen=HashSet::new();
    choices.retain(|s| !s.songs.is_empty() || s.url.as_ref().is_none_or(|u|seen.insert(u.clone())));
    choices
}
fn browser_open(ui:&mut Ui, url:&str) {
    ui.ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(url.to_owned()));
}
fn snapshot_target(url:&str) -> bool {
    metadata::profile_url(url).is_some() || metadata::public_set_url(url).is_some()
            || url.strip_suffix("/likes").is_some_and(|u|metadata::profile_url(u).is_some())
}
const BROWSER_CAPTURE_PREFIX: &str = "KUROTIFY_VISIBLE_METADATA_V1\n";
const BROWSER_CAPTURE_ERROR: &str = "Capture a public list using the Kurotify browser extension first.";
const BROWSER_SCOPE_ERROR: &str = "This browser capture is from a different public collection.";
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct BrowserCapture {
    source_url: String,
    tracks: Vec<BrowserTrack>,
    playlists: Vec<BrowserPlaylist>,
}
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct BrowserTrack {
    artist: String,
    title: String,
}
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct BrowserPlaylist {
    name: String,
    url: String,
}
fn browser_capture_sources(raw: &str, expected: &str, liked: bool) -> Result<Vec<BatchSource>, &'static str> {
    if raw.len()>10*1024*1024 {return Err("Input exceeds the local 10 MiB or 50,000-item safety limit. Split the input; nothing was submitted.");}
    let raw=raw.strip_prefix(BROWSER_CAPTURE_PREFIX).ok_or(BROWSER_CAPTURE_ERROR)?;
    let data:BrowserCapture=serde_json::from_str(raw).map_err(|_|BROWSER_CAPTURE_ERROR)?;
    let canonical = |s:&str| -> Option<String> {
        if s.trim()!=s || s.contains(['\r','\n']) {return None;}
        let groups=metadata::batch_text(s).ok()?;
        if groups.len()!=1 || !groups[0].songs.is_empty() {return None;}
        groups[0].url.clone()
    };
    let url=canonical(expected).ok_or(BROWSER_SCOPE_ERROR)?;
    // The extension sends the observed address, not a user-entered label.
    // Require the exact canonical scope and reject all other paths.
    if data.source_url!=url || canonical(&data.source_url).as_deref()!=Some(url.as_str()) ||
       liked!=url.ends_with("/likes") ||
       (!liked && !url.ends_with("/sets") && metadata::public_set_url(&url).is_none()) {
        return Err(BROWSER_SCOPE_ERROR);
    }
    let count=data.tracks.len()+data.playlists.len();
    if count==0 || count>50000 {return Err(BROWSER_CAPTURE_ERROR);}
    let label=|s:&str| !s.trim().is_empty() && s.len()<=4000 && !s.chars().any(char::is_control);
    if url.ends_with("/sets") {
        if !data.tracks.is_empty() || data.playlists.iter().any(|p|!label(&p.name)||!label(&p.url)) {
            return Err(BROWSER_CAPTURE_ERROR);
        }
        // Reuse strict same-account playlist URL validation (no arbitrary external URLs).
        let urls=data.playlists.iter().map(|p|p.url.as_str()).collect::<Vec<_>>().join("\n");
        let mut groups=metadata::profile_snapshot_text(&urls,&url,false)?;
        for group in &mut groups {
            if let Some(playlist)=data.playlists.iter().find(|p|Some(p.url.as_str())==group.url.as_deref()) {
                group.name=playlist.name.trim().chars().take(100).collect();
            }
        }
        return Ok(groups);
    }
    if !data.playlists.is_empty() || data.tracks.iter().any(|r|!label(&r.artist)||!label(&r.title)) {
        return Err(BROWSER_CAPTURE_ERROR);
    }
    let quote=|s:&str|format!("\"{}\"",s.replace('"',"\"\""));
    let mut csv=String::from("artist,title\n");
    for track in data.tracks {
        csv.push_str(&quote(&track.artist));csv.push(',');csv.push_str(&quote(&track.title));csv.push('\n');
    }
    let sources=metadata::profile_snapshot_text(&csv,&url,liked)?;
    if sources.iter().map(|s|s.songs.len()).sum::<usize>()!=count {return Err(BROWSER_CAPTURE_ERROR);}
    Ok(sources)
}
#[cfg(windows)]
struct NativeRequest { index: usize, url: String, liked: bool }
#[cfg(windows)]
struct TuneActive {
    view: tunemymusic_preview::TuneMyMusicPreview,
    bounds: (i32,i32,u32,u32),
    visible: bool,
}
#[cfg(windows)]
struct NativeActive {
    request: NativeRequest,
    view: native_preview::NativePreview,
    bounds: (i32,i32,u32,u32),
}
#[cfg(windows)]
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeEnvelope {
    source_url:String,
    kind:Option<String>,
    tracks:Vec<BrowserTrack>,
    playlists:Vec<BrowserPlaylist>,
    complete:bool,
}
#[cfg(windows)]
fn native_capture_sources(raw:&str,expected:&str,liked:bool)->Result<Vec<BatchSource>,&'static str> {
    if raw.len()>10*1024*1024 {
        return Err("Input exceeds the local 10 MiB or 50,000-item safety limit. Split the input; nothing was submitted.");
    }
    let mut data:NativeEnvelope=serde_json::from_str(raw).map_err(|_|"Couldn't read the embedded browser result.")?;
    let url=capture_browser_target(expected).ok_or(BROWSER_SCOPE_ERROR)?;
    let expected_kind=if liked {"likes"} else if url.ends_with("/sets") {"sets"} else {"playlist"};
    if data.source_url!=url || liked!=url.ends_with("/likes") || data.kind.as_deref().is_some_and(|kind|kind!=expected_kind) {
        return Err(BROWSER_SCOPE_ERROR);
    }
    let total=data.tracks.len().checked_add(data.playlists.len()).ok_or("Couldn't read the embedded browser result.")?;
    if total>50000 {return Err("Input exceeds the local 10 MiB or 50,000-item safety limit. Split the input; nothing was submitted.");}
    if total==0 {
        return if data.complete {Ok(Vec::new())} else {Err("No rendered items found. Retry or skip this section.")};
    }
    // On the likes page, visible public playlists are separate collections, not songs.
    let liked_sets=if liked {std::mem::take(&mut data.playlists)} else {Vec::new()};
    let mut groups=if data.tracks.is_empty() && data.playlists.is_empty() {Vec::new()} else {
        let payload=serde_json::to_string(&BrowserCapture{
            source_url:data.source_url,tracks:data.tracks,playlists:data.playlists
        }).map_err(|_|"Couldn't read the embedded browser result.")?;
        browser_capture_sources(&format!("{BROWSER_CAPTURE_PREFIX}{payload}"),&url,liked)?
    };
    if data.complete {
        for group in &mut groups {
            if !group.songs.is_empty() {group.incomplete=false;}
        }
    }
    let mut urls=HashSet::new();
    for p in liked_sets {
        let set=metadata::public_set_url(&p.url).filter(|u|u==&p.url).ok_or(BROWSER_SCOPE_ERROR)?;
        if p.name.trim().is_empty() || p.name.len()>4000 || p.name.chars().any(char::is_control) {
            return Err("Couldn't read the embedded browser result.");
        }
        if urls.insert(set.clone()) {
            groups.push(BatchSource{name:p.name.trim().chars().take(100).collect(),url:Some(set),liked:false,songs:Vec::new(),incomplete:true});
        }
    }
    Ok(groups)
}
#[cfg(windows)]
fn webview_rect(r:Rect, ppp:f32)->(i32,i32,u32,u32) {
    let s=ppp.max(0.1);
    ((r.left()*s).round() as i32,(r.top()*s).round() as i32,
     (r.width()*s).round().max(1.) as u32,(r.height()*s).round().max(1.) as u32)
}
#[cfg(windows)]
fn wry_rect(bounds:(i32,i32,u32,u32))->wry::Rect {
    let (x,y,w,h)=bounds;
    wry::Rect{position:wry::dpi::PhysicalPosition::new(x,y).into(),size:wry::dpi::PhysicalSize::new(w,h).into()}
}
#[cfg(windows)]
const TUNE_PRIVATE_HOME:&str="https://www.tunemymusic.com/";
#[cfg(windows)]
fn private_transfer_edge()->Option<&'static PathBuf>{
    static EDGE:std::sync::OnceLock<Option<PathBuf>>=std::sync::OnceLock::new();
    EDGE.get_or_init(||["ProgramFiles(x86)","ProgramFiles"].into_iter()
        .filter_map(std::env::var_os).map(PathBuf::from)
        .map(|p|p.join("Microsoft").join("Edge").join("Application").join("msedge.exe"))
        .find(|p|p.is_file())).as_ref()
}
#[cfg(windows)]
fn tune_private_profile()->std::io::Result<PathBuf>{
    use std::io::{Error,ErrorKind,Write};
    const MARK:&[u8]=b"Kurotify isolated external TuneMyMusic InPrivate profile v1\n";
    const DIR:&str="tunemymusic-external-edge";
    let base=user_data::data_dir();
    std::fs::create_dir_all(&base)?;
    let profile=base.join(DIR);
    let marker=profile.join("kurotify-private-browser-profile");
    match std::fs::create_dir(&profile){
        Ok(())=>{
            let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(&marker)?;
            f.write_all(MARK)?;
        }
        Err(e) if e.kind()==ErrorKind::AlreadyExists=>{},
        Err(e)=>return Err(e),
    }
    let resolved=profile.canonicalize()?;
    let m=std::fs::symlink_metadata(&marker)?;
    if resolved.parent()!=Some(base.canonicalize()?.as_path()) ||
        resolved.file_name()!=Some(std::ffi::OsStr::new(DIR)) ||
        m.file_type().is_symlink() || !m.is_file() ||
        m.len()!=MARK.len() as u64 || std::fs::read(&marker)?!=MARK {
        return Err(Error::new(ErrorKind::PermissionDenied,"External private browser profile is not owned by Kurotify"));
    }
    // Reuse the dedicated profile rather than accumulating directories. Edge
    // handles InPrivate data on close; never delete a potentially active browser.
    Ok(profile)
}
#[cfg(windows)]
fn tune_private_args(profile:&std::path::Path)->Vec<std::ffi::OsString>{
    let mut dir=std::ffi::OsString::from("--user-data-dir=");
    dir.push(profile.as_os_str());
    let mut args=vec![dir];
    args.extend(["--inprivate","--new-window","--no-first-run","--no-default-browser-check",
        "--disable-sync","--disable-extensions","--disk-cache-size=33554432",
        "--autoplay-policy=user-gesture-required",TUNE_PRIVATE_HOME].into_iter().map(std::ffi::OsString::from));
    args
}
#[cfg(windows)]
fn open_tune_private_browser()->Result<(),&'static str>{
    let edge=private_transfer_edge().ok_or("Microsoft Edge was not found.")?;
    let profile=tune_private_profile().map_err(|_|"Could not prepare the separate private browser profile.")?;
    // Fixed homepage only. No current OAuth URL, cookies or session details are passed.
    std::process::Command::new(edge).args(tune_private_args(&profile)).spawn()
        .map_err(|_|"Could not open TuneMyMusic in the private browser.")?;
    Ok(())
}
#[cfg(windows)]
struct CaptureBrowserBundle {
    edge: PathBuf,
    extension: PathBuf,
}
#[cfg(windows)]
fn capture_browser_bundle() -> Option<&'static CaptureBrowserBundle> {
    static BUNDLE: std::sync::OnceLock<Option<CaptureBrowserBundle>>=std::sync::OnceLock::new();
    BUNDLE.get_or_init(|| {
        let edge=["ProgramFiles(x86)","ProgramFiles"].into_iter()
            .filter_map(std::env::var_os).map(PathBuf::from)
            .map(|p|p.join("Microsoft").join("Edge").join("Application").join("msedge.exe"))
            .find(|p|p.is_file())?;
        let exe=std::env::current_exe().ok()?;
        let extension=exe.parent()?.join("Kurotify-Visible-Import-extension");
        for name in ["manifest.json","capture.js","popup.html","popup.js","popup.css"] {
            if !extension.join(name).is_file() {return None;}
        }
        let manifest=extension.join("manifest.json");
        if std::fs::metadata(&manifest).ok()?.len()>64*1024 {return None;}
        let data:serde_json::Value=serde_json::from_slice(&std::fs::read(manifest).ok()?).ok()?;
        let permissions=data.get("permissions")?.as_array()?;
        if data["manifest_version"].as_u64()!=Some(3) ||
            data["name"].as_str()!=Some("Kurotify: Public List Capture (Test)") ||
            permissions.len()!=3 || !["activeTab","scripting","clipboardWrite"].into_iter().all(|p|permissions.iter().any(|v|v.as_str()==Some(p))) ||
            ["host_permissions","optional_permissions","optional_host_permissions","content_scripts","background"].into_iter().any(|k|data.get(k).is_some()) {
            return None;
        }
        Some(CaptureBrowserBundle{edge,extension})
    }).as_ref()
}
#[cfg(windows)]
fn capture_browser_target(url:&str) -> Option<String> {
    if url.trim()!=url || url.contains(['\r','\n']) {return None;}
    let groups=metadata::batch_text(url).ok()?;
    if groups.len()!=1 || !groups[0].songs.is_empty() {return None;}
    let normalized=groups[0].url.as_deref()?;
    if normalized!=url {return None;}
    if !normalized.ends_with("/likes") && !normalized.ends_with("/sets") && metadata::public_set_url(normalized).is_none() {return None;}
    Some(normalized.to_owned())
}
#[cfg(windows)]
fn capture_profile() -> std::io::Result<PathBuf> {
    use std::io::{Error,ErrorKind,Write};
    const MARK:&[u8]=b"Kurotify public metadata browser profile v1\n";
    let base=user_data::data_dir();
    std::fs::create_dir_all(&base)?;
    let dir=base.join("browser-import-edge");
    let mark=dir.join("kurotify-metadata-profile");
    match std::fs::create_dir(&dir) {
        Ok(())=>{
            let mut file=std::fs::OpenOptions::new().create_new(true).write(true).open(&mark)?;
            file.write_all(MARK)?;
        }
        Err(e) if e.kind()==ErrorKind::AlreadyExists=>{},
        Err(e)=>return Err(e),
    }
    // Reuse only our dedicated profile, and never remove a profile or touch normal Edge data.
    let canonical=dir.canonicalize()?;
    let metadata=std::fs::symlink_metadata(&mark)?;
    if canonical.parent()!=Some(base.canonicalize()?.as_path()) ||
        metadata.file_type().is_symlink() || !metadata.is_file() ||
        metadata.len()!=MARK.len() as u64 || std::fs::read(&mark)?!=MARK {
        return Err(Error::new(ErrorKind::PermissionDenied,"Browser import profile is not owned by Kurotify"));
    }
    Ok(dir)
}
#[cfg(windows)]
fn open_capture_browser(url:&str) -> Result<(),&'static str> {
    let url=capture_browser_target(url).ok_or("This browser capture is from a different public collection.")?;
    let bundle=capture_browser_bundle().ok_or("The bundled browser importer or Edge is not available.")?;
    let profile=capture_profile().map_err(|_|"Could not prepare the isolated import browser profile.")?;
    let arg=|prefix:&str,path:&std::path::Path| {
        let mut value=std::ffi::OsString::from(prefix);
        value.push(path.as_os_str());value
    };
    std::process::Command::new(&bundle.edge)
        .arg(arg("--user-data-dir=",&profile))
        .arg(arg("--load-extension=",&bundle.extension))
        .arg(arg("--disable-extensions-except=",&bundle.extension))
        .args(["--no-first-run","--no-default-browser-check","--disable-sync","--disable-default-apps",
            "--disable-background-networking","--disk-cache-size=33554432","--autoplay-policy=user-gesture-required",
            "--new-window"])
        .arg(url)
        .spawn().map_err(|_|"Could not open the isolated import browser.")?;
    Ok(())
}
impl SnapshotEditor {
    fn render(&mut self,ui:&mut Ui,editing:&mut bool) -> Option<Picker> {
        let w=ui.available_width();
        section_title(ui,if self.liked {tr("Liked Songs")} else {tr("Read a public collection")});
        ui.space(6.);
        note(ui,&self.url);
        ui.space(8.);
        #[cfg(windows)]
        {
            if capture_browser_target(&self.url).is_some() {
                note(ui,tr("Kurotify can automatically scan the public list in its embedded browser. No sign-in, extension or clipboard is needed."));
                let a=row(ui,39.);
                if pill(ui,"snapshot-native-capture",sub(a,0.,0.,w.min(340.),36.),tr("Scan in Kurotify"),Some(Icon::Search),true) {
                    return Some(Picker::NativeCapture(self.index,self.url.clone(),self.liked));
                }
                ui.space(10.);
                note(ui,tr("Other import options"));
                ui.space(5.);
            }
            if capture_browser_bundle().is_some() {
                note(ui,tr("Open a separate browser with the importer already loaded. Do not sign in or play audio; only displayed public track names are needed."));
                ui.space(7.);
                let a=row(ui,39.);
                if pill(ui,"open-capture-browser",sub(a,0.,0.,w.min(340.),36.),tr("Open browser for import"),Some(Icon::User),false) {
                    return Some(Picker::OpenCaptureBrowser(self.url.clone()));
                }
                ui.space(9.);
                note(ui,tr("In Edge, click the Extensions icon, pin Kurotify Public List Capture once if needed, and click Scan page."));
                ui.space(5.);
            } else {
                note(ui,tr("In the public browser tab, run Kurotify Public List Capture and scan the page. Then import the captured names here."));
            }
            ui.space(8.);
            let a=row(ui,39.);
            if pill(ui,"snapshot-browser-capture",sub(a,0.,0.,w.min(300.),36.),tr("Import browser capture"),Some(Icon::Search),true) {
                return Some(Picker::BrowserCapture(self.index,self.url.clone(),self.liked));
            }
            ui.space(12.);
        }
        note(ui,tr("Open the public page, scroll until all desired items are visible, then save the complete web page (Ctrl+S) or copy the list yourself. Nothing is read from your browser session."));
        ui.space(10.);
        let a=row(ui,39.);let bw=(w*0.49).min(240.);
        if pill(ui,"snapshot-open-page",sub(a,0.,0.,bw,36.),tr("Open public page"),Some(Icon::User),true) {
            browser_open(ui,&self.url);
        }
        if pill(ui,"snapshot-open-file",sub(a,w-bw,0.,bw,36.),tr("Open saved page"),Some(Icon::Folder),false) {
            return Some(Picker::Snapshot(self.index,self.url.clone(),self.liked,None));
        }
        ui.space(12.);
        let sets=!self.liked && metadata::public_set_url(&self.url).is_none();
        note(ui,if sets {tr("Or paste public links to this profile’s playlists, one per line.")}
            else {tr("Or paste artist — track, one song per line. Do not paste browser data or access tokens.")});
        ui.space(6.);
        let a=row(ui,190.);
        *editing |= ui.in_rect("snapshot-text",a,|ui| ui.add(TextEdit::new(&mut self.text)
            .rows(8).width(w).hint(if sets {"https://soundcloud.com/user/sets/..."} else {tr("Artist — track")})).focused);
        ui.space(6.);
        let a=row(ui,39.);
        if pill(ui,"snapshot-read-text",sub(a,w-bw,0.,bw,36.),tr("Review loaded list"),Some(Icon::Search),!self.text.trim().is_empty())
            && !self.text.trim().is_empty() {
                return Some(Picker::Snapshot(self.index,self.url.clone(),self.liked,Some(self.text.clone())));
        }
        None
    }
}

fn stage_strip(ui: &mut Ui, current: usize) {
    let w = ui.available_width();
    let a = row(ui, 39.);
    ui.painter().fill(a, 13., Color::white(0.035));
    ui.painter().stroke(a, 13., 1., Color::white(0.085));
    let width = w / 3.;
    for (i, title) in ["Source", "Collections", "Matches"].iter().enumerate() {
        let tile = sub(a, width * i as f32 + 3., 3., (width-6.).max(1.), 33.);
        if i == current {
            ui.painter().fill(tile, 10., accent_color().alpha(0.14));
            ui.painter().stroke(tile, 10., 1., accent_color().alpha(0.35));
        }
        text(ui, sub(tile,8.,0.,(tile.width()-12.).max(1.),tile.height()),
            &format!("{:02}  {}",i+1,tr(title)), 13.,Weight::Medium,
            if i==current {text_color()} else {muted_color()});
    }
}

impl Transfer {
    fn picker(&mut self, ui: &mut Ui, editing: &mut bool) -> Option<Picker> {
        let w = ui.available_width();
        if let Some(editor)=self.snapshot.as_mut() {
            if let Some(msg)=self.note {note(ui,tr(msg));ui.space(4.);}
            if action(ui,tr("Back to collections"),Icon::Undo,false) {self.snapshot=None;self.note=None;return None;}
            return editor.render(ui,editing);
        }
        section_title(ui,tr("Choose what to import"));
        ui.space(5.);
        note(ui,tr("Each playlist stays separate. Liked songs go to your Spotify Liked Songs. Nothing is saved yet."));
        if let Some(lib) = self.library.as_ref() {
            if lib.service==Service::YouTube { note(ui,tr("YouTube includes regular videos and channel subscriptions. Check each match.")); }
            if lib.service==Service::Apple { note(ui,tr("Library artists may include artists you don't follow. Library songs go to Liked Songs.")); }
            if lib.partial {note(ui,tr("Some playlists could not be loaded."));}
        }
        for warning in [self.source_note,self.note].into_iter().flatten() {ui.space(4.);note(ui,tr(warning));}
        if self.choices.iter().any(|c|c.source.songs.is_empty()&&c.source.url.is_some()) {
            ui.space(6.);
            #[cfg(windows)]
            note(ui,tr("Scan each public section directly in Kurotify. Check the captured list before any Spotify changes."));
            #[cfg(not(windows))]
            note(ui,tr("Continue without app credentials: open a public section, capture the visible items, then load the list here."));
        }
        ui.space(10.);
        let lib = self.library.as_mut().and_then(Arc::get_mut);
        let avail_local = self.choices.iter().filter(|s| !s.source.songs.is_empty()).count();
        let count = self.choices.iter().filter(|s| s.selected && !s.source.songs.is_empty()).count() +
            lib.as_ref().map_or(0,|l| l.groups.iter().filter(|g| g.selected).count());
        let all_sources = avail_local + lib.as_ref().map_or(0,|l| l.groups.len());
        let entire = count>0 && count==all_sources;
        let a=row(ui,39.); let bw=(w*0.48).min(215.);
        let toggle = pill(ui,"transfer-all",sub(a,0.,0.,bw,36.),
            if entire {tr("Deselect all")} else {tr("Select all")},None,false);
        let label = format!("{} · {}",tr("Review matches"),count);
        if pill(ui,"transfer-review",sub(a,w-bw,0.,bw,36.),&label,Some(Icon::Search),count>0) && count>0 {
            return Some(Picker::Review);
        }
        ui.space(8.);
        let mut snapshot = None;
        let mut remove = None;
        for (i, choice) in self.choices.iter_mut().enumerate() {
            let s=&choice.source;
            let name=if s.liked {tr("Liked Songs")} else if s.name.is_empty() {tr("Imported tracks")} else if s.name=="Playlists" && s.songs.is_empty() {tr("Playlists")} else {&s.name};
            let size=s.songs.len();
            let caption=if size==0 {
                format!("{name}  ·  {}",tr("No track metadata"))
            } else {
                format!("{name}  ·  {size}{}", if s.incomplete {tr(" (partial list)")} else {""})
            };
            let slot=library::setting_row(ui,&caption,if size>0 {52.} else {110.});
            if size>0 {
                if toggle { choice.selected=!entire; }
                if library::toggle_in(ui,slot,&format!("{} {i}",name),choice.selected) {
                    choice.selected=!choice.selected;
                }
            } else if let Some(url)=s.url.as_deref() {
                if snapshot_target(url) {
                    let native=cfg!(windows) && {
                        #[cfg(windows)] {capture_browser_target(url).is_some()}
                        #[cfg(not(windows))] {false}
                    };
                    #[cfg(windows)]
                    if native && pill(ui,("native-scan",i),slot,tr("Scan list"),None,true) {
                        return Some(Picker::NativeCapture(i,url.to_owned(),s.liked));
                    }
                    if !native && pill(ui,("snapshot",i),slot,tr("Load list"),None,false) {
                        snapshot=Some(SnapshotEditor {index:i,url:url.to_owned(),liked:s.liked,text:String::new()});
                    }
                    let a=row(ui,33.);
                    let bw=(w*0.49).min(220.);
                    if native {
                        if pill(ui,("manual-snapshot",i),sub(a,0.,0.,bw,31.),tr("Other import options"),None,false) {
                            snapshot=Some(SnapshotEditor {index:i,url:url.to_owned(),liked:s.liked,text:String::new()});
                        }
                    } else if pill(ui,("open-soundcloud",i),sub(a,0.,0.,bw,31.),tr("Open public page"),None,false) {browser_open(ui,url);}
                    if pill(ui,("ignore-soundcloud",i),sub(a,w-bw,0.,bw,31.),tr("Skip section"),None,false) {remove=Some(i);}
                } else {
                    let a=row(ui,33.);
                    if pill(ui,("open-soundcloud",i),sub(a,0.,0.,w.min(225.),31.),tr("Open public page"),None,false) {browser_open(ui,url);}
                    note(ui,tr("For short links, copy the full public URL from your browser and add it as a source."));
                }
            }
            ui.space(5.);
        }
        if let Some(index)=remove {self.choices.remove(index);}
        if let Some(snapshot)=snapshot {self.snapshot=Some(snapshot); self.note=None;}
        if let Some(lib)=lib {
            for (i,g) in lib.groups.iter_mut().enumerate() {
                if toggle {g.selected=!entire;}
                let name=if g.kind==Kind::Playlist {&g.name} else {tr(&g.name)};
                let slot=library::setting_row(ui,name,52.);
                if library::toggle_in(ui,slot,&format!("{name} remote {i}"),g.selected) {g.selected=!g.selected;}
                ui.space(5.);
            }
        }
        ui.space(8.);
        if action(ui,tr("Choose another source"),Icon::Undo,false) {return Some(Picker::Back);}
        None
    }
    fn start(&mut self, input: Input, api: ApiClient) {
        if self.rx.is_some() {
            return;
        }
        #[cfg(windows)]
        self.cancel_native();
        self.signing_in = matches!(input, Input::Connect(_));
        if !matches!(input, Input::Selected(_, _)) {
            self.choices.clear();
            self.library = None;
            self.source_note = None;
            self.snapshot = None;
        }
        self.browsing = false;
        self.imported = 0;
        self.rows.clear();
        self.groups.clear();
        self.playlist = None;
        self.partial = false;
        self.total = 0;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.note = None;
        self.task = Some(tokio::spawn(review(input, api, tx)));
    }
    fn read_snapshot(&mut self,index:usize,url:String,liked:bool,input:Option<String>) {
        if self.rx.is_some() {return;}
        let (tx,rx)=mpsc::channel();
        self.rx=Some(rx);
        self.note=None;
        self.total=0;
        self.signing_in=false;
        self.imported=0;
        self.task=Some(tokio::spawn(async move {
            let result=tokio::task::spawn_blocking(move||{
                if let Some(input)=input {
                    Some(metadata::profile_snapshot_text(&input,&url,liked))
                } else {
                    let file=native::pick_list().map(PathBuf::from)?;
                    Some(metadata::profile_snapshot_file(&file,&url,liked))
                }
            }).await;
            let _=tx.send(match result {
                Ok(Some(res))=>Message::SnapshotLoaded(index,res),
                Ok(None)=>Message::Cancelled,
                Err(_)=>Message::SnapshotLoaded(index,Err("Couldn't read that source. Open a saved export instead.")),
            });
        }));
    }
    #[cfg(windows)]
    fn read_browser_capture(&mut self,index:usize,url:String,liked:bool) {
        if self.rx.is_some() {return;}
        let (tx,rx)=mpsc::channel();
        self.rx=Some(rx);self.note=None;self.total=0;self.signing_in=false;self.imported=0;
        // Clipboard is read once, only as a direct result of the user's import button.
        self.task=Some(tokio::spawn(async move {
            let result=tokio::task::spawn_blocking(move||{
                let mut clipboard=arboard::Clipboard::new().map_err(|_|BROWSER_CAPTURE_ERROR)?;
                let text=clipboard.get_text().map_err(|_|BROWSER_CAPTURE_ERROR)?;
                browser_capture_sources(&text,&url,liked)
            }).await;
            let _=tx.send(Message::SnapshotLoaded(index,result.unwrap_or(Err(BROWSER_CAPTURE_ERROR))));
        }));
    }
    #[cfg(windows)]
    pub(super) fn close_tunemymusic(&mut self, reset_tab:bool) {
        // Drop child before releasing its host HWND. A new open always creates a fresh session.
        self.tune_active=None;
        self.tune_requested=false;
        self.tune_bounds=None;
        self.tune_notice=None;
        if reset_tab {self.tune_entered=false;}
    }
    #[cfg(all(feature="lab",windows))]
    pub(crate) fn lab_tunemymusic_state(&self)->Option<(bool,u64)> {
        self.tune_active.as_ref().map(|a|(a.view.homepage_loaded(),self.tune_generation))
    }
    #[cfg(windows)]
    pub(super) fn cancel_native(&mut self) {
        self.native_request=None;
        self.native_active=None;
    }
    #[cfg(windows)]
    fn apply_native_result(&mut self,index:usize,result:Result<Vec<BatchSource>,&'static str>) {
        match result {
            Ok(sources) if index<self.choices.len() => {
                let empty=sources.is_empty();
                self.choices.splice(index..index+1,sources.into_iter().map(|source|Choice {selected:!source.songs.is_empty(),source}));
                self.snapshot=None;
                self.note=empty.then_some("No public items in this section.");
                self.source_note=if self.choices.iter().any(|c|c.source.songs.is_empty()) {
                    Some("Scan or skip the remaining public sections.")
                } else {None};
            }
            Ok(_) => self.note=Some("Couldn't read the embedded browser result."),
            Err(msg)=>self.note=Some(msg),
        }
        self.browsing=true;
    }
    #[cfg(all(feature="lab",windows))]
    pub(crate) fn lab_seed_native_preview(&mut self,url:&str)->Result<(),&'static str> {
        if std::env::var_os("KUROTIFY_FIXTURE").is_none() || std::env::var("KUROTIFY_NATIVE_PROFILE_SMOKE_URL").ok().as_deref()!=Some(url) {
            return Err("Native preview smoke is available only for an explicit fixture target.");
        }
        let url=capture_browser_target(url).filter(|u|u.ends_with("/likes")).ok_or(BROWSER_SCOPE_ERROR)?;
        *self=Self::default();
        self.choices=vec![Choice{selected:false,source:BatchSource{name:"Liked Songs".into(),url:Some(url.clone()),liked:true,songs:Vec::new(),incomplete:true}}];
        self.browsing=true;
        self.native_request=Some(NativeRequest{index:0,url,liked:true});
        Ok(())
    }
    #[cfg(all(feature="lab",windows))]
    pub(crate) fn lab_native_preview_status(&self)->Option<Result<Vec<(String,String)>,&'static str>> {
        if self.native_request.is_some() || self.native_active.is_some() {return None;}
        if let Some(msg)=self.note {return Some(Err(msg));}
        let songs=self.choices.iter().filter(|c|c.source.liked).flat_map(|c|c.source.songs.iter())
            .map(|s|(s.artist.clone(),s.title.clone())).collect::<Vec<_>>();
        if songs.is_empty() {Some(Err("No captured tracks."))} else {Some(Ok(songs))}
    }
    fn selected_rows(&self) -> impl Iterator<Item = (usize, &str)> {
        let mut likes = HashSet::new();
        self.rows.iter().filter_map(move |row| {
            if !row.checked { return None; }
            let group = self.groups.get(row.group).filter(|g| g.selected)?;
            let uri = row.options.get(row.index)?.uri.as_str();
            if group.kind == Kind::Likes && !likes.insert(uri) { return None; }
            Some((row.group, uri))
        })
    }

    fn selected(&self) -> Vec<Vec<String>> {
        let mut batches = vec![Vec::new(); self.groups.len()];
        for (idx, uri) in self.selected_rows() { batches[idx].push(uri.to_owned()); }
        batches
    }

    fn create(&mut self, api: ApiClient, user: String) {
        if user.trim().is_empty() { self.note = Some("Sign in to Spotify before saving."); return; }
        let batches = self.selected();
        let mut groups = self.groups.clone();
        if groups.len() == 1 && groups[0].kind == Kind::Playlist {
            groups[0].name = self.name.trim().chars().take(100).collect();
        }
        let total = batches.iter().map(Vec::len).sum::<usize>();
        if total == 0 || self.rx.is_some() || self.playlist.is_some() {
            return;
        }
        self.saving = true;
        self.note = None;
        self.imported = 0;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.task = Some(tokio::spawn(async move {
            let mut saved = 0;
            let mut open = String::new();
            'all: for (group, items) in groups.into_iter().zip(batches) {
                if items.is_empty() {
                    continue;
                }
                let uri = match group.kind {
                    Kind::Playlist => match actions::create_playlist(
                        &api,
                        &user,
                        &group.name,
                        actions::RootlistPosition::Top,
                    )
                    .await
                    {
                        Ok(uri) => uri,
                        Err(_) => break,
                    },
                    Kind::Likes => LIKED.into(),
                    Kind::Artists => String::new(),
                };
                if !uri.is_empty() {
                    open = uri.clone();
                }
                for chunk in items.chunks(50) {
                    let answer = match group.kind {
                        Kind::Playlist => {
                            actions::add_to_playlist(
                                &api,
                                &uri,
                                chunk,
                                actions::PlaylistPosition::Bottom,
                                None,
                            )
                            .await
                        }
                        Kind::Likes => actions::like_tracks(&api, chunk).await,
                        Kind::Artists => actions::add_to_library(&api, chunk, None).await,
                    };
                    if answer.is_err() {
                        break 'all;
                    }
                    saved += chunk.len();
                    let _ = tx.send(Message::Count(saved));
                }
            }
            let _ = tx.send(Message::Saved(open, saved, total));
        }));
    }
    fn stop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.rx = None;
        self.saving = false;
    }
}

#[cfg(windows)]
impl Desk {
    /// Host the official website only in the visible import-tab body.
    pub(super) fn transfer_tunemymusic_view(&mut self,ctx:&mut Context,window:Option<&Window>,allow:bool) {
        let t=&mut self.transfer;
        if !allow || self.route!=Route::Files || self.v.files_tab!=2 || window.is_none() {
            t.close_tunemymusic(true);
            return;
        }
        let Some(parent)=window else {return;};
        let area=t.tune_bounds.take();
        let covered=self.v.kuro_modal.is_some() || self.v.artist_modal.is_some() || self.v.feed.is_some();
        if covered || area.is_none() {
            if let Some(active)=t.tune_active.as_mut() {
                if active.visible {let _=active.view.set_visible(false);active.visible=false;}
            }
            return;
        }
        let bounds=area.unwrap();
        if t.tune_requested && t.tune_active.is_none() {
            t.tune_requested=false;
            let private_dir=user_data::data_dir().join("tunemymusic-private-webview");
            let wake=ctx.waker().map(|w|Arc::new(move||w.wake()) as Arc<dyn Fn()+Send+Sync>);
            match tunemymusic_preview::TuneMyMusicPreview::start(parent,wry_rect(bounds),&private_dir,wake) {
                Ok(view)=>{
                    t.tune_generation=t.tune_generation.wrapping_add(1);
                    t.tune_active=Some(TuneActive{view,bounds,visible:true});
                    t.tune_notice=None;
                }
                Err(_)=>{t.tune_notice=Some(tr("Could not start the private TuneMyMusic browser. Check WebView2 and try again.").to_owned());}
            }
            ctx.request_repaint();
        }
        if let Some(active)=t.tune_active.as_mut() {
            if active.bounds!=bounds {
                if active.view.set_bounds(wry_rect(bounds)).is_err() {
                    t.close_tunemymusic(false);
                    t.tune_notice=Some(tr("The embedded website could not be resized. Open a new session.").to_owned());
                    ctx.request_repaint();
                    return;
                }
                active.bounds=bounds;
            }
            if !active.visible {
                if active.view.set_visible(true).is_err() {
                    t.close_tunemymusic(false);
                    t.tune_notice=Some(tr("The embedded website could not be shown. Open a new session.").to_owned());
                    ctx.request_repaint();
                    return;
                }
                active.visible=true;
            }
            if let Some(notice)=active.view.take_notice() {
                t.tune_notice=Some(notice);
                ctx.request_repaint();
            }
            // Page-load and provider navigation notices are UI-only. No site content is read.
            ctx.request_repaint_after(Duration::from_millis(350));
        }
    }
}
#[cfg(windows)]
impl Desk {
    /// Draw a real in-app modal and place the child WebView2 only in its reserved body.
    pub(super) fn transfer_native_view(&mut self,ctx:&mut Context,window:Option<&Window>,allow:bool) {
        let t=&mut self.transfer;
        if !allow || self.route!=Route::Files || self.v.files_tab!=2 || window.is_none() {
            t.cancel_native();
            return;
        }
        if t.native_request.is_none() && t.native_active.is_none() {return;}
        let Some(parent)=window else {return;};
        let screen=ctx.screen;
        let w=(screen.width()-42.).min(1080.).max(180.);
        let h=(screen.height()-42.).min(810.).max(160.);
        let area=Rect::from_center_size(screen.center(),vec2(w,h));
        let body=sub(area,14.,80.,(w-28.).max(1.),(h-94.).max(1.));
        let bounds=webview_rect(body,ctx.pixels_per_point);
        if let Some(request)=t.native_request.take() {
            if capture_browser_target(&request.url).is_none() || request.index>=t.choices.len() {
                t.note=Some(BROWSER_SCOPE_ERROR);
                return;
            }
            let dir=user_data::data_dir().join("public-import-webview2");
            let wake=ctx.waker().map(|w|Arc::new(move||w.wake()) as Arc<dyn Fn()+Send+Sync>);
            match native_preview::NativePreview::start(parent,&request.url,wry_rect(bounds),&dir,wake) {
                Ok(view)=>t.native_active=Some(NativeActive{request,view,bounds}),
                Err(_)=>{t.note=Some("Couldn't start the embedded browser. Check WebView2 or use another import option.");return;}
            }
        }
        let Some(active)=t.native_active.as_mut() else {return;};
        if active.bounds!=bounds {
            if active.view.set_bounds(wry_rect(bounds)).is_err() {
                t.cancel_native();t.note=Some("Couldn't resize the embedded browser.");return;
            }
            active.bounds=bounds;
        }
        let count=match active.view.tick() {
            native_preview::PreviewStatus::Pending(n)=>n,
            native_preview::PreviewStatus::Ready(json)=>{
                let req=&active.request;
                let index=req.index;
                let result=native_capture_sources(&json,&req.url,req.liked);
                t.cancel_native();t.apply_native_result(index,result);self.v.page_scroll=0.;
                ctx.request_repaint();
                return;
            }
            native_preview::PreviewStatus::Failed(_)=>{
                t.cancel_native();t.note=Some("The embedded browser couldn't finish reading the public list. Retry or use another import option.");
                ctx.request_repaint();
                return;
            }
        };
        let layer=ctx.layer(Id::new("public-import-scrim"),Order::Modal);
        ctx.interact(Id::new("public-import-block"),screen,screen,layer,Sense::Click);
        ctx.painter(layer,screen).fill(screen,0.,Color::black(0.60));
        let mut cancel=ctx.input.take_key(Key::Escape);
        let label=format!("{} · {}",tr("Reading public titles"),count);
        Panel::new("native-public-import",area).order(Order::Modal).corner(18.).padding(14.).show(ctx,|ui| {
            let a=row(ui,35.);
            text(ui,sub(a,0.,0.,a.width()-122.,35.),&label,18.,Weight::Bold,text_color());
            if pill(ui,"native-import-cancel",sub(a,a.width()-118.,0.,118.,34.),tr("Cancel"),Some(Icon::Close),false) {cancel=true;}
            let a=row(ui,22.);
            text(ui,a,tr("Metadata only · audio requests blocked · no Spotify changes"),12.5,Weight::Regular,muted_color());
        });
        if cancel {
            t.cancel_native();
            t.note=Some("Public list scan cancelled.");
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }
}
impl Desk {
    pub fn dropped_list(&mut self, ctx: &mut Context, p: &std::path::Path) {
        #[cfg(all(test,feature="lab"))]
        {
            self.dropped_custom_list(ctx,p);
        }
        #[cfg(not(all(test,feature="lab")))]
        {
            // Do not read or upload the user's dropped file. They choose it on the official site.
            let _=p;
            self.transfer=Transfer::default();
            self.go_local();self.v.files_tab=2;self.v.page_scroll=0.;
            #[cfg(windows)]
            {
                self.transfer.tune_entered=true;
                self.transfer.tune_notice=Some(tr("Open TuneMyMusic, then choose your import file on the website yourself. No file was uploaded.").to_owned());
            }
            ctx.request_repaint();
        }
    }
    fn dropped_custom_list(&mut self, ctx: &mut Context, p: &std::path::Path) {
        if self.transfer.rx.is_some() {
            return;
        }
        self.transfer = Transfer {
            account_mode: false,
            ..Default::default()
        };
        self.go_local();
        self.v.files_tab = 2;
        self.transfer
            .start(Input::File(Some(p.to_owned())), self.jobs.api.clone());
        ctx.request_repaint();
    }
    pub fn transfer_tick(&mut self, ctx: &mut Context) {
        let t = &mut self.transfer;
        while let Some(rx) = &t.rx {
            match rx.try_recv() {
                Ok(Message::Open(url)) => ctx
                    .host_commands
                    .push(rust_glass::context::HostCommand::OpenUrl(url)),
                #[cfg(windows)]
                Ok(Message::NativeSources(sources,auto)) => {
                    t.stop();
                    t.choices=browser_choices(sources).into_iter().map(|source| Choice {selected:!source.songs.is_empty(),source}).collect();
                    t.library=None;t.source_note=None;t.note=None;t.snapshot=None;t.browsing=true;
                    if auto && t.choices.len()==1 {
                        let source=&t.choices[0].source;
                        if let Some(url)=source.url.as_ref().and_then(|u|capture_browser_target(u)) {
                            t.native_request=Some(NativeRequest{index:0,url,liked:source.liked});
                        }
                    }
                    self.v.page_scroll=0.;
                }
                Ok(Message::Sources(sources, lib, warning)) => {
                    t.stop();
                    let sources = if lib.is_none() && warning.is_some() {browser_choices(sources)} else {sources};
                    t.choices = sources.into_iter().map(|source| Choice {selected: !source.songs.is_empty(), source}).collect();
                    t.library = lib;
                    t.source_note = warning;
                    t.browsing = true;
                    self.v.page_scroll = 0.;
                }
                Ok(Message::SnapshotLoaded(index,result)) => {
                    t.stop();
                    match result {
                        Ok(sources) if index<t.choices.len() && !sources.is_empty() => {
                            t.choices.splice(index..index+1,sources.into_iter().map(|source|Choice {selected:!source.songs.is_empty(),source}));
                            t.snapshot=None;
                            t.source_note=if t.choices.iter().any(|c|c.source.songs.is_empty()) {
                                Some("Open or skip the remaining public sections.")
                            } else {None};
                        }
                        Ok(_) => t.note=Some("No playlists or tracks in this source."),
                        Err(msg)=>t.note=Some(msg),
                    }
                    t.browsing=true;
                    self.v.page_scroll=0.;
                }
                Ok(Message::Connected(lib)) => {
                    t.stop();
                    t.library = Some(lib);
                    t.browsing = true;
                }
                Ok(Message::Count(n)) => {
                    t.imported = n;
                }
                Ok(Message::Loaded(groups, count, partial)) => {
                    t.browsing = false;
                    t.name = groups.first().map(|g| g.name.as_str()).filter(|s| !s.is_empty())
                        .unwrap_or_else(|| tr("Imported tracks")).to_owned();
                    t.groups = groups;
                    t.total = count;
                    t.rows.clear();
                    t.partial = partial;
                    t.playlist = None;
                    self.v.page_scroll = 0.;
                }
                Ok(Message::Found(row)) => t.rows.push(*row),
                Ok(Message::Done | Message::Cancelled) => t.stop(),
                Ok(Message::Failed(note)) => {
                    let partial = !t.saving && t.rows.len() < t.total;
                    t.stop();
                    t.partial |= partial;
                    if t.rows.is_empty() && (!t.choices.is_empty() || t.library.is_some()) { t.browsing = true; }
                    t.note = Some(note);
                }
                Ok(Message::Saved(uri, saved, total)) => {
                    t.stop();
                    t.playlist = Some((uri, saved, total));
                    if saved != total {
                        t.note = Some("Import stopped. Check the saved items before retrying.");
                    }
                    self.reload(Route::library());
                    self.reload(Route::item(LIKED));
                    ctx.request_repaint();
                    return;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    t.stop();
                    t.note = Some("Could not connect");
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(100));
                    break;
                }
            }
        }
    }
    pub fn import_page(&mut self,ui:&mut Ui) {
        // Keep the prior offline lab fixtures and explicitly-gated native smoke runnable.
        #[cfg(all(test,feature="lab"))]
        {
            self.import_page_custom(ui);
            return;
        }
         #[cfg(not(all(test,feature="lab")))]
        self.tunemymusic_page(ui);
    }
    fn tunemymusic_page(&mut self,ui:&mut Ui) {
        let w=ui.available_width();
        section_title(ui,"TuneMyMusic");
        ui.space(5.);
        #[cfg(windows)]
        {
            let t=&mut self.transfer;
            if !t.tune_entered {
                t.cancel_native();
                t.tune_entered=true;
                t.tune_requested=true;
                self.v.page_scroll=0.;
                ui.ctx.request_repaint();
            }
            note(ui,tr("Official website · private session; cookies can be used while signing in but are not kept after closing. TuneMyMusic's own limits apply."));
            ui.space(8.);
            let active=t.tune_active.is_some()||t.tune_requested;
            let a=row(ui,38.);
            if active {
                let gap=6.;
                let bw=((w-2.*gap)/3.).max(1.);
                let mut back=false;
                let mut reload=false;
                if pill(ui,"tune-back",sub(a,0.,0.,bw,36.),tr("Back"),Some(Icon::Undo),false) {back=true;}
                if pill(ui,"tune-reload",sub(a,bw+gap,0.,bw,36.),tr("Reload"),Some(Icon::Refresh),false) {reload=true;}
                if pill(ui,"tune-close",sub(a,2.*(bw+gap),0.,bw,36.),tr("Close session"),Some(Icon::Close),false) {
                    t.close_tunemymusic(false);
                    t.tune_notice=Some(tr("Private session closed. Open a fresh session to start again.").to_owned());
                    ui.ctx.request_repaint();
                    return;
                }
                if let Some(current)=t.tune_active.as_ref() {
                    if back && current.view.back().is_err() {t.tune_notice=Some(tr("There is no previous page in this session.").to_owned());}
                    if reload && current.view.reload().is_err() {t.tune_notice=Some(tr("Could not reload this page.").to_owned());}
                }
            } else if pill(ui,"tune-open",sub(a,0.,0.,w.min(295.),36.),tr("Open TuneMyMusic"),Some(Icon::Music),true) {
                t.tune_notice=None;
                t.tune_requested=true;
                ui.ctx.request_repaint();
            }
            ui.space(6.);
            let private_required=t.tune_active.as_ref().is_some_and(|a|a.view.private_browser_required());
            if private_transfer_edge().is_some() {
                if private_required {
                    note(ui,tr("Google sign-in requires a standard browser. Start the transfer there; the embedded session cannot be carried over."));
                    ui.space(4.);
                }
                let a=row(ui,36.);
                if pill(ui,"tune-private-browser",sub(a,0.,0.,w.min(320.),35.),tr("Open in private browser"),Some(Icon::User),private_required) {
                    match open_tune_private_browser() {
                        Ok(())=>{
                            t.close_tunemymusic(false);
                            t.tune_notice=Some(tr("Opened a separate Edge InPrivate window. Complete the transfer there and close all its private windows when finished. No session was carried over.").to_owned());
                        }
                        Err(msg)=>t.tune_notice=Some(tr(msg).to_owned()),
                    }
                    ui.ctx.request_repaint();
                    return;
                }
                ui.space(4.);
                note(ui,tr("Separate Edge InPrivate session; finish there and close all its private windows to discard cookies."));
            } else if private_required {
                note(ui,tr("Google sign-in requires a standard browser. Microsoft Edge was not found."));
            }
            ui.space(5.);
            let origin=t.tune_active.as_ref().map(|a|a.view.current_origin()).filter(|s|!s.is_empty())
                .unwrap_or_else(||"www.tunemymusic.com".into());
            let loaded=t.tune_active.as_ref().is_some_and(|a|a.view.homepage_loaded());
            if active {
                let a=row(ui,22.);
                text(ui,a,&format!("{} · {}",if loaded {tr("Private session")} else {tr("Opening website")},origin),12.5,Weight::Regular,muted_color());
            }
            if let Some(msg)=&t.tune_notice {note(ui,tr(msg));ui.space(5.);}
            if t.tune_active.is_some()||t.tune_requested {
                let height=(ui.clip.bottom()-ui.available().top()-7.).max(0.);
                if height>0. {
                    let body=row(ui,height).intersect(ui.clip);
                    if body.width()>40. && body.height()>40. {
                        t.tune_bounds=Some(webview_rect(body,ui.ctx.pixels_per_point));
                        ui.painter().fill(body,10.,Color::white(0.035));
                        if t.tune_active.is_none() {
                            text(ui,body,tr("Opening website"),14.,Weight::Regular,muted_color());
                        }
                    }
                }
            }
        }
        #[cfg(not(windows))]
        {
            note(ui,tr("The private embedded website is available on Windows. If you open the official site externally, your browser's own cookie settings apply."));
            ui.space(8.);
            if action(ui,tr("Open official site in browser"),Icon::User,true) {
                browser_open(ui,"https://www.tunemymusic.com/");
            }
        }
    }
    fn import_page_custom(&mut self, ui: &mut Ui) {
        let t = &mut self.transfer;
        let w = ui.available_width();
        let step = if t.browsing { 1 }
                    else if t.playlist.is_some() || !t.groups.is_empty() || t.saving { 2 } else { 0 };
        stage_strip(ui, step);
        ui.space(12.);
        if t.rx.is_none() {
            if t.browsing {
                if let Some(next) = t.picker(ui,&mut self.v.editing) {
                    match next {
                        Picker::Back => {
                            let account_mode = t.account_mode;
                            let url = std::mem::take(&mut t.url);
                            *t = Transfer {account_mode,url,..Default::default()};
                        }
                        Picker::Snapshot(index,url,liked,text) => {
                            t.read_snapshot(index,url,liked,text);
                        }
                        #[cfg(windows)]
                        Picker::BrowserCapture(index,url,liked) => {
                            t.read_browser_capture(index,url,liked);
                        }
                        #[cfg(windows)]
                        Picker::OpenCaptureBrowser(url) => {
                            t.note=open_capture_browser(&url).err();
                        }
                        #[cfg(windows)]
                        Picker::NativeCapture(index,url,liked) => {
                            t.cancel_native();
                            t.note=None;
                            t.native_request=Some(NativeRequest{index,url,liked});
                            ui.ctx.request_repaint();
                        }
                        Picker::Review => {
                            let sources = t.choices.iter().filter(|c| c.selected && !c.source.songs.is_empty())
                                .map(|c| c.source.clone()).collect();
                            let remote = t.library.as_ref().filter(|l| l.groups.iter().any(|g| g.selected)).cloned();
                            t.start(Input::Selected(sources, remote), self.jobs.api.clone());
                        }
                    }
                    self.v.page_scroll = 0.;
                }
                return;
            } else if !t.groups.is_empty() || t.playlist.is_some() {
                if t.playlist.is_some() {
                    if action(ui,tr("New import"),Icon::Plus,false) {
                        *t = Transfer::default();
                        self.v.page_scroll = 0.;
                        return;
                    }
                } else if action(ui,tr("Back to library selection"),Icon::Undo,false) {
                    t.browsing = true; t.note = None;
                    self.v.page_scroll = 0.;
                    return;
                }
            } else {
                let tabs = [tr("Link or file"), tr("Account")];
                let mut mode = usize::from(t.account_mode);
                if ui.add(Segmented::new(&mut mode, &tabs).width(w.min(360.))).changed() {
                    t.account_mode = mode == 1; t.note = None;
                }
                ui.space(14.);
                if t.account_mode {
                    section_title(ui, tr("Import your library"));
                    ui.space(6.);
                    note(ui,tr("Sign in through the service in your browser, then choose playlists, likes and artists."));
                    ui.space(14.);
                    for service in [Service::SoundCloud, Service::Apple, Service::YouTube] {
                        let slot = library::setting_row(ui, service.name(), w.min(154.));
                        if pill(ui, service.name(), slot, tr("Sign in"), Some(Icon::User), false) {
                            t.start(Input::Connect(service), self.jobs.api.clone());
                        }
                        ui.space(8.);
                    }
                } else {
                    section_title(ui,tr("Bring your library to Spotify"));
                    ui.space(6.);
                    note(ui,tr("Paste a SoundCloud profile, likes or playlist link, or open an export. Choose what to keep before saving."));
                    ui.space(14.);
                    let a = row(ui, 80.);
                    let bw = (w * 0.35).min(176.);
                    let field = sub(a, 0., 0., w - bw - 10., 78.);
                    self.v.editing |= ui.in_rect("transfer-url", field, |ui| ui.add(
                        TextEdit::new(&mut t.url).rows(2).hint("https://soundcloud.com/...").width(field.width())
                    ).focused);
                    if pill(ui,"transfer-search",sub(a,w-bw,15.,bw,36.),tr("Find sources"),Some(Icon::Search),false) {
                        if t.url.trim().is_empty() {t.note = Some("Paste a public link first");}
                        else {t.start(Input::Link(t.url.trim().to_owned()), self.jobs.api.clone());}
                    }
                    ui.space(10.);
                    let a = row(ui, 38.); let bw = (w*0.42).min(165.);
                    if pill(ui,"transfer-pick",sub(a,0.,0.,bw,36.),tr("Open list"),Some(Icon::Folder),false){
                        t.start(Input::File(None),self.jobs.api.clone());
                    }
                    text(ui,sub(a,bw+10.,0.,w-bw-10.,36.),"HTML / TXT / CSV / TSV / JSON",13.,Weight::Regular,muted_color());
                }
            }
        } else {
            let a = row(ui, 38.);
            let status = if t.saving {
                format!("{} · {}", tr("Saving…"), t.imported)
            } else if t.total == 0 {
                if t.signing_in {
                    tr("Waiting for browser sign-in…").to_owned()
                } else {
                    format!("{} · {}", tr("Reading track list…"), t.imported)
                }
            } else {
                format!(
                    "{}  {} / {}",
                    tr("Looking for tracks"),
                    t.rows.len(),
                    t.total
                )
            };
            text(
                ui,
                sub(a, 0., 0., w - 130., 38.),
                &status,
                15.,
                Weight::Medium,
                text_color(),
            );
            if !t.saving
                && pill(
                    ui,
                    "stop-import",
                    sub(a, w - 122., 0., 122., 36.),
                    tr("Cancel"),
                    Some(Icon::Close),
                    false,
                )
            {
                t.stop();
                if t.rows.len() < t.total {
                    t.partial = true;
                }
            }
        }
        ui.space(12.);
        if let Some(msg) = t.note {
            note(ui, tr(msg));
            ui.space(8.);
        }
        if t.partial && t.library.is_some() {
            note(
                ui,
                tr("Some items were unavailable. Check the list before saving."),
            );
        } else if t.partial {
            note(
                ui,
                tr("Only part of this list is available. Use an export for the full list."),
            );
            ui.space(8.);
        }
        if let Some((uri, saved, count)) = &t.playlist {
            let a = row(ui, 38.);
            let label = format!("{} · {saved}/{count}", tr("Open library"));
            if pill(
                ui,
                "open-import",
                sub(a, 0., 0., w.min(292.), 36.),
                &label,
                Some(Icon::Music),
                true,
            ) {
                let route = if uri.is_empty() {
                    Route::library()
                } else {
                    Route::item(uri)
                };
                self.go(route);
            }
            return;
        }
        if t.rows.is_empty() {
            return;
        }
        let chosen = t.selected_rows().count();
        if t.rx.is_none() {
            let a = row(ui, 40.);
            let bw = (w * 0.48).min(252.);
            let single = t.groups.len() == 1 && t.groups[0].kind == Kind::Playlist;
            let field = sub(a, 0., 0., w - bw - 10., 36.);
            if single {
                self.v.editing |= ui.in_rect("transfer-name", field, |ui| {
                    ui.add(
                        TextEdit::new(&mut t.name)
                            .hint(tr("Playlist name"))
                            .width(field.width()),
                    )
                    .focused
                });
            } else {
                text(
                    ui,
                    field,
                    tr("Save selection to Spotify"),
                    14.,
                    Weight::Medium,
                    text_color(),
                );
            }
            let label = format!(
                "{} · {chosen}",
                if single {
                    tr("Create playlist")
                } else {
                    tr("Import")
                }
            );
            if pill(
                ui,
                "transfer-save",
                sub(a, w - bw, 0., bw, 36.),
                &label,
                Some(Icon::Plus),
                chosen > 0,
            ) {
                if chosen == 0 {
                    t.note = Some("Select tracks to import");
                } else if single && t.name.trim().is_empty() {
                    t.note = Some("Enter a playlist name");
                } else {
                    t.create(self.jobs.api.clone(), self.jobs.user.clone());
                }
            }
            ui.space(8.);
        }
        if t.rx.is_none() {
            // Collection switches do not erase individual decisions when turned back on.
            let mut active=vec![0usize;t.groups.len()];
            for r in &t.rows {if r.checked {if let Some(n)=active.get_mut(r.group) {*n+=1;}}}
            if t.groups.len()>1 {
                for (i,g) in t.groups.iter_mut().enumerate() {
                    let name=if g.kind==Kind::Playlist {&g.name} else {tr(&g.name)};
                    let caption=format!("{} · {}",name,active[i]);
                    let slot=library::setting_row(ui,&caption,52.);
                    if library::toggle_in(ui,slot,&format!("{name} review {i}"),g.selected) {g.selected=!g.selected;}
                    ui.space(4.);
                }
            }
            let a=row(ui,35.); let bw=(w*0.48).min(209.);
            if pill(ui,"exact-tracks",sub(a,0.,0.,bw,32.),tr("Select exact matches"),None,false) {
                for r in &mut t.rows { if t.groups[r.group].selected && r.auto {r.checked=true; r.index=0;} }
            }
            if pill(ui,"clear-tracks",sub(a,w-bw,0.,bw,32.),tr("Clear track selection"),None,false) {
                for r in &mut t.rows { if t.groups[r.group].selected {r.checked=false;} }
            }
            ui.space(6.);
        }
        note(
            ui,
            tr("Only exact matches are selected. Click a match to see the next version."),
        );
        ui.space(8.);
        let visible: Vec<usize> = t.rows.iter().enumerate()
            .filter_map(|(i,r)| t.groups.get(r.group).filter(|g| g.selected).map(|_|i)).collect();
        let area = row(ui, visible.len() as f32 * 62.);
        let start = ((ui.clip.top() - area.top()) / 62.).max(0.) as usize;
        let end = (((ui.clip.bottom() - area.top()) / 62.).ceil().max(0.) as usize).min(visible.len());
        for (position,&i) in visible.iter().enumerate().take(end).skip(start) {
            let r=&mut t.rows[i];
            let a = sub(area, 0., position as f32 * 62., w, 60.);
            if !a.intersects(&ui.clip) {
                continue;
            }
            let group = &t.groups[r.group];
            let title = if t.groups.len()>1 {
                format!(
                    "{} · {}",
                    if group.kind == Kind::Playlist {
                        &group.name
                    } else {
                        tr(&group.name)
                    },
                    r.song.label()
                )
            } else {
                r.song.label()
            };
            text(
                ui,
                sub(a, 6., 2., w - 110., 25.),
                &title,
                14.5,
                Weight::Medium,
                text_color(),
            );
            let b = sub(a, 6., 27., w - 72., 26.);
            if let Some(track) = r.options.get(r.index) {
                let artist = if track.artist_names.is_empty() {
                    String::new()
                } else {
                    format!("{} — ", track.artist_names)
                };
                let caption = format!(
                    "Spotify  ·  {artist}{}   {}/{}",
                    track.title,
                    r.index + 1,
                    r.options.len()
                );
                text(
                    ui,
                    b,
                    &caption,
                    13.,
                    Weight::Regular,
                    if r.checked {
                        accent_color()
                    } else {
                        muted_color()
                    },
                );
                if !t.saving {
                    if r.options.len() > 1
                        && (hit(ui, ("match", i), b, &caption).0.clicked()
                            || icon(
                                ui,
                                ("next", i),
                                sub(a, w - 95., 5., 28., 28.),
                                Icon::Refresh,
                                tr("Next match"),
                                false,
                            ))
                    {
                        r.index = (r.index + 1) % r.options.len();
                        r.checked = true;
                    }
                    let key = format!("{} {}", tr("Import track"), i + 1);
                    if library::toggle_in(ui, sub(a, w - 52., 11., 52., 36.), &key, r.checked) {
                        r.checked = !r.checked;
                    }
                }
            } else {
                text(
                    ui,
                    b,
                    tr("No available match"),
                    13.,
                    Weight::Regular,
                    muted_color(),
                );
            }
            ui.painter()
                .fill(sub(a, 0., 59., w, 1.), 0., Color::white(0.08));
        }
    }
}
#[cfg(all(test, feature = "lab"))]
impl Transfer {
    #[cfg(windows)]
    pub(crate) fn fixture_native_capture(&mut self,raw:&str,url:&str)->Result<usize,&'static str> {
        let sources=native_capture_sources(raw,url,true)?;
        let count=sources.iter().map(|s|s.songs.len()).sum();
        *self=Self::default();
        self.choices=sources.into_iter().map(|source|Choice {selected:!source.songs.is_empty(),source}).collect();
        self.browsing=true;
        Ok(count)
    }
    pub(crate) fn fixture_browser_capture(&mut self,raw:&str,url:&str)->Result<usize,&'static str> {
        let sources=browser_capture_sources(raw,url,true)?;
        let count=sources.iter().map(|s|s.songs.len()).sum();
        *self=Self::default();
        self.choices=sources.into_iter().map(|source|Choice {selected:!source.songs.is_empty(),source}).collect();
        self.browsing=true;
        Ok(count)
    }
    pub(crate) fn fixture_profile_snapshot(&mut self, path:&std::path::Path, url:&str) -> Result<usize,&'static str> {
        let sources=metadata::profile_snapshot_file(path,url,true)?;
        let count=sources.iter().map(|s|s.songs.len()).sum();
        *self=Self::default();
        self.choices=sources.into_iter().map(|source|Choice {selected:!source.songs.is_empty(),source}).collect();
        self.browsing=true;
        Ok(count)
    }
    pub(crate) fn fixture_profile(&mut self) {
        *self=Self::default();
        self.browsing=true;
        self.choices=["Liked Songs","Violet Hour","Night Drive"].into_iter().enumerate().map(|(i,name)|
            Choice { selected:i==0, source:BatchSource {name:name.into(),url:None,liked:i==0,
                 songs:vec![Song::new("Demo track","Demo artist")],incomplete:false} }).collect();
    }
    pub(crate) fn fixture_profile_review(&mut self) {
        *self=Self::default();
        self.groups=vec![Group::likes("Liked Songs".into()),Group::playlist("Violet Hour".into())];
        for (i,name) in ["Glass Shore","Night Train","Blue Moon"].into_iter().enumerate() {
            let candidate=|id:&str| Track {uri:format!("spotify:track:{id}"),title:name.into(),
                artist_names:"Demo artist".into(),playable:true,..Default::default()};
            let mut options=vec![candidate(&format!("fixture{i}"))]; if i==2 {options.push(candidate("alternate"));}
            let mut m=ranked(Song::new(name,"Demo artist"),options);m.group=usize::from(i!=0);self.rows.push(m);
        }
        self.total=self.rows.len();
    }
    pub(crate) fn fixture_selected_count(&self) -> usize {
        if self.browsing {
            self.choices.iter().filter(|s|s.selected).count()+
            self.library.as_ref().map_or(0,|l|l.groups.iter().filter(|g|g.selected).count())
        } else {self.selected_rows().count()}
    }
    pub fn fixture_library(&mut self) {
        self.library = Some(Arc::new(Library::fixture()));
        self.browsing = true;
    }
}

fn note(ui: &mut Ui, s: &str) {
    ui.styled_text(
        s,
        TextStyle::new(14.).wrap(ui.available_width()),
        muted_color(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(windows)]
    fn private_transfer_browser_args_use_fixed_home_and_separate_profile() {
        let profile=std::env::temp_dir().join("kurotify-private-browser-test");
        let args=tune_private_args(&profile);
        let strings=args.iter().map(|a|a.to_string_lossy()).collect::<Vec<_>>();
        assert_eq!(strings[0],format!("--user-data-dir={}",profile.display()));
        assert!(strings.iter().any(|s|s=="--inprivate"));
        assert!(strings.iter().any(|s|s=="--disable-extensions"));
        assert_eq!(strings.last().map(|s|s.as_ref()),Some("https://www.tunemymusic.com/"));
        assert!(!strings.iter().any(|s|s.contains("remote-debugging")||s.contains("load-extension")||s.contains("token=")||s.contains("oauth?")));
        if let Some(edge)=private_transfer_edge(){assert!(edge.is_file());}
    }
    #[test]
    #[cfg(windows)]
    fn native_result_preserves_scoped_groups_and_empty_verified_section() {
        let data=serde_json::json!({"source_url":"https://soundcloud.com/owner/likes","kind":"likes","tracks":[{"artist":"A","title":"B"}],"playlists":[{"name":"Other public list","url":"https://soundcloud.com/other/sets/public-list"}],"complete":true});
        let groups=native_capture_sources(&data.to_string(),"https://soundcloud.com/owner/likes",true).unwrap();
        assert_eq!(groups.len(),2);assert!(groups[0].liked);assert!(!groups[0].incomplete);
        assert_eq!(groups[0].songs.len(),1);assert!(!groups[1].liked);assert!(groups[1].songs.is_empty());
        assert!(native_capture_sources(&data.to_string(),"https://soundcloud.com/other/likes",true).is_err());
        let mut wrong=data;wrong["kind"]=serde_json::json!("sets");
        assert!(native_capture_sources(&wrong.to_string(),"https://soundcloud.com/owner/likes",true).is_err());
        let empty=serde_json::json!({"source_url":"https://soundcloud.com/owner/sets","tracks":[],"playlists":[],"complete":true});
        assert!(native_capture_sources(&empty.to_string(),"https://soundcloud.com/owner/sets",false).unwrap().is_empty());
        let mut partial=empty;partial["complete"]=serde_json::Value::Bool(false);
        assert!(native_capture_sources(&partial.to_string(),"https://soundcloud.com/owner/sets",false).is_err());
    }
    #[test]
    #[cfg(windows)]
    fn capture_browser_opens_only_exact_public_sections() {
        assert!(capture_browser_target("https://soundcloud.com/owner/likes").is_some());
        assert!(capture_browser_target("https://soundcloud.com/owner/sets").is_some());
        assert!(capture_browser_target("https://soundcloud.com/owner/sets/list").is_some());
        assert!(capture_browser_target("https://soundcloud.com/owner").is_none());
        assert!(capture_browser_target("http://soundcloud.com/owner/likes").is_none());
        assert!(capture_browser_target("https://soundcloud.com/owner/likes?secret_token=x").is_none());
        assert!(capture_browser_target("https://example.com/owner/likes").is_none());
    }
    #[test]
    fn browser_capture_binds_exact_observed_collection() {
        let payload=format!("{BROWSER_CAPTURE_PREFIX}{}",serde_json::json!({
            "source_url":"https://soundcloud.com/owner/likes",
            "tracks":[{"artist":"Doe, Jane","title":"A \"quote\""},{"artist":"Second","title":"Track"}],
            "playlists":[]
        }));
        let groups=browser_capture_sources(&payload,"https://soundcloud.com/owner/likes",true).unwrap();
        assert_eq!(groups.len(),1);assert!(groups[0].liked);assert!(groups[0].incomplete);
        assert_eq!(groups[0].songs[0].artist,"Doe, Jane");
        assert_eq!(groups[0].songs[0].title,"A \"quote\"");
        assert_eq!(groups[0].songs[1].title,"Track");
        assert!(browser_capture_sources(&payload,"https://soundcloud.com/other/likes",true).is_err());
        assert!(browser_capture_sources(&payload,"https://soundcloud.com/owner/sets/other",false).is_err());
        assert!(browser_capture_sources("unrelated clipboard text","https://soundcloud.com/owner/likes",true).is_err());
        let private=payload.replace("/owner/likes","/owner/likes?secret_token=x");
        assert!(browser_capture_sources(&private,"https://soundcloud.com/owner/likes",true).is_err());
        let list=format!("{BROWSER_CAPTURE_PREFIX}{}",serde_json::json!({"source_url":"https://soundcloud.com/owner/sets",
            "tracks":[],"playlists":[{"name":"Evening","url":"https://soundcloud.com/owner/sets/evening"}]}));
        let q=browser_capture_sources(&list,"https://soundcloud.com/owner/sets",false).unwrap();
        assert_eq!(q[0].name,"Evening");assert!(q[0].songs.is_empty());
        assert!(browser_capture_sources(&list.replace("/owner/sets/evening","/other/sets/evening"),"https://soundcloud.com/owner/sets",false).is_err());
    }
    #[test]
    fn fallback_profile_opens_two_distinct_public_sections() {
        let profile=BatchSource{name:"Demo".into(),url:Some("https://soundcloud.com/example".into()),liked:false,songs:Vec::new(),incomplete:false};
        let explicit=BatchSource{name:"Playlist".into(),url:Some("https://soundcloud.com/example/sets/real".into()),liked:false,songs:Vec::new(),incomplete:false};
        let sources=browser_choices(vec![profile,explicit]);
        assert_eq!(sources.len(),3);
        assert_eq!(sources[0].url.as_deref(),Some("https://soundcloud.com/example/likes"));
        assert!(sources[0].liked);
        assert_eq!(sources[1].url.as_deref(),Some("https://soundcloud.com/example/sets"));
        assert!(!sources[1].liked);
        assert!(sources.iter().all(|s|snapshot_target(s.url.as_deref().unwrap())));
    }
    #[test]
    fn excluded_groups_do_not_write_or_shuffle_and_likes_are_unique() {
        let mut t=Transfer::default();
        t.groups=vec![Group::playlist("One".into()),Group::likes("Liked Songs".into()),Group::playlist("Off".into())];
        t.groups[2].selected=false;
        let make=|i:usize,id:&str| {
            let title=format!("Title {id}"); let song=Song::new(&title,"Artist");
            let mut r=ranked(song,vec![Track {uri:format!("spotify:track:{id}"),title,artist_names:"Artist".into(),playable:true,..Default::default()}]);
            r.group=i;r
        };
        t.rows=vec![make(1,"a"),make(0,"b"),make(2,"c"),make(0,"a"),make(1,"a"),make(0,"b")];
        let mut duplicate=make(0,"d");
        let mut alt=duplicate.options[0].clone();alt.uri="spotify:track:e".into();
        duplicate=ranked(duplicate.song.clone(),vec![duplicate.options[0].clone(),alt]);
        assert!(!duplicate.checked);
        t.rows.push(duplicate);
        assert_eq!(t.selected()[0],["spotify:track:b","spotify:track:a","spotify:track:b"]);
        assert_eq!(t.selected()[1],["spotify:track:a"]);assert!(t.selected()[2].is_empty());
        t.groups[2].selected=true;assert_eq!(t.selected()[2],["spotify:track:c"]);
    }
    #[test]
    fn only_exact_playable_matches_are_selected() {
        let track = |artist: &str, playable| Track {
            uri: format!("spotify:track:{artist}{playable}"),
            title: "Blue".into(),
            artist_names: artist.into(),
            playable,
            ..Default::default()
        };
        let song = Song {
            artist: "EVE".into(),
            title: "Blue!".into(),
            video: None,
        };
        let good = ranked(
            song.clone(),
            vec![track("Sam", true), track("Eve", false), track("Eve", true)],
        );
        assert!(good.checked);
        assert_eq!(good.options.len(), 2);
        let other = ranked(song, vec![track("Sam", true)]);
        assert!(!other.checked);
        let t = Transfer {
            groups: vec![Group::playlist("mock".into())],
            rows: vec![good, other],
            ..Default::default()
        };
        assert_eq!(t.selected()[0], ["spotify:track:Evetrue"]);
    }
}
