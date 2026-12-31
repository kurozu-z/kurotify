//! User-operated official TuneMyMusic site. This module is a private, temporary
//! browser window, not a transfer implementation. No site scripts are injected;
//! no auth secrets, cookies, tokens, headers, forms, or page content are read.
use raw_window_handle::{HasWindowHandle,RawWindowHandle,Win32WindowHandle,WindowHandle,HandleError};
use std::{cell::{Cell,RefCell},collections::VecDeque,fs,num::NonZeroIsize,path::{Path,PathBuf},rc::{Rc,Weak},sync::Arc,time::{SystemTime,UNIX_EPOCH}};
use webview2_com::{Microsoft::Web::WebView2::Win32::*,WebResourceRequestedEventHandler,WindowCloseRequestedEventHandler,NavigationCompletedEventHandler,NewWindowRequestedEventHandler,take_pwstr};
use windows::{
 core::{w,HSTRING,Interface,PWSTR,BOOL},
 Win32::{
  Foundation::{HWND,HINSTANCE,LPARAM,LRESULT,WPARAM},
  System::{Com::IStream,LibraryLoader::GetModuleHandleW},
  UI::WindowsAndMessaging::{self as wm, WNDCLASSW},
 },
};
use wry::{NewWindowResponse,PermissionResponse,Rect,WebContext,WebView,WebViewBuilder,WebViewBuilderExtWindows,WebViewExtWindows};

const HOME:&str="https://www.tunemymusic.com/";
type Wake=Option<Arc<dyn Fn()+Send+Sync>>;
type Notice=Rc<RefCell<Option<String>>>;
type Origin=Rc<RefCell<String>>;

fn own_domain(host:&str,base:&str)->bool{host==base||host.strip_suffix(base).is_some_and(|p|p.ends_with('.'))}
fn official_host(raw:&str)->Option<String>{
    if raw=="about:blank"{return Some("about:blank".into())}
    if raw.contains('\\')||raw.chars().any(char::is_control){return None}
    // Inspect only the origin for a navigation security decision, never the
    // query string or fragment (which can carry an OAuth authorization code).
    let u=reqwest::Url::parse(raw).ok()?;
    if u.scheme()!="https"||!u.username().is_empty()||u.password().is_some()||u.port().is_some(){return None}
    let h=u.host_str()?.to_ascii_lowercase();
    if own_domain(&h,"tunemymusic.com"){return Some(h)}
    // First-party sign-in origins for official supported platforms.
    const AUTH:&[&str]=&[
      "accounts.spotify.com","login.spotify.com","www.spotify.com",
      "secure.soundcloud.com","soundcloud.com","www.soundcloud.com",
      "appleid.apple.com","account.apple.com","idmsa.apple.com","music.apple.com",
      "connect.deezer.com","www.deezer.com","deezer.com",
      "login.tidal.com","auth.tidal.com","account.tidal.com","tidal.com",
      "www.amazon.com","amazon.com","www.amazon.co.uk","www.amazon.de","www.amazon.fr","www.amazon.ca","www.amazon.co.jp","www.amazon.com.au",
      "www.qobuz.com","account.qobuz.com","auth.qobuz.com","qobuz.com",
      "passport.yandex.com","passport.yandex.ru","id.yandex.ru",
      "www.last.fm","last.fm","www.pandora.com","pandora.com",
      "accounts.beatport.com","www.beatport.com","beatport.com",
      "www.facebook.com","m.facebook.com",
    ];
    if AUTH.contains(&h.as_str()){Some(h)}else{None}
}
fn inform(n:&Notice,w:&Wake,s:&str){
  *n.borrow_mut()=Some(s.into());
  if let Some(w)=w{w();}
}
// Wry defers its new-window callback with PostMessage. Observe only
// WebView2's native user-gesture boolean during the original event, then
// consume it in per-view FIFO order. Never inspect request/auth data here.
const MAX_POPUPS:usize=3;
const MAX_POPUP_DEPTH:u8=3;
#[derive(Default)]
struct GestureQueue{permits:VecDeque<bool>,poisoned:bool}
type PopupGate=Rc<RefCell<GestureQueue>>;
type PopupStack=Rc<RefCell<PopupState>>;
type WeakPopupStack=Weak<RefCell<PopupState>>;
type ExternalPrivate=Rc<Cell<bool>>;
fn new_gate()->PopupGate{Rc::new(RefCell::new(GestureQueue::default()))}
fn record_gesture(gate:&PopupGate,initiated:bool){if let Ok(mut q)=gate.try_borrow_mut(){if q.poisoned{return}if q.permits.len()>=16{q.permits.clear();q.poisoned=true}else{q.permits.push_back(initiated)}}}
fn take_gesture(gate:&PopupGate)->bool{gate.try_borrow_mut().ok().and_then(|mut q|if q.poisoned{None}else{q.permits.pop_front()}).unwrap_or(false)}
fn observe_user_popup(view:&WebView,gate:PopupGate)->Result<(),String>{
 let mut token=0i64;
 unsafe{view.webview().add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(move|_,arg|{
   let mut initiated=BOOL::default();
   let yes=arg.as_ref().is_some_and(|a|a.IsUserInitiated(&mut initiated).is_ok()&&initiated.as_bool());
   record_gesture(&gate,yes);
   Ok(())
 })),&mut token).map_err(|e|e.to_string())?}
 Ok(())
}
fn google_sign_in(raw:&str)->bool{
 reqwest::Url::parse(raw).ok().and_then(|u|u.host_str().map(str::to_owned)).is_some_and(|h|own_domain(&h,"accounts.google.com"))
}
fn blocked_navigation(url:&str,notice:&Notice,wake:&Wake,external:&ExternalPrivate){
 if google_sign_in(url){
   external.set(true);
   inform(notice,wake,"Google requires a standalone browser for sign-in. Use Open TuneMyMusic in private browser; begin a fresh transfer there.");
 }else{
   inform(notice,wake,"External or unverified sign-in navigation blocked. The provider may require a standalone private browser.");
 }
}

