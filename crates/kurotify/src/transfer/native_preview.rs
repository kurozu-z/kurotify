//! User-visible SoundCloud metadata preview. The only site operation is normal
//! browsing/scrolling of the chosen public collection. No API credentials,
//! hidden hydration state, media payloads or audio playback are read.
use raw_window_handle::HasWindowHandle;
use serde_json::{json,Value};
use std::{
    cell::Cell,collections::HashSet,fs,path::{Path,PathBuf},rc::Rc,
    sync::{mpsc,Arc},time::{Duration,Instant,SystemTime,UNIX_EPOCH},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*,WebResourceRequestedEventHandler,take_pwstr};
use windows::{core::{HSTRING,Interface,PWSTR},Win32::System::Com::IStream};
use wry::{NewWindowResponse,PermissionResponse,Rect,WebContext,WebView,WebViewBuilder,WebViewBuilderExtWindows,WebViewExtWindows};

const LIMIT:usize=50_000;
const POLL:Duration=Duration::from_millis(1300);
const MAX_TIME:Duration=Duration::from_secs(180);
const PREVENT_PLAY:&str=r#"
(() => {
 try { Object.defineProperty(HTMLMediaElement.prototype,'play',{value(){return Promise.reject(new DOMException('Playback disabled in metadata preview','NotAllowedError'));},configurable:false}); } catch(_){}
 document.addEventListener('play',e=>{if(e.target instanceof HTMLMediaElement){e.target.pause();}},true);
 document.addEventListener('click',e=>{if(e.target instanceof Element && e.target.closest('.playButton, .sound__waveform, .playbackSoundBadge, .playControl, [aria-label="Play"]')){e.preventDefault();e.stopImmediatePropagation();}},true);
})()
"#;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Kind { Likes,Sets,Playlist }
impl Kind { fn as_str(self)->&'static str { match self { Self::Likes=>"likes",Self::Sets=>"sets",Self::Playlist=>"playlist" } } }
fn valid_slug(s:&str)->bool{!s.is_empty()&&s.len()<=180&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'-'|b'_'))}
fn canonical_page(raw:&str)->Option<(String,Kind)>{
    if raw.len()>1000||raw.chars().any(|c|c.is_control()||c.is_whitespace()||matches!(c,'\\'|'%'|'?'|'#')){return None}
    // No credentials, custom ports, query secrets or arbitrary browser targets.
    let u=reqwest::Url::parse(raw).ok()?;
    if u.scheme()!="https"||u.host_str()? !="soundcloud.com"||!u.username().is_empty()||u.password().is_some()||u.port().is_some(){return None}
    let p=u.path().trim_end_matches('/').strip_prefix('/')?.split('/').collect::<Vec<_>>();
    if !p.iter().all(|s|valid_slug(s)){return None}
    if ["discover","search","stream","you","upload","settings","stations","charts","login","signin","oauth","api"].contains(&p[0].to_ascii_lowercase().as_str()){return None}
    let kind=match p.as_slice(){[_, "likes"]=>Kind::Likes,[_, "sets"]=>Kind::Sets,[_, "sets", _]=>Kind::Playlist,_=>return None};
    let canonical=format!("https://soundcloud.com/{}",p.join("/")); if raw.trim_end_matches('/')!=canonical{return None} Some((canonical,kind))
}
fn is_playlist_link(raw:&str)->bool{canonical_page(raw).is_some_and(|(u,k)|k==Kind::Playlist&&u==raw)}
fn decoded_path(mut p:String)->String{
    // Reject percent-encoded attempts to evade a forbidden route. Decode ASCII
    // percent escapes for classification only; never navigate to the decoded path.
    for _ in 0..2 {
        let mut out=Vec::with_capacity(p.len());
        let b=p.as_bytes();let mut i=0;
        while i<b.len(){
            if b[i]==b'%'&&i+2<b.len(){
                if let (Some(a),Some(z))=((b[i+1] as char).to_digit(16),(b[i+2] as char).to_digit(16)){
                    out.push((a*16+z)as u8);i+=3;continue
                }
            }
            out.push(b[i]);i+=1;
        }
        p=String::from_utf8_lossy(&out).into_owned();
    }
    p.to_ascii_lowercase()
}
fn metadata_only_request(target:&str,raw:&str,method:&str,context:COREWEBVIEW2_WEB_RESOURCE_CONTEXT)->bool {
    if context==COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA {return false}
    if raw=="about:blank" {return true}
    if raw.starts_with("data:"){return raw.starts_with("data:image/")||raw.starts_with("data:font/")}
    if !matches!(method,"GET"|"HEAD"|"OPTIONS"){return false}
    let Ok(u)=reqwest::Url::parse(raw) else{return false};
    if u.scheme()!="https"||!u.username().is_empty()||u.password().is_some()||u.port().is_some(){return false}
    let Some(host)=u.host_str() else{return false};
    let host=host.to_ascii_lowercase();let p=decoded_path(u.path().to_string());
    if p.split('/').any(|part|matches!(part,"stream"|"streams"|"download"|"downloads"|"media"|"transcodings"|"playback"|"audio"|"video"|"hls"|"progressive")){
      return false
    }
    if [".mp3",".mp4",".m4a",".aac",".ogg",".opus",".wav",".flac",".m3u8",".m4s",".ts",".webm"].iter().any(|ext|p.ends_with(ext)){return false}
    if host.contains("media")||host.contains("stream")||host.contains("audio")||host.contains("video"){return false}
    if host=="soundcloud.com"||host.ends_with(".soundcloud.com"){
      if context==COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT{return raw==target}
      // Only the ordinary website's rendered metadata/resource requests; app
      // code does not call any SoundCloud website API or inspect its traffic.
      return ![COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET,COREWEBVIEW2_WEB_RESOURCE_CONTEXT_EVENT_SOURCE].contains(&context)
    }
    if host.ends_with(".sndcdn.com"){
      if host=="wave.sndcdn.com"&&(context==COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST||context==COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH){return true}
      return [COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT].contains(&context)
       &&(host.starts_with("a-")||host.starts_with("a1.")||host.starts_with("a2.")||host.starts_with("i1.")||host.starts_with("i2.")||host.starts_with("i3.")||host.starts_with("i4.")||host.starts_with("artworks."));
    }
    if (host=="cdn.cookielaw.org"||host=="cdn.privacy-mgmt.com")&&[COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT,COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET,COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE,COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT].contains(&context){return true}
    false
}
#[derive(Clone,Default)]
struct Counts{media:Rc<Cell<u64>>,denied:Rc<Cell<u64>>,allowed:Rc<Cell<u64>>}
fn protect(view:&WebView,target:&str)->Result<Counts,String>{
    let core=view.webview();let env=view.environment();let counts=Counts::default();let c=counts.clone();let target=target.to_owned();
    unsafe {
      // This API explicitly covers document, shared-worker and service-worker
      // requests. Do not fall back to the older narrower interception API.
      let v22=core.cast::<ICoreWebView2_22>().map_err(|e|format!("WebView2 all-source filter unavailable: {e}"))?;
      v22.AddWebResourceRequestedFilterWithRequestSourceKinds(&HSTRING::from("*"),COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL).map_err(|e|e.to_string())?;
      let denial=env.CreateWebResourceResponse(None::<&IStream>,403,&HSTRING::from("Forbidden"),&HSTRING::from("Content-Type: text/plain\r\nCache-Control: no-store")).map_err(|e|e.to_string())?;
      let mut token=0i64;
      core.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move|_,arg|{
       if let Some(args)=arg {
        let mut context=COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;
        let permitted=(||->windows::core::Result<bool>{
          args.ResourceContext(&mut context)?;
          let request=args.Request()?;
          // URI/method solely for this local deny/allow decision. Never log URLs,
          // inspect headers/auth, inspect bodies, or fetch a response in app code.
          let mut method=PWSTR::null();let mut uri=PWSTR::null();
          request.Method(&mut method)?;let method=take_pwstr(method);
          request.Uri(&mut uri)?;let uri=take_pwstr(uri);
          Ok(metadata_only_request(&target,&uri,&method,context))
        })().unwrap_or(false);
        if permitted{c.allowed.set(c.allowed.get()+1)}else{
         c.denied.set(c.denied.get()+1);
         if context==COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA{c.media.set(c.media.get()+1)}
         args.SetResponse(&denial)?;
        }
       }
       Ok(())
      })),&mut token).map_err(|e|e.to_string())?;
    }
    Ok(counts)
}