fn cleanup_once(root:&Path,profile:&Path)->bool{
 use std::os::windows::fs::MetadataExt;
 const REPARSE_POINT:u32=0x400;
 if !root.is_absolute()||!profile.is_absolute()||profile.parent()!=Some(root)||!profile.file_name().is_some_and(|n|n.to_string_lossy().starts_with("kurotify-tunemymusic-")){return true}
 if !profile.exists(){return true}
 if fs::canonicalize(root).ok().as_deref()!=Some(root)||fs::canonicalize(profile).ok().as_deref()!=Some(profile){return true}
 let Ok(meta)=fs::symlink_metadata(profile)else{return true};
 if !meta.is_dir()||meta.file_attributes()&REPARSE_POINT!=0{return true}
 fs::remove_dir_all(profile).is_ok()
}
fn cleanup(root:&Path,profile:&Path){
 // All views/context have closed; retry transient WebView2 file locks only for
 // our validated unique private directory, without blocking the app UI.
 if cleanup_once(root,profile){return}
 let root=root.to_path_buf();let profile=profile.to_path_buf();
 std::thread::spawn(move||for _ in 0..20 {
   std::thread::sleep(std::time::Duration::from_millis(250));
   if cleanup_once(&root,&profile){break}
 });
}

fn secure_webview(view:&WebView)->Result<(),String>{
 let core=view.webview();
 unsafe{
  // Fail closed: Wry can fall back to regular profiles on an older runtime.
  let profile=core.cast::<ICoreWebView2_13>().map_err(|e|e.to_string())?.Profile().map_err(|e|e.to_string())?;
  let mut private=BOOL::default();
  profile.IsInPrivateModeEnabled(&mut private).map_err(|e|e.to_string())?;
  if !private.as_bool(){return Err("WebView2 did not create an InPrivate profile".into())}
  let privacy=profile.cast::<ICoreWebView2Profile6>().map_err(|e|e.to_string())?;
  privacy.SetIsPasswordAutosaveEnabled(false).map_err(|e|e.to_string())?;
  privacy.SetIsGeneralAutofillEnabled(false).map_err(|e|e.to_string())?;
  core.cast::<ICoreWebView2_8>().map_err(|e|e.to_string())?.SetIsMuted(true).map_err(|e|e.to_string())?;

  // Block every MEDIA request, including worker-origin requests. Extra URL
  // patterns deny familiar audio/stream/CDN paths before any bytes are fetched.
  // These filters do not inspect the actual requests at all: the handler sets
  // a synthetic response for each match without reading URI, headers or body.
  let v22=core.cast::<ICoreWebView2_22>().map_err(|e|format!("All-source WebView2 request filter unavailable: {e}"))?;
  v22.AddWebResourceRequestedFilterWithRequestSourceKinds(&HSTRING::from("*"),COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA,COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL).map_err(|e|e.to_string())?;
  // Google OAuth does not permit developer-controlled embedded user agents.
  // Deny account documents even in subframes/worker contexts, without reading URLs or secrets.
  for p in ["*://accounts.google.com/*","*://*.accounts.google.com/*"] {
    v22.AddWebResourceRequestedFilterWithRequestSourceKinds(&HSTRING::from(p),COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT,COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL).map_err(|e|e.to_string())?;
  }
  let patterns=[
    "*://*media*.sndcdn.com/*","*://*stream*.sndcdn.com/*","*://*audio*.scdn.co/*","*://*audio*.spotifycdn.com/*",
    "*://*.googlevideo.com/*","*://googlevideo.com/*","*://*audio*.itunes.apple.com/*","*://*audio*.apple.com/*",
    "*://*.soundcloud.com/*/stream*","*://*.soundcloud.com/media/*","*://*.soundcloud.com/*/transcodings/*","*://*.soundcloud.com/*/download*",
    "*://*.spotify.com/*/stream*","*://*.spotify.com/*/audio*",
    "*://*/*.mp3*","*://*/*.m4a*","*://*/*.aac*","*://*/*.ogg*","*://*/*.opus*","*://*/*.wav*","*://*/*.flac*","*://*/*.m3u8*","*://*/*.m4s*","*://*/*.mp4*","*://*/*.webm*",
  ];
  for p in patterns {
    v22.AddWebResourceRequestedFilterWithRequestSourceKinds(&HSTRING::from(p),COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL).map_err(|e|e.to_string())?;
  }
  let denial=view.environment().CreateWebResourceResponse(None::<&IStream>,403,&HSTRING::from("Blocked by private preview policy"),&HSTRING::from("Content-Type: text/plain\r\nCache-Control: no-store")).map_err(|e|e.to_string())?;
  let mut token=0i64;
  core.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move|_,arg|{
    if let Some(args)=arg{args.SetResponse(&denial)?;}
    Ok(())
  })),&mut token).map_err(|e|e.to_string())?;
 }
 Ok(())
}

/// A separate native owned login window in the same ephemeral WebView2
/// environment. The origin is in the native window title, not website content.
struct PopupHost(HWND);
impl HasWindowHandle for PopupHost{
 fn window_handle(&self)->Result<WindowHandle<'_>,HandleError>{
  let handle=NonZeroIsize::new(self.0.0 as isize).ok_or(HandleError::Unavailable)?;
  Ok(unsafe{WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(handle)))})
 }
}
unsafe extern "system" fn popup_proc(h:HWND,msg:u32,w:WPARAM,l:LPARAM)->LRESULT{
 if msg==wm::WM_CLOSE { let _=unsafe{wm::ShowWindow(h,wm::SW_HIDE)};return LRESULT(0) }
 unsafe{wm::DefWindowProcW(h,msg,w,l)}
}
impl PopupHost{
 fn new(owner:HWND,origin:&str)->Result<Self,String>{
  let name=w!("KurotifyPrivateMusicLogin");
  unsafe{
   let instance=GetModuleHandleW(None).map_err(|e|e.to_string())?;
   let class=WNDCLASSW{lpfnWndProc:Some(popup_proc),hInstance:HINSTANCE(instance.0),lpszClassName:name,..Default::default()};
   // Repeated registration is harmless; CreateWindowEx uses the existing class.
   wm::RegisterClassW(&class);
   let title=HSTRING::from(format!("TuneMyMusic · Private session · {origin}"));
   let h=wm::CreateWindowExW(wm::WS_EX_TOOLWINDOW,name,&title,wm::WS_OVERLAPPEDWINDOW,wm::CW_USEDEFAULT,wm::CW_USEDEFAULT,740,820,Some(owner),None,Some(HINSTANCE(instance.0)),None).map_err(|e|e.to_string())?;
   Ok(Self(h))
  }
 }
}
struct PrivatePopup { view:Option<WebView>,host:PopupHost,owner:HWND,depth:u8 }
#[derive(Default)]
struct PopupState { windows:Vec<PrivatePopup>,opening:bool,closed:bool }
impl PopupState{
 fn reap(&mut self){
   // Descendants first; a hidden/closed parent must not leave a child alive.
   for i in (0..self.windows.len()).rev(){
     let p=&self.windows[i];
     let owner_visible=p.depth==1||self.windows.iter().any(|v|v.host.0==p.owner&&v.shown());
     if !p.shown()||!owner_visible{self.windows.remove(i);}
   }
 }
 fn clear(&mut self){while let Some(child)=self.windows.pop(){drop(child);}}
}
impl PrivatePopup {
 fn open(owner:HWND,features:wry::NewWindowFeatures,origin:&str,notice:Notice,wake:Wake,stack:WeakPopupStack,depth:u8,external:ExternalPrivate)->Result<Self,String>{
  let host=PopupHost::new(owner,origin)?;
  let h=host.0;
  let n=notice.clone();let w=wake.clone();let x=external.clone();
  let dn=notice.clone();let dw=wake.clone();
  let pn=notice.clone();let pw=wake.clone();let px=external.clone();
  let gate=new_gate();let popup_gate=gate.clone();
  // Do not navigate before SetNewWindow. Use exactly the opener's environment.
  let result=WebViewBuilder::new()
   .with_environment(features.opener.environment)
   .with_incognito(true).with_autoplay(false)
   .with_devtools(false).with_clipboard(false)
   .with_permission_handler(|_|PermissionResponse::Deny)
   .with_download_started_handler(move|_,_|{inform(&dn,&dw,"Download blocked in the private transfer window.");false})
   .with_new_window_req_handler(move|url,features|open_requested_popup(&popup_gate,&stack,h,depth+1,url,features,&pn,&pw,&px))
   .with_navigation_handler(move|url|if let Some(host)=official_host(&url){
     let t=HSTRING::from(format!("TuneMyMusic - Private session - {host}"));let _=unsafe{wm::SetWindowTextW(h,&t)};true
   }else{blocked_navigation(&url,&n,&w,&x);false})
   .build(&host).map_err(|e|e.to_string());
  let view=match result{Ok(view)=>view,Err(e)=>{let _=unsafe{wm::DestroyWindow(host.0)};return Err(e)}};
  if let Err(e)=secure_webview(&view).and_then(|_|observe_user_popup(&view,gate)){drop(view);let _=unsafe{wm::DestroyWindow(host.0)};return Err(e)}
  let mut token=0i64;
  let close_wake=wake.clone();
  if let Err(e)=unsafe{view.webview().add_WindowCloseRequested(&WindowCloseRequestedEventHandler::create(Box::new(move|_,_|{
     let _=wm::ShowWindow(h,wm::SW_HIDE);if let Some(w)=&close_wake{w();}Ok(())
  })),&mut token)}{drop(view);let _=unsafe{wm::DestroyWindow(host.0)};return Err(e.to_string())}
  unsafe{let _=wm::ShowWindow(host.0,wm::SW_SHOW);let _=wm::SetForegroundWindow(host.0);}
  Ok(Self{view:Some(view),host,owner,depth})
 }
 fn shown(&self)->bool{unsafe{wm::IsWindowVisible(self.host.0).as_bool()}}
}
impl Drop for PrivatePopup{
 fn drop(&mut self){self.view.take();let _=unsafe{wm::DestroyWindow(self.host.0)};}
}