// No network calls, hydration state or page internals. Only rendered collection
// card title/artist/link text. The scroll logic mirrors the 44-row live proof.
fn snapshot_js(target:&str,kind:Kind)->String {
    let target=serde_json::to_string(target).unwrap_or_default();
    let kind=serde_json::to_string(kind.as_str()).unwrap_or_default();
    format!(r#"(() => {{
    const expected={target},kind={kind};
    if(location.href!==expected)return {{phase:'waiting_url'}};
    if(document.visibilityState!=='visible')return {{phase:'hidden'}};
    const outside='aside,[role=complementary],.sidebar,.relatedSounds,.relatedTracks,.playControls,.queue';
    const visible=(el,restrict=true)=>{{
      if(!el||!el.getClientRects().length||(restrict&&el.closest(outside))||el.closest('[hidden],[aria-hidden=true]'))return false;
      for(let n=el;n&&n.nodeType===1;n=n.parentElement){{const s=getComputedStyle(n);if(s.display==='none'||s.visibility==='hidden'||s.visibility==='collapse'||Number(s.opacity)===0)return false}}
      return true;
    }};
    const txt=e=>visible(e)?(e.innerText||'').replace(/[\u0000-\u001f\u007f]+/g,' ').replace(/\s+/g,' ').trim().slice(0,500):'';
    const reject=[...document.querySelectorAll('button')].find(e=>visible(e,false)&&['Reject all','Reject optional cookies','Reject optional','Отклонить все','Отказаться от всех'].includes(e.innerText.trim()));
    if(reject){{reject.click();return {{phase:'reject_optional'}}}}
    const rows=[],cards=[],seenNodes=new Set(),occurrences=new Map();
    const reserved=['likes','sets','tracks','albums','reposts','followers','following','comments','spotlight','stations','popular-tracks'];
    const owner=new URL(expected).pathname.split('/')[1];
    function publicLink(raw) {{
      try{{let u=new URL(raw,'https://soundcloud.com/');if(u.protocol!=='https:'||!['soundcloud.com','www.soundcloud.com','m.soundcloud.com'].includes(u.hostname)||u.username||u.password||u.port||u.search||u.hash)return null;
      let p=u.pathname.replace(/\/+$/,'').split('/').slice(1);if(!p.length||!p.every(s=>/^[A-Za-z0-9_-]{{1,180}}$/.test(s)))return null;
      return {{parts:p,url:'https://soundcloud.com/'+p.join('/')}};}}catch{{return null}}
    }}
    const titles=kind==='playlist'?'.soundTitle__title,.trackItem__trackTitle,.trackItem__title':'.sound.streamContext .soundTitle__title';
    for(const title of document.querySelectorAll(titles)) {{
      if(rows.length>=50000)break;
      const card=title.closest('.sound.streamContext,.soundList__item,.trackList__item,.trackItem');if(!card||seenNodes.has(card)||!visible(card)||!visible(title))continue;
      const text=txt(title);const anchor=title.closest('a[href]')||title.querySelector('a[href]');if(!text||!anchor||!visible(anchor))continue;
      const link=publicLink(anchor.getAttribute('href')||'');if(!link)continue;
      const p=link.parts,playlist=p.length===3&&p[1]==='sets';
      if(playlist&&kind!=='playlist'&&(kind!=='sets'||p[0]===owner)){{
        seenNodes.add(card);cards.push(card);rows.push({{key:link.url,playlist:true,name:text,url:link.url}});continue
      }}
      if(kind==='sets'||p.length!==2||reserved.includes(p[1]))continue;
      const artist=txt(card.querySelector('.soundTitle__username,.trackItem__username,.trackItem__artist'));if(!artist)continue;
      seenNodes.add(card);cards.push(card);
      const occurrence=(occurrences.get(link.url)||0)+1;occurrences.set(link.url,occurrence);
      rows.push({{key:link.url+'#'+occurrence,artist,title:text}});
    }}
    const el=document.scrollingElement,top=el?el.scrollTop:0,range=el?Math.max(0,el.scrollHeight-el.clientHeight):0;
    const bodyText=[...document.querySelectorAll('.sc-empty,.userNetworkEmpty,.emptyState,.noTracks,.soundList__empty,.emptyMessage,.userStream')].filter(e=>visible(e)&&e.children.length<4).map(e=>(e.innerText||'').slice(0,500)).join(' ');
    const explicitNoSets=kind==='sets'&&rows.length===0&&document.body&&(document.body.innerText||'').split(/\r?\n/).some(line=>/^.{{1,180}}\s+has(?:n[\u2019']t| not) created any playlists yet[.!]?$/i.test(line.trim()));
    const empty=rows.length===0&&(explicitNoSets||(/(?:no (?:public )?(?:tracks|playlists|likes)|has(?: not|n't) (?:liked|uploaded|shared|created) (?:any )?(?:tracks|playlists)|nothing (?:to show|here))/i.test(bodyText)));
    const totalCandidates=[...document.querySelectorAll('.trackList__count,.trackList__trackCount,.playlistHeader__tracks,.soundTitle__trackCount')].filter(visible);
    let total=null; if(kind==='playlist')for(const n of totalCandidates){{const m=txt(n).match(/^([\d, ]+) tracks?$/i);if(m){{total=Number(m[1].replace(/[, ]/g,''));break}}}}
    const loading=[...document.querySelectorAll('[aria-busy=true],[role=status].loading,.loadingSpinner,.sc-loading')].some(e=>visible(e)&&e.getBoundingClientRect().width>0);
    if(cards.length) {{
      cards[cards.length-1].scrollIntoView({{block:'end',inline:'nearest',behavior:'instant'}});
      if(el)el.scrollBy({{top:Math.max(550,innerHeight*.85),behavior:'instant'}});
    }}
    return {{phase:'scan',source_url:expected,rows,top,range,empty,loading,total,ready:document.readyState}};
    }})()"#)
}

fn cleanup_owned_profile(root:&Path,profile:&Path) {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT:u32=0x400;
    if !root.is_absolute()||!profile.is_absolute()||profile.parent()!=Some(root)||
       !profile.file_name().is_some_and(|n|n.to_string_lossy().starts_with("kurotify-preview-")){return}
    // Verify actual resolved path and reject a replaced profile/junction. Rust's
    // remove_dir_all does not traverse child symlinks. Never recurse outside
    // the exact directory created for this single preview.
    if fs::canonicalize(root).ok().as_deref()!=Some(root)||fs::canonicalize(profile).ok().as_deref()!=Some(profile){return}
    let Ok(meta)=fs::symlink_metadata(profile)else{return};
    if !meta.is_dir()||meta.file_attributes()&REPARSE_POINT!=0{return}
    let _=fs::remove_dir_all(profile);
}

pub(super) enum PreviewStatus { Pending(usize), Ready(String), Failed(String) }

pub(super) struct NativePreview {
    // Drop the view before its context, then remove just our unique profile.
    view:Option<WebView>, context:Option<WebContext>, profile:PathBuf, profile_root:PathBuf,
    target:String,kind:Kind,counts:Counts,
    rx:mpsc::Receiver<String>,tx:mpsc::Sender<String>,wake:Option<Arc<dyn Fn()+Send+Sync>>,
    started:Instant,next:Instant,waiting_since:Option<Instant>,
    tracks:Vec<Value>,playlists:Vec<Value>,track_keys:HashSet<String>,set_keys:HashSet<String>,
    stable:u32,last_count:usize,last_range:i64,finished:bool,
}
impl NativePreview {
    pub(super) fn start(parent:&impl HasWindowHandle,url:&str,bounds:Rect,data_dir:&Path,wake:Option<Arc<dyn Fn()+Send+Sync>>)->Result<Self,String>{
      let (target,kind)=canonical_page(url).ok_or("Unsupported SoundCloud public collection URL")?;
      // Never attach to an existing personal browser directory. Create an
      // isolated child profile owned solely by this one preview.
      fs::create_dir_all(data_dir).map_err(|e|e.to_string())?;
      let root=fs::canonicalize(data_dir).map_err(|e|e.to_string())?;
      let stamp=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
      let profile=root.join(format!("kurotify-preview-{}-{stamp}",std::process::id()));
      fs::create_dir(&profile).map_err(|e|e.to_string())?;
      let mut context=WebContext::new(Some(profile.clone()));
      let nav=target.clone();
      let result=(||->Result<(WebView,Counts),String>{
        let view=WebViewBuilder::new_with_web_context(&mut context)
         .with_url("about:blank").with_bounds(bounds)
         .with_autoplay(false)
         .with_additional_browser_args("--autoplay-policy=user-gesture-required --disable-background-networking")
         .with_devtools(false).with_incognito(true).with_clipboard(false)
         .with_permission_handler(|_|PermissionResponse::Deny)
         .with_download_started_handler(|_,_|false)
         .with_new_window_req_handler(|_,_|NewWindowResponse::Deny)
         .with_navigation_handler(move|s|s=="about:blank"||s==nav)
         .with_initialization_script(PREVENT_PLAY)
         .build_as_child(parent).map_err(|e|e.to_string())?;
        let counts=protect(&view,&target)?;
        view.load_url(&target).map_err(|e|e.to_string())?;
        Ok((view,counts))
      })();
      let (view,counts)=match result{Ok(v)=>v,Err(e)=>{drop(context);cleanup_owned_profile(&root,&profile);return Err(e)}};
      let (tx,rx)=mpsc::channel();let started=Instant::now();
      Ok(Self{view:Some(view),context:Some(context),profile,profile_root:root,target,kind,counts,rx,tx,wake,started,next:started+Duration::from_secs(3),waiting_since:None,
       tracks:Vec::new(),playlists:Vec::new(),track_keys:HashSet::new(),set_keys:HashSet::new(),stable:0,last_count:0,last_range:-1,finished:false})
    }
    pub(super) fn set_bounds(&self,bounds:Rect)->Result<(),String>{
      self.view.as_ref().ok_or("Preview closed".to_string())?.set_bounds(bounds).map_err(|e|e.to_string())
    }
    fn count(&self)->usize{self.tracks.len()+self.playlists.len()}
    fn ready(&mut self,complete:bool)->PreviewStatus{
      self.finished=true;
      let data=json!({"source_url":self.target,"kind":self.kind.as_str(),"tracks":self.tracks,"playlists":self.playlists,"complete":complete});
      // Only counts, not the intercepted URL/header/body details.
      eprintln!("Native SoundCloud preview: {} tracks, {} playlists; blocked requests={}, media={}",self.tracks.len(),self.playlists.len(),self.counts.denied.get(),self.counts.media.get());
      PreviewStatus::Ready(data.to_string())
    }
    pub(super) fn tick(&mut self)->PreviewStatus{
      if self.finished{return PreviewStatus::Failed("Preview already finished".into())}
      if self.started.elapsed()>MAX_TIME {self.finished=true;return PreviewStatus::Failed(format!("SoundCloud did not finish displaying its list ({} rendered entries); try again or use the official API.",self.count()))}
      if self.waiting_since.is_some_and(|t|t.elapsed()>Duration::from_secs(20)){self.finished=true;return PreviewStatus::Failed("WebView2 did not respond to the visible metadata read".into())}
      if let Ok(raw)=self.rx.try_recv(){
        self.waiting_since=None;self.next=Instant::now()+POLL;
        if let Ok(v)=serde_json::from_str::<Value>(&raw){
          if v["phase"]=="scan"&&v["source_url"].as_str()==Some(&self.target){
            if let Some(rows)=v["rows"].as_array(){
              for row in rows.iter().take(LIMIT) {
                if self.count()>=LIMIT{self.finished=true;return PreviewStatus::Failed("Preview reached its entry safety limit".into())}
                let Some(key)=row["key"].as_str().filter(|s|!s.is_empty()&&s.len()<=1600)else{continue};
                if row["playlist"]==true {
                  if let (Some(name),Some(url))=(row["name"].as_str(),row["url"].as_str()){
                    if !name.is_empty()&&name.len()<=2000&&is_playlist_link(url)&&self.set_keys.insert(key.to_owned()){self.playlists.push(json!({"name":name,"url":url}));}
                  }
                }else if let (Some(a),Some(t))=(row["artist"].as_str(),row["title"].as_str()){
                  if !a.is_empty()&&!t.is_empty()&&a.len()<=2000&&t.len()<=2000&&self.track_keys.insert(key.to_owned()){self.tracks.push(json!({"artist":a,"title":t}));}
                }
              }
            }
            let count=self.count();let range=v["range"].as_f64().unwrap_or(-1.0).round()as i64;
            let top=v["top"].as_f64().unwrap_or(-1.0).round()as i64;let bottom=(range>=0&&top>=range-10)||(self.kind==Kind::Sets&&count==0&&v["empty"]==true);
            let ready=v["ready"]=="complete";let loading=v["loading"].as_bool().unwrap_or(true);
            if count==self.last_count&&range==self.last_range&&bottom&&ready&&!loading{self.stable+=1}else{self.stable=0}
            self.last_count=count;self.last_range=range;
            if count==0&&v["empty"]==true&&ready&&!loading&&self.stable>=2{return self.ready(true)}
            let total=v["total"].as_u64().filter(|n|*n>0&&*n<=LIMIT as u64).map(|n|n as usize);
            if count>0&&self.stable>=4&&total.is_none_or(|n|n==count) {
              // A stable rendered list is useful for selection. If the site did
              // not display an independent total, do not claim full coverage.
              return self.ready(total==Some(count))
            }
            if count==0&&self.stable>=6&&v["empty"]!=true{self.finished=true;return PreviewStatus::Failed("SoundCloud showed no recognizable collection entries; no empty-success result was invented.".into())}
          }else if v["phase"]=="reject_optional"{self.stable=0;}
        }
      }
      if self.waiting_since.is_none()&&Instant::now()>=self.next {
        let tx=self.tx.clone();let wake=self.wake.clone();let code=snapshot_js(&self.target,self.kind);
        let Some(view)=&self.view else {return PreviewStatus::Failed("Preview closed".into())};
        match view.evaluate_script_with_callback(&code,move|s|{let _=tx.send(s);if let Some(wake)=&wake{wake();}}){
          Ok(())=>self.waiting_since=Some(Instant::now()),
          Err(e)=>{self.finished=true;return PreviewStatus::Failed(e.to_string())}
        }
      }
      PreviewStatus::Pending(self.count())
    }
}
impl Drop for NativePreview{
 fn drop(&mut self){
  // App owns this unique private preview; never close other browser windows
  // or remove an existing personal profile.
  self.view.take();self.context.take();
  cleanup_owned_profile(&self.profile_root,&self.profile);
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn exact_scopes(){assert!(canonical_page("https://soundcloud.com/fixture-user/likes").is_some());assert!(canonical_page("https://soundcloud.com/user/sets/name").is_some());for u in ["https://evil.example/user/likes","https://soundcloud.com@evil.example/user/likes","https://soundcloud.com/user/likes?secret_token=x","http://soundcloud.com/user/likes","https://soundcloud.com/user/../other/likes","https://soundcloud.com/user/%6cikes","https://soundcloud.com:8443/user/likes","https://soundcloud.com/you/likes"] {assert!(canonical_page(u).is_none(),"{u}");}}
 #[test]fn no_media_or_write(){
  let t="https://soundcloud.com/fixture-user/likes";let c=COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH;
  assert!(!metadata_only_request(t,"https://cf-media.sndcdn.com/track","GET",c));assert!(!metadata_only_request(t,"https://api-v2.soundcloud.com/track/%73tream","GET",c));
  assert!(!metadata_only_request(t,"https://soundcloud.com/anything","GET",COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA));assert!(!metadata_only_request(t,t,"POST",c));assert!(!metadata_only_request(t,"https://third-party.example/track","GET",c));
  assert!(metadata_only_request(t,t,"GET",COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT));
 }
}