fn open_requested_popup(gate:&PopupGate,weak:&WeakPopupStack,owner:HWND,depth:u8,url:String,features:wry::NewWindowFeatures,notice:&Notice,wake:&Wake,external:&ExternalPrivate)->NewWindowResponse{
  // Consume the gesture even on blocked origins; no stale approvals.
  let initiated=take_gesture(gate);
  let Some(host)=official_host(&url)else{blocked_navigation(&url,notice,wake,external);return NewWindowResponse::Deny};
  if !initiated{
    inform(notice,wake,"A background popup was blocked. Click the provider sign-in button yourself, or use a private browser if required.");
    return NewWindowResponse::Deny
  }
  if depth>MAX_POPUP_DEPTH{inform(notice,wake,"Private sign-in popup depth limit reached. Close the extra windows or use a private browser.");return NewWindowResponse::Deny}
  let Some(stack)=weak.upgrade()else{return NewWindowResponse::Deny};
  {
    let Ok(mut s)=stack.try_borrow_mut()else{return NewWindowResponse::Deny};
    s.reap();
    if s.closed||s.opening||s.windows.len()>=MAX_POPUPS||(depth>1&&!s.windows.iter().any(|p|p.host.0==owner&&p.shown())){
       inform(notice,wake,"Close an active private sign-in window before opening another one.");
       return NewWindowResponse::Deny
    }
    s.opening=true;
  }
  // WebView creation may pump messages; do not hold the RefCell borrow.
  let result=PrivatePopup::open(owner,features,&host,notice.clone(),wake.clone(),Rc::downgrade(&stack),depth,external.clone());
  let Ok(mut s)=stack.try_borrow_mut()else{return NewWindowResponse::Deny};
  s.opening=false;
  if s.closed{return NewWindowResponse::Deny}
  match result{
    Ok(child)=>{
      let webview=child.view.as_ref().expect("popup owns its WebView").webview();
      s.windows.push(child);
      NewWindowResponse::Create{webview}
    }
    Err(_)=>{
      inform(notice,wake,"Could not create a private provider sign-in popup. Your provider may require a standalone private browser.");
      NewWindowResponse::Deny
    }
  }
}

pub(super) struct TuneMyMusicPreview {
 view:Option<WebView>, context:Option<WebContext>, root:PathBuf, profile:PathBuf,
 popup:PopupStack, notice:Notice, origin:Origin, loaded:Rc<Cell<bool>>, external:ExternalPrivate,
}
impl TuneMyMusicPreview{
 pub(super) fn start(parent:&impl HasWindowHandle,bounds:Rect,data_dir:&Path,wake:Wake)->Result<Self,String>{
   let handle=parent.window_handle().map_err(|e|e.to_string())?;
   let RawWindowHandle::Win32(h)=handle.as_raw()else{return Err("TuneMyMusic requires a Windows native window".into())};
   let owner=HWND(h.hwnd.get() as *mut _);
   fs::create_dir_all(data_dir).map_err(|e|e.to_string())?;
   let root=fs::canonicalize(data_dir).map_err(|e|e.to_string())?;
   let stamp=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
   let profile=root.join(format!("kurotify-tunemymusic-{}-{stamp}",std::process::id()));
   fs::create_dir(&profile).map_err(|e|e.to_string())?;
   let mut context=WebContext::new(Some(profile.clone()));
   let notice=Rc::new(RefCell::new(None));
   let origin=Rc::new(RefCell::new("www.tunemymusic.com".to_string()));
   let loaded=Rc::new(Cell::new(false));
   let popup:PopupStack=Rc::new(RefCell::new(PopupState::default()));let external:ExternalPrivate=Rc::new(Cell::new(false));let gate=new_gate();
   let ns=notice.clone();let nw=wake.clone();let o=origin.clone();let nx=external.clone();
   let ds=notice.clone();let dw=wake.clone();
   let p=Rc::downgrade(&popup);let ps=notice.clone();let pw=wake.clone();let px=external.clone();let pg=gate.clone();
   let result=(||->Result<WebView,String>{
     let view=WebViewBuilder::new_with_web_context(&mut context)
      .with_url("about:blank").with_bounds(bounds)
      .with_incognito(true).with_autoplay(false)
      .with_additional_browser_args("--autoplay-policy=user-gesture-required --disable-background-networking")
      .with_devtools(false).with_clipboard(false)
      .with_permission_handler(|_|PermissionResponse::Deny)
      .with_download_started_handler(move|_,_|{inform(&ds,&dw,"Downloads are disabled in this private transfer window.");false})
      .with_navigation_handler(move|url|if let Some(h)=official_host(&url){if h!="about:blank"{*o.borrow_mut()=h;}if let Some(w)=&nw{w();}true}else{
        blocked_navigation(&url,&ns,&nw,&nx);false
      })
      .with_new_window_req_handler(move|url,features|open_requested_popup(&pg,&p,owner,1,url,features,&ps,&pw,&px))
      .build_as_child(parent).map_err(|e|e.to_string())?;
     secure_webview(&view)?;observe_user_popup(&view,gate)?;
     // This is normal browser navigation status only, without reading page
     // contents or credentials. IsSuccess distinguishes a failed load.
     let ready=loaded.clone();let ready_wake=wake.clone();
     let n=notice.clone();let w=wake.clone();
     let mut token=0i64;
     unsafe{view.webview().add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move|sender,a|{
       if let (Some(sender),Some(a))=(sender,a) {
        let mut ok=BOOL::default();if a.IsSuccess(&mut ok).is_ok(){
          if ok.as_bool(){
            let mut source=PWSTR::null();
            if sender.Source(&mut source).is_ok(){
              let source=take_pwstr(source);
              if official_host(&source).is_some_and(|h|own_domain(&h,"tunemymusic.com")){ready.set(true);if let Some(w)=&ready_wake{w();}}
            }
          }else{let mut status=COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;if a.WebErrorStatus(&mut status).is_ok()&&status!=COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED{inform(&n,&w,"The official page did not load. Check your connection or reload.");}}
        }
       }
       Ok(())
     })),&mut token).map_err(|e|e.to_string())?}
     // No remote navigation until native privacy and media guards are in place.
     view.load_url(HOME).map_err(|e|e.to_string())?;
     Ok(view)
   })();
   let view=match result{Ok(v)=>v,Err(e)=>{drop(context);cleanup(&root,&profile);return Err(e)}};
   Ok(Self{view:Some(view),context:Some(context),root,profile,popup,notice,origin,loaded,external})
 }
 fn active(&self)->Result<&WebView,String>{self.view.as_ref().ok_or("Private transfer session closed".into())}
 fn reap_popup(&self){if let Ok(mut p)=self.popup.try_borrow_mut(){p.reap();}}
 pub(super) fn set_bounds(&self,bounds:Rect)->Result<(),String>{self.reap_popup();self.active()?.set_bounds(bounds).map_err(|e|e.to_string())}
 pub(super) fn set_visible(&self,visible:bool)->Result<(),String>{
   if !visible{if let Ok(mut p)=self.popup.try_borrow_mut(){p.clear();}}
   self.active()?.set_visible(visible).map_err(|e|e.to_string())
 }
 pub(super) fn back(&self)->Result<(),String>{
   let v=self.active()?.webview();unsafe{let mut can=BOOL::default();v.CanGoBack(&mut can).map_err(|e|e.to_string())?;if can.as_bool(){v.GoBack().map_err(|e|e.to_string())?;}}Ok(())
 }
 pub(super) fn reload(&self)->Result<(),String>{self.active()?.reload().map_err(|e|e.to_string())}
 pub(super) fn homepage_loaded(&self)->bool{self.loaded.get()}
 pub(super) fn current_origin(&self)->String{self.origin.borrow().clone()}
 pub(super) fn private_browser_required(&self)->bool{self.external.get()}
 pub(super) fn take_notice(&self)->Option<String>{self.reap_popup();self.notice.borrow_mut().take()}
}
impl Drop for TuneMyMusicPreview{
 fn drop(&mut self){
  if let Ok(mut p)=self.popup.try_borrow_mut(){p.closed=true;p.clear();}
  self.view.take();self.context.take();cleanup(&self.root,&self.profile);
 }
}

#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn gesture_gate_is_bounded_and_fail_closed(){let gate=new_gate();assert!(!take_gesture(&gate));record_gesture(&gate,true);record_gesture(&gate,false);assert!(take_gesture(&gate));assert!(!take_gesture(&gate));for _ in 0..17{record_gesture(&gate,true);}assert!(!take_gesture(&gate));record_gesture(&gate,true);assert!(!take_gesture(&gate));}
 #[test]fn official_navigation_only(){
  for u in [HOME,"https://app.tunemymusic.com/transfer","https://accounts.spotify.com/authorize?any=not-inspected","https://secure.soundcloud.com/authorize","about:blank"]{assert!(official_host(u).is_some(),"{u}")}
  for u in ["http://www.tunemymusic.com/","https://tunemymusic.com.evil.example/","https://evil.example/","https://tunemymusic.com@evil.example/","https://accounts.spotify.com.evil.example/","https://accounts.google.com/o/oauth2/v2/auth","https://www.tunemymusic.com:8443/","file:///a","data:text/html,example","https://www.tunemymusic.com\\@evil.example"]{assert!(official_host(u).is_none(),"{u}")}
 }
}
