// SPDX-License-Identifier: GPL-3.0-or-later
//! Browser mode (Alt+W, the `plugins.browser` plugin): web pages on WebKitGTK 6.0.
//! WebKit is opened with dlopen on first use, so VVIM neither links nor needs it until then.
//! Pages are WebKitWebViews in `host`, a stack on the window's overlay over the tiles' area;
//! tabs show in the tree's place and the address in the top bar. Privacy defaults follow
//! LibreWolf and Brave (`Policy`, `configure`).

use crate::render::{back, rgb};
use crate::settings::Settings;
use gtk4::cairo::Context;
use gtk4::glib::translate::{FromGlibPtrFull, FromGlibPtrNone, ToGlibPtr, ToGlibPtrMut, from_glib};
use gtk4::prelude::*;
use gtk4::{glib, pango};
use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::{CString, c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use vvim_core::tiles::Rect;

type Obj = *mut glib::gobject_ffi::GObject;
type Ptr = *mut c_void;

/// The WebKitGTK calls that GObject properties and signals can't make.
struct Lib {
    view_type: unsafe extern "C" fn() -> glib::ffi::GType,
    session_new: unsafe extern "C" fn(*const c_char, *const c_char) -> Obj,
    session_ephemeral: unsafe extern "C" fn() -> Obj,
    set_itp: unsafe extern "C" fn(Obj, glib::ffi::gboolean),
    cookie_manager: unsafe extern "C" fn(Obj) -> Obj,
    cookie_policy: unsafe extern "C" fn(Obj, c_int),
    cookie_storage: unsafe extern "C" fn(Obj, *const c_char, c_int),
    load_uri: unsafe extern "C" fn(Obj, *const c_char),
    go_back: unsafe extern "C" fn(Obj),
    go_forward: unsafe extern "C" fn(Obj),
    reload: unsafe extern "C" fn(Obj),
    allow: unsafe extern "C" fn(Obj),
    deny: unsafe extern "C" fn(Obj),
    set_destination: unsafe extern "C" fn(Obj, *const c_char),
    script_new: unsafe extern "C" fn(*const c_char, c_int, c_int, *const *const c_char, *const *const c_char) -> Ptr,
    add_script: unsafe extern "C" fn(Obj, Ptr),
    script_unref: unsafe extern "C" fn(Ptr),
    filter_store_new: unsafe extern "C" fn(*const c_char) -> Obj,
    filter_store_load: unsafe extern "C" fn(Obj, *const c_char, Ptr, Ready, Ptr),
    filter_store_save: unsafe extern "C" fn(Obj, *const c_char, *mut glib::ffi::GBytes, Ptr, Ready, Ptr),
    filter_store_finish_load: unsafe extern "C" fn(Obj, Ptr, *mut *mut glib::ffi::GError) -> Ptr,
    filter_store_finish_save: unsafe extern "C" fn(Obj, Ptr, *mut *mut glib::ffi::GError) -> Ptr,
    add_filter: unsafe extern "C" fn(Obj, Ptr),
    remove_filters: unsafe extern "C" fn(Obj),
    view_settings: unsafe extern "C" fn(Obj) -> Obj,
    view_content: unsafe extern "C" fn(Obj) -> Obj,
    register_handler: unsafe extern "C" fn(Obj, *const c_char, *const c_char) -> glib::ffi::gboolean,
    jsc_to_string: unsafe extern "C" fn(Obj) -> *mut c_char,
    context_type: unsafe extern "C" fn() -> glib::ffi::GType,
    pressure_type: unsafe extern "C" fn() -> glib::ffi::GType,
    pressure_new: unsafe extern "C" fn() -> Ptr,
    pressure_limit: unsafe extern "C" fn(Ptr, u32),
    pressure_kill: unsafe extern "C" fn(Ptr, f64),
    style_new: unsafe extern "C" fn(*const c_char, c_int, c_int, *const *const c_char, *const *const c_char) -> Ptr,
    add_style: unsafe extern "C" fn(Obj, Ptr),
    style_unref: unsafe extern "C" fn(Ptr),
    remove_scripts: unsafe extern "C" fn(Obj),
    remove_styles: unsafe extern "C" fn(Obj),
    history_get: unsafe extern "C" fn(Obj) -> Ptr,
    history_restore: unsafe extern "C" fn(Obj, Ptr),
    history_unref: unsafe extern "C" fn(Ptr),
    bf_list: unsafe extern "C" fn(Obj) -> Obj,
    bf_current: unsafe extern "C" fn(Obj) -> Obj,
    go_to_item: unsafe extern "C" fn(Obj, Obj),
    editing_command: unsafe extern "C" fn(Obj, *const c_char),
    load_html: unsafe extern "C" fn(Obj, *const c_char, *const c_char),
    evaluate: unsafe extern "C" fn(Obj, *const c_char, isize, *const c_char, *const c_char, Ptr, Ready, Ptr),
}

/// GAsyncReadyCallback.
type Ready = Option<unsafe extern "C" fn(Obj, Ptr, Ptr)>;

fn lib() -> Option<&'static Lib> {
    static LIB: OnceLock<Lib> = OnceLock::new();
    if let Some(l) = LIB.get() {
        return Some(l);
    }
    // A miss isn't kept: WebKit installed from VVIM's terminal loads without a restart.
    let l = open_lib()?;
    Some(LIB.get_or_init(|| l))
}

/// A symbol as the fn pointer type it is declared with in `Lib`.
pub(crate) fn cast<T: Copy>(p: Ptr) -> T {
    assert_eq!(std::mem::size_of::<T>(), std::mem::size_of::<Ptr>());
    unsafe { std::mem::transmute_copy(&p) }
}

fn open_lib() -> Option<Lib> {
    // Never closed: WebKit registers GObject types, which can't be unregistered.
    let h = unsafe { libc::dlopen(c"libwebkitgtk-6.0.so.4".as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL) };
    if h.is_null() {
        return None;
    }
    macro_rules! sym {
        ($name:literal) => {{
            let p = unsafe { libc::dlsym(h, concat!($name, "\0").as_ptr().cast()) };
            if p.is_null() {
                return None;
            }
            cast(p)
        }};
    }
    Some(Lib {
        view_type: sym!("webkit_web_view_get_type"),
        session_new: sym!("webkit_network_session_new"),
        session_ephemeral: sym!("webkit_network_session_new_ephemeral"),
        set_itp: sym!("webkit_network_session_set_itp_enabled"),
        cookie_manager: sym!("webkit_network_session_get_cookie_manager"),
        cookie_policy: sym!("webkit_cookie_manager_set_accept_policy"),
        cookie_storage: sym!("webkit_cookie_manager_set_persistent_storage"),
        load_uri: sym!("webkit_web_view_load_uri"),
        go_back: sym!("webkit_web_view_go_back"),
        go_forward: sym!("webkit_web_view_go_forward"),
        reload: sym!("webkit_web_view_reload"),
        allow: sym!("webkit_permission_request_allow"),
        deny: sym!("webkit_permission_request_deny"),
        set_destination: sym!("webkit_download_set_destination"),
        script_new: sym!("webkit_user_script_new"),
        add_script: sym!("webkit_user_content_manager_add_script"),
        script_unref: sym!("webkit_user_script_unref"),
        filter_store_new: sym!("webkit_user_content_filter_store_new"),
        filter_store_load: sym!("webkit_user_content_filter_store_load"),
        filter_store_save: sym!("webkit_user_content_filter_store_save"),
        filter_store_finish_load: sym!("webkit_user_content_filter_store_load_finish"),
        filter_store_finish_save: sym!("webkit_user_content_filter_store_save_finish"),
        add_filter: sym!("webkit_user_content_manager_add_filter"),
        remove_filters: sym!("webkit_user_content_manager_remove_all_filters"),
        view_settings: sym!("webkit_web_view_get_settings"),
        view_content: sym!("webkit_web_view_get_user_content_manager"),
        register_handler: sym!("webkit_user_content_manager_register_script_message_handler"),
        // JavaScriptCore is WebKit's dependency: dlsym finds it through WebKit's handle.
        jsc_to_string: sym!("jsc_value_to_string"),
        context_type: sym!("webkit_web_context_get_type"),
        pressure_type: sym!("webkit_memory_pressure_settings_get_type"),
        pressure_new: sym!("webkit_memory_pressure_settings_new"),
        pressure_limit: sym!("webkit_memory_pressure_settings_set_memory_limit"),
        pressure_kill: sym!("webkit_memory_pressure_settings_set_kill_threshold"),
        style_new: sym!("webkit_user_style_sheet_new"),
        add_style: sym!("webkit_user_content_manager_add_style_sheet"),
        style_unref: sym!("webkit_user_style_sheet_unref"),
        remove_scripts: sym!("webkit_user_content_manager_remove_all_scripts"),
        remove_styles: sym!("webkit_user_content_manager_remove_all_style_sheets"),
        history_get: sym!("webkit_web_view_get_session_state"),
        history_restore: sym!("webkit_web_view_restore_session_state"),
        history_unref: sym!("webkit_web_view_session_state_unref"),
        bf_list: sym!("webkit_web_view_get_back_forward_list"),
        bf_current: sym!("webkit_back_forward_list_get_current_item"),
        go_to_item: sym!("webkit_web_view_go_to_back_forward_list_item"),
        editing_command: sym!("webkit_web_view_execute_editing_command"),
        load_html: sym!("webkit_web_view_load_html"),
        evaluate: sym!("webkit_web_view_evaluate_javascript"),
    })
}

/// WebKitGTK is installed (the plugin can run).
pub fn available() -> bool {
    lib().is_some()
}

fn ptr(o: &impl IsA<glib::Object>) -> Obj {
    o.upcast_ref::<glib::Object>().as_ptr()
}

fn c(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

/// Sets a WebKit property when this WebKit has it with that type (they come and go between versions).
fn set(o: &glib::Object, name: &str, value: impl ToValue) {
    let value = value.to_value();
    if o.find_property(name).is_some_and(|p| p.value_type() == value.type_()) {
        o.set_property_from_value(name, &value);
    }
}

/// What the page signals decide alone, while VVIM may be busy: shared with their handlers.
#[derive(Default)]
struct Policy {
    https: bool,
    strip: bool,
    camera: bool,
    location: bool,
    notifications: bool,
    /// Pages asking for a permission ask the user (else the three switches above decide).
    prompts: bool,
    /// `browser.site_permissions`: answers kept per site.
    sites: String,
    /// Requests waiting for the user: (WebKit's request, kind, site).
    asking: Vec<(glib::Object, &'static str, String)>,
    downloads: PathBuf,
    /// https:// addresses VVIM made from http:// ones: when they fail, the http:// one loads.
    upgraded: HashSet<String>,
    /// Hosts without https: they stay on http://.
    http_ok: HashSet<String>,
    /// Windows pages opened, waiting for their tabs: (id, opener's tab id, page).
    opened: Vec<(u64, u64, gtk4::Widget)>,
}

impl Policy {
    fn rewrite(&mut self, uri: &str) -> Option<String> {
        let up = if self.https { upgrade(uri, &self.http_ok) } else { None };
        let clean = if self.strip { strip(up.as_deref().unwrap_or(uri)) } else { None };
        let upgraded = up.is_some();
        let out = clean.or(up);
        if let Some(o) = out.as_ref().filter(|_| upgraded) {
            self.upgraded.insert(o.clone());
        }
        out
    }
}

fn host_of(uri: &str) -> &str {
    let rest = uri.split_once("://").map_or(uri, |(_, r)| r);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let authority = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    if authority.starts_with('[') { authority.split_inclusive(']').next().unwrap_or(authority) } else { authority.split(':').next().unwrap_or(authority) }
}

/// A kept answer in `browser.site_permissions` (`host kind=allow|deny`, comma separated).
fn remembered(sites: &str, site: &str, kind: &str) -> Option<bool> {
    sites.split(',').find_map(|e| {
        let (who, answer) = e.trim().split_once('=')?;
        (who.split_whitespace().eq([site, kind])).then(|| answer.trim() == "allow")
    })
}

/// `sites` with `site`'s answer for `kind` set (replacing an older one).
pub fn remember(sites: &str, site: &str, kind: &str, allow: bool) -> String {
    let entry = format!("{site} {kind}={}", if allow { "allow" } else { "deny" });
    let others = sites.split(',').map(str::trim).filter(|e| !e.is_empty() && e.split_once('=').is_none_or(|(who, _)| !who.split_whitespace().eq([site, kind])));
    others.chain([entry.as_str()]).collect::<Vec<_>>().join(", ")
}

/// `http://` → `https://` (Brave's and LibreWolf's HTTPS upgrade), except local hosts.
fn upgrade(uri: &str, http_ok: &HashSet<String>) -> Option<String> {
    let rest = uri.strip_prefix("http://")?;
    let host = host_of(uri);
    let local = host == "localhost" || host.ends_with(".local") || host.starts_with("127.") || host.starts_with("10.") || host.starts_with("192.168.") || host == "[::1]";
    (!local && !host.is_empty() && !http_ok.contains(host)).then(|| format!("https://{rest}"))
}

const TRACKING: &[&str] = &["fbclid", "gclid", "dclid", "gbraid", "wbraid", "msclkid", "mc_cid", "mc_eid", "igshid", "yclid", "twclid", "_hsenc", "_hsmi", "mkt_tok", "oly_anon_id", "oly_enc_id", "vero_id", "ref_src"];

/// The address without tracking parameters (Brave's query filter); `None` when it has none.
fn strip(uri: &str) -> Option<String> {
    let (rest, fragment) = uri.split_once('#').map_or((uri, None), |(r, f)| (r, Some(f)));
    let (base, query) = rest.split_once('?')?;
    let kept: Vec<&str> = query
        .split('&')
        .filter(|p| {
            let name = p.split('=').next().unwrap_or("").to_ascii_lowercase();
            !name.starts_with("utm_") && !TRACKING.contains(&name.as_str())
        })
        .collect();
    if kept.len() == query.split('&').count() {
        return None;
    }
    let mut out = base.to_string();
    if !kept.is_empty() {
        out = format!("{out}?{}", kept.join("&"));
    }
    if let Some(f) = fragment {
        out = format!("{out}#{f}");
    }
    Some(out)
}

/// What the search bar loads for `input`: an address as it is, else a search.
pub fn target(input: &str, engine: &str) -> Option<String> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    if input.contains("://") || ["about:", "file:", "data:"].iter().any(|p| input.starts_with(p)) {
        return Some(input.to_string());
    }
    let host = input.split(['/', '?', '#']).next().unwrap_or("");
    if !input.contains(char::is_whitespace) && (host.contains('.') || host.starts_with("localhost")) && !host.starts_with('.') && !host.ends_with('.') {
        let scheme = if host.starts_with("localhost") || host.starts_with("127.") { "http" } else { "https" };
        return Some(format!("{scheme}://{input}"));
    }
    let base = match engine {
        "brave" => "https://search.brave.com/search?q=",
        "startpage" => "https://www.startpage.com/do/search?q=",
        "mojeek" => "https://www.mojeek.com/search?q=",
        _ => "https://duckduckgo.com/?q=",
    };
    Some(format!("{base}{}", glib::Uri::escape_string(input, None, true)))
}

/// Top-frame link clicks, cleaned before they navigate (iframes keep theirs): tracking
/// parameters off, http:// → https:// (reported to VVIM, which falls back to http://).
// shortcut: a host whose https failed is upgraded again on the next click (one failed try each), pass `http_ok` to the script if that bites.
fn links(https: bool, strip: bool) -> String {
    format!(
        r#"(() => {{
  const https = {https}, strip = {strip}, tracking = /^(utm_.*|{tracking})$/i;
  const local = h => h === "localhost" || h.endsWith(".local") || /^(127\.|10\.|192\.168\.)/.test(h) || h === "[::1]";
  const clean = e => {{
    const a = e.target instanceof Element && e.target.closest("a[href]");
    if (!a) return;
    let u;
    try {{ u = new URL(a.href); }} catch {{ return; }}
    let changed = false;
    if (strip) for (const k of [...u.searchParams.keys()]) if (tracking.test(k)) {{ u.searchParams.delete(k); changed = true; }}
    if (https && u.protocol === "http:" && !local(u.hostname)) {{
      u.protocol = "https:";
      changed = true;
      window.webkit.messageHandlers.vvim.postMessage(u.href);
    }}
    if (changed) a.href = u.href;
  }};
  document.addEventListener("click", clean, true);
  document.addEventListener("auxclick", clean, true);
}})();"#,
        tracking = TRACKING.join("|")
    )
}

/// Brave's and LibreWolf's Global Privacy Control signal, for scripts that ask.
const GPC: &str = "Object.defineProperty(Navigator.prototype, 'globalPrivacyControl', { get: () => true, configurable: true });";

/// LibreWolf's resistFingerprinting, the parts a page script can do: the most common WebKit
/// identity (Safari on a Mac, with `SAFARI`), 2 cores, a screen the size of the window.
/// shortcut: time zone, language and fonts still show, and workers see the real cores; spoof them when WebKit gets an API for it.
const RESIST: &str = "(() => {
  const fake = (proto, name, get) => Object.defineProperty(proto, name, { get, configurable: true });
  fake(Navigator.prototype, 'platform', () => 'MacIntel');
  fake(Navigator.prototype, 'hardwareConcurrency', () => 2);
  for (const [name, size] of [['width', 'innerWidth'], ['availWidth', 'innerWidth'], ['height', 'innerHeight'], ['availHeight', 'innerHeight']])
    fake(Screen.prototype, name, () => window[size]);
})();";

const SAFARI: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

/// Canvas reads give a blank image of the same size, as LibreWolf does until you allow a site.
/// shortcut: OffscreenCanvas and WebGL readPixels aren't covered (WebGL is off by default), add them if fingerprinters move there.
const BLANK_CANVAS: &str = "(() => {
  const blank = (c) => Object.assign(document.createElement('canvas'), { width: c.width, height: c.height });
  const { toDataURL, toBlob } = HTMLCanvasElement.prototype;
  HTMLCanvasElement.prototype.toDataURL = function (...a) { return toDataURL.apply(blank(this), a); };
  HTMLCanvasElement.prototype.toBlob = function (...a) { return toBlob.apply(blank(this), a); };
  CanvasRenderingContext2D.prototype.getImageData = function (x, y, w, h) { return new ImageData(Math.abs(w), Math.abs(h)); };
})();";

/// A user script's or style's header (Greasemonkey `==UserScript==`, Stylus `==UserStyle==`).
/// shortcut: GM_* functions (@grant) and Stylus' `@-moz-document` blocks aren't supported; add a GM shim / a domain parser when scripts need them.
#[derive(Debug, Default, PartialEq)]
struct Meta {
    /// WebKit URL patterns (`*://*.example.com/*`); empty: every page.
    allow: Vec<String>,
    block: Vec<String>,
    /// `@run-at document-end` / `document-idle`: after the page is parsed.
    end: bool,
    /// `@noframes`.
    top_only: bool,
}

impl Meta {
    fn parse(source: &str) -> Meta {
        let mut m = Meta::default();
        let header = source.lines().skip_while(|l| !l.contains("==UserScript==") && !l.contains("==UserStyle==")).skip(1).take_while(|l| !l.contains("==/User"));
        for line in header {
            let mut words = line.trim_start_matches(|c: char| c == '/' || c == '*' || c.is_whitespace()).split_whitespace();
            let (Some(tag), value) = (words.next(), words.next().unwrap_or("")) else { continue };
            match tag {
                // Greasemonkey's `*` alone means every page, which WebKit spells as no list.
                "@match" | "@include" if value != "*" && !value.is_empty() => m.allow.push(value.to_string()),
                "@exclude" | "@exclude-match" if !value.is_empty() => m.block.push(value.to_string()),
                "@run-at" => m.end = value != "document-start",
                "@noframes" => m.top_only = true,
                _ => {}
            }
        }
        m
    }
}

/// A NULL-terminated C string list for WebKit (a null pointer when empty).
struct Patterns(Vec<CString>, Vec<*const c_char>);

impl Patterns {
    fn new(list: &[String]) -> Patterns {
        let owned: Vec<CString> = list.iter().map(|p| c(p)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|p| p.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        Patterns(owned, ptrs)
    }

    fn ptr(&self) -> *const *const c_char {
        if self.0.is_empty() { std::ptr::null() } else { self.1.as_ptr() }
    }
}

pub enum Event {
    Title(u64, String),
    Uri(u64, String),
    Progress(u64, f64),
    /// Pages opened windows (`Policy::opened`): their tabs.
    Opened,
    /// A page closed itself (`window.close()`).
    Closed(u64),
    /// A download started, to this file.
    Download(String),
    /// For VVIM's message line.
    Notice(String),
    /// Blocking: the lists are read; their compiled form's name.
    Lists(String),
    /// Blocking: WebKit hasn't compiled these lists yet.
    Convert(String),
    /// Blocking: the lists as WebKit rules, to compile under this name.
    Rules(String, String),
    /// Blocking: the compiled filter (a WebKitUserContentFilter) and its name.
    Blocker(usize, String),
    /// Blocking isn't ready (why, for the message line; empty: it is late): waiting pages load.
    NoBlocker(String),
    /// A page asks for a permission (`Browser::asking`).
    Ask,
}

/// From a worker thread to VVIM.
fn send(notify: fn(Event), e: Event) {
    glib::MainContext::default().invoke(move || notify(e));
}

/// WebKit's answer to loading (`true`) or saving a compiled filter.
struct Pending {
    load: bool,
    key: String,
    notify: fn(Event),
}

unsafe extern "C" fn filter_ready(store: Obj, result: Ptr, data: Ptr) {
    let p = unsafe { Box::from_raw(data.cast::<Pending>()) };
    let Some(lib) = lib() else { return };
    let mut error = std::ptr::null_mut();
    let filter = unsafe { if p.load { (lib.filter_store_finish_load)(store, result, &mut error) } else { (lib.filter_store_finish_save)(store, result, &mut error) } };
    let message = (!error.is_null()).then(|| unsafe { glib::Error::from_glib_full(error) }.to_string());
    (p.notify)(match (filter.is_null(), p.load) {
        (false, _) => Event::Blocker(filter as usize, p.key),
        (true, true) => Event::Convert(p.key),
        (true, false) => Event::NoBlocker(format!("ad blocking: WebKit can't compile the lists ({})", message.unwrap_or_default())),
    });
}

/// Hands a page's news to VVIM once it is free: signals come while VVIM may be in a call.
fn later(notify: fn(Event), e: Event) {
    glib::idle_add_local_once(move || notify(e));
}

pub struct Tab {
    id: u64,
    pub title: String,
    pub uri: String,
    pub progress: f64,
    /// `None`: unloaded (lazy-load) or not shown yet; `uri` loads when it is.
    view: Option<gtk4::Widget>,
    /// Last selected: `browser.live_tabs` keeps the most recent pages loaded.
    shown: Instant,
    /// An unloaded page's back/forward history (WebKitWebViewSessionState), for its next load.
    history: Option<History>,
    /// The tab whose page opened this one: closing this one goes back there.
    opener: Option<u64>,
}

struct History(Ptr);

impl Drop for History {
    fn drop(&mut self) {
        if let Some(lib) = lib() {
            unsafe { (lib.history_unref)(self.0) };
        }
    }
}

pub struct Browser {
    /// Browser mode is on: pages instead of tiles, Vim keys off.
    pub on: bool,
    pub tabs: Vec<Tab>,
    pub current: usize,
    /// The tabs list shows (Alt+B in browser mode); the file tree keeps its own.
    pub tabs_shown: bool,
    /// The search bar being typed in.
    pub address: Option<String>,
    /// The whole address is selected (Ctrl+L, a click): typing replaces it, as in browsers.
    pub address_selected: bool,
    /// Where typing goes in `address` (a byte index).
    pub address_caret: usize,
    pub host: gtk4::Stack,
    session: Option<(glib::Object, bool)>,
    /// The web processes' context, made for its (memory limit in MB, UTC time zone).
    context: Option<(glib::Object, (u32, bool))>,
    policy: Rc<RefCell<Policy>>,
    /// When browser mode was last used, for lazy-load.
    used: Instant,
    restored: bool,
    /// Ad and tracker blocking: WebKit's compiled filter store, and its filter once ready.
    filters: Option<glib::Object>,
    filter: Option<usize>,
    /// Pages to load once blocking is ready (or late), so their ads never load.
    waiting: Option<Vec<(glib::WeakRef<gtk4::Widget>, String)>>,
    tabs_file: PathBuf,
    /// User scripts and styles: `~/.config/vvim/web/`.
    scripts: PathBuf,
    data: PathBuf,
    cache: PathBuf,
    notify: fn(Event),
}

impl Browser {
    pub fn new(host: gtk4::Stack, scripts: PathBuf, tabs_file: PathBuf, data: PathBuf, cache: PathBuf, notify: fn(Event)) -> Browser {
        Browser { on: false, tabs: Vec::new(), current: 0, tabs_shown: true, address: None, address_selected: false, address_caret: 0, host, session: None, context: None, policy: Rc::default(), used: Instant::now(), restored: false, filters: None, filter: None, waiting: None, tabs_file, scripts, data, cache, notify }
    }

    pub fn tab(&self) -> Option<&Tab> {
        self.tabs.get(self.current)
    }

    fn session(&mut self, s: &Settings) -> Option<glib::Object> {
        let private = s.flag("browser.private");
        if let Some((session, _)) = self.session.as_ref().filter(|(_, p)| *p == private) {
            return Some(session.clone());
        }
        let lib = lib()?;
        let raw = if private {
            unsafe { (lib.session_ephemeral)() }
        } else {
            let (data, cache) = (c(&self.data.to_string_lossy()), c(&self.cache.to_string_lossy()));
            unsafe { (lib.session_new)(data.as_ptr(), cache.as_ptr()) }
        };
        if raw.is_null() {
            return None;
        }
        let session = unsafe { glib::Object::from_glib_full(raw) };
        if !private {
            let file = c(&self.data.join("cookies.sqlite").to_string_lossy());
            // WEBKIT_COOKIE_PERSISTENT_STORAGE_SQLITE
            unsafe { (lib.cookie_storage)((lib.cookie_manager)(ptr(&session)), file.as_ptr(), 1) };
        }
        let (policy, notify) = (self.policy.clone(), self.notify);
        session.connect_local("download-started", false, move |args| {
            let policy = policy.clone();
            if let Ok(download) = args[1].get::<glib::Object>() {
                download.connect_local("decide-destination", false, move |args| {
                    let chosen = args[0].get::<glib::Object>().ok().zip(args[1].get::<String>().ok()).map(|(d, name)| {
                        let dir = policy.borrow().downloads.clone();
                        let _ = std::fs::create_dir_all(&dir);
                        let path = free_name(&dir, &name);
                        unsafe { (lib.set_destination)(ptr(&d), c(&path.to_string_lossy()).as_ptr()) };
                        later(notify, Event::Download(path.display().to_string()));
                    });
                    Some(chosen.is_some().to_value())
                });
            }
            None
        });
        self.session = Some((session.clone(), private));
        self.session_policy(s);
        self.block(s);
        Some(session)
    }

    /// What the web processes' context is made with; a change needs a new one (`apply`).
    fn context_key(s: &Settings) -> (u32, bool) {
        (s.num("browser.memory_limit") as u32, s.flag("browser.resist_fingerprinting"))
    }

    fn context(&mut self, s: &Settings) -> Option<glib::Object> {
        let key = Self::context_key(s);
        if let Some((context, _)) = self.context.as_ref().filter(|(_, k)| *k == key) {
            return Some(context.clone());
        }
        let lib = lib()?;
        let pressure = unsafe { (lib.pressure_new)() };
        let mut value = glib::Value::from_type(unsafe { from_glib((lib.pressure_type)()) });
        unsafe {
            (lib.pressure_limit)(pressure, key.0);
            // Above a third of the limit WebKit frees caches, above half harder; at twice it stops the page.
            (lib.pressure_kill)(pressure, 2.0);
            glib::gobject_ffi::g_value_take_boxed(value.to_glib_none_mut().0, pressure);
        }
        let ty: glib::Type = unsafe { from_glib((lib.context_type)()) };
        let mut builder = glib::Object::builder_with_type(ty).property("memory-pressure-settings", value);
        if key.1 {
            builder = builder.property("time-zone-override", "Etc/UTC");
        }
        let context = builder.build();
        self.context = Some((context.clone(), key));
        Some(context)
    }

    /// The user scripts' and styles' file names, sorted.
    pub fn script_names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.scripts)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.ends_with(".user.js") || n.ends_with(".css"))
            .collect();
        names.sort();
        names
    }

    /// A page's scripts and styles: the privacy ones, then the user's that are on.
    fn scripts(&self, lib: &Lib, manager: Obj, s: &Settings) {
        // WEBKIT_USER_CONTENT_INJECT_ALL_FRAMES 0 / _TOP_FRAME 1; _AT_DOCUMENT_START 0 / _END 1.
        let add = |source: &str, top_only: bool, end: bool, allow: &[String], block: &[String]| {
            let source = c(source);
            let (allow, block) = (Patterns::new(allow), Patterns::new(block));
            unsafe {
                let script = (lib.script_new)(source.as_ptr(), top_only.into(), end.into(), allow.ptr(), block.ptr());
                (lib.add_script)(manager, script);
                (lib.script_unref)(script);
            }
        };
        if s.flag("browser.gpc") {
            add(GPC, false, false, &[], &[]);
        }
        if s.flag("browser.resist_fingerprinting") {
            add(RESIST, false, false, &[], &[]);
        }
        if !s.flag("browser.canvas_readback") {
            add(BLANK_CANVAS, false, false, &[], &[]);
        }
        let (https, strip) = (s.flag("browser.https_only"), s.flag("browser.strip_tracking"));
        if https || strip {
            add(&links(https, strip), true, false, &[], &[]);
        }
        for name in self.script_names().into_iter().filter(|n| s.listed_on("browser.scripts_off", n)) {
            let Ok(source) = std::fs::read_to_string(self.scripts.join(&name)) else { continue };
            let m = Meta::parse(&source);
            if name.ends_with(".css") {
                let (css, allow, block) = (c(&source), Patterns::new(&m.allow), Patterns::new(&m.block));
                // WEBKIT_USER_STYLE_LEVEL_USER 1: over the page's own styles.
                unsafe {
                    let sheet = (lib.style_new)(css.as_ptr(), 0, 1, allow.ptr(), block.ptr());
                    (lib.add_style)(manager, sheet);
                    (lib.style_unref)(sheet);
                }
            } else {
                add(&source, m.top_only, m.end, &m.allow, &m.block);
            }
        }
    }

    fn session_policy(&self, s: &Settings) {
        // A session means WebKit is loaded: settings alone never load it.
        if let Some((session, _)) = &self.session
            && let Some(lib) = lib()
        {
            unsafe {
                (lib.set_itp)(ptr(session), s.flag("browser.tracking_prevention").into());
                // WEBKIT_COOKIE_POLICY_ACCEPT_ALWAYS / _NO_THIRD_PARTY
                (lib.cookie_policy)((lib.cookie_manager)(ptr(session)), if s.flag("browser.third_party_cookies") { 0 } else { 2 });
            }
        }
    }

    fn new_view(&mut self, s: &Settings, id: u64) -> Option<gtk4::Widget> {
        let lib = lib()?;
        let session = self.session(s)?;
        let context = self.context(s)?;
        let ty: glib::Type = unsafe { from_glib((lib.view_type)()) };
        let view = glib::Object::builder_with_type(ty).property("network-session", session).property("web-context", context).build();
        configure(&view, s);
        let manager = content_manager(lib, view.upcast_ref());
        self.scripts(lib, manager, s);
        {
            let name = c("vvim");
            if unsafe { (lib.register_handler)(manager, name.as_ptr(), std::ptr::null()) } != 0 {
                let policy = self.policy.clone();
                let manager: glib::Object = unsafe { glib::Object::from_glib_none(manager) };
                manager.connect_local("script-message-received::vvim", false, move |args| {
                    // The script upgraded a link: if its https:// fails, the http:// one loads.
                    if let Ok(value) = args[1].get::<glib::Object>() {
                        let text = unsafe { (lib.jsc_to_string)(ptr(&value)) };
                        if !text.is_null() {
                            let uri = unsafe { glib::GString::from_glib_full(text) };
                            policy.borrow_mut().upgraded.insert(uri.to_string());
                        }
                    }
                    None
                });
            }
        }
        wire(lib, &view, id, &self.policy, self.notify);
        let widget = view.downcast::<gtk4::Widget>().ok()?;
        self.host.add_child(&widget);
        Some(widget)
    }

    /// Starts ad and tracker blocking: lists read (and refreshed) on a thread, then WebKit's
    /// compiled copy, converted first when the lists changed. Pages get it once it is ready.
    fn block(&mut self, s: &Settings) {
        if !s.flag("browser.adblock") || self.filters.is_some() {
            return;
        }
        let Some(lib) = lib() else { return };
        let dir = c(&self.cache.join("filters").to_string_lossy());
        let store = unsafe { (lib.filter_store_new)(dir.as_ptr()) };
        if store.is_null() {
            return;
        }
        self.filters = Some(unsafe { glib::Object::from_glib_full(store) });
        self.waiting = Some(Vec::new());
        let notify = self.notify;
        // A first start downloads and compiles the lists (half a minute): pages don't wait that long.
        glib::timeout_add_local_once(Duration::from_secs(5), move || later(notify, Event::NoBlocker(String::new())));
        let (sources, dir) = (s.text("browser.blocklists").to_string(), self.cache.join("lists"));
        std::thread::spawn(move || {
            let texts = crate::blocklist::lists(&sources, &dir);
            send(notify, if texts.is_empty() { Event::NoBlocker("ad blocking: no filter list could be read (curl, network?)".into()) } else { Event::Lists(crate::blocklist::key(&texts)) });
        });
    }

    fn filter_store(&self, load: bool, key: String, json: Option<String>) {
        let (Some(lib), Some(store)) = (lib(), &self.filters) else { return };
        let id = c(&key);
        let data = Box::into_raw(Box::new(Pending { load, key, notify: self.notify })).cast();
        unsafe {
            match json {
                None => (lib.filter_store_load)(ptr(store), id.as_ptr(), std::ptr::null_mut(), Some(filter_ready), data),
                Some(json) => {
                    let bytes = glib::Bytes::from_owned(json.into_bytes());
                    (lib.filter_store_save)(ptr(store), id.as_ptr(), bytes.to_glib_none().0, std::ptr::null_mut(), Some(filter_ready), data);
                }
            }
        }
    }

    /// An address VVIM loads (search bar, restored and new tabs: always the top frame),
    /// upgraded and without tracking.
    fn clean(&self, uri: &str) -> String {
        self.policy.borrow_mut().rewrite(uri).unwrap_or_else(|| uri.to_string())
    }

    /// Tab `i`'s page, made (and its address loaded) when it isn't.
    fn loaded(&mut self, s: &Settings, i: usize) -> Option<gtk4::Widget> {
        if self.tabs.get(i)?.view.is_none() {
            let id = self.tabs[i].id;
            let view = self.new_view(s, id)?;
            self.tabs[i].view = Some(view.clone());
            self.filter_tab(s, i);
            if let Some(history) = self.tabs[i].history.take().filter(|_| self.waiting.is_none())
                && let Some(lib) = lib()
            {
                // Its history back, then its current page from it (Back and Forward still work).
                let item = unsafe {
                    (lib.history_restore)(ptr(&view), history.0);
                    (lib.bf_current)((lib.bf_list)(ptr(&view)))
                };
                if !item.is_null() {
                    unsafe { (lib.go_to_item)(ptr(&view), item) };
                    return Some(view);
                }
            }
            if !self.tabs[i].uri.is_empty() {
                let uri = self.clean(&self.tabs[i].uri);
                self.load(&view, uri);
            }
        }
        self.tabs[i].view.clone()
    }

    /// Tab `i`'s page gets the blocker unless blocking is off, or off for its site.
    fn filter_tab(&self, s: &Settings, i: usize) {
        let (Some(lib), Some(view)) = (lib(), self.tabs[i].view.as_ref()) else { return };
        let manager = content_manager(lib, view.upcast_ref());
        unsafe { (lib.remove_filters)(manager) };
        if let Some(filter) = self.filter.filter(|_| s.flag("browser.adblock") && s.listed_on("browser.adblock_off", host_of(&self.tabs[i].uri))) {
            unsafe { (lib.add_filter)(manager, filter as Ptr) };
        }
    }

    /// The first permission request waiting for the user: (kind, site).
    pub fn asking(&self) -> Option<(&'static str, String)> {
        self.policy.borrow().asking.first().map(|(_, kind, site)| (*kind, site.clone()))
    }

    /// Answers the first waiting permission request.
    pub fn answer(&mut self, allow: bool) {
        let Some(lib) = lib() else { return };
        let mut p = self.policy.borrow_mut();
        if !p.asking.is_empty() {
            let (request, ..) = p.asking.remove(0);
            unsafe { if allow { (lib.allow)(ptr(&request)) } else { (lib.deny)(ptr(&request)) } };
        }
    }

    /// WebKit's editing command (`Copy`, `Paste`, `SelectAll`) in the current page.
    pub fn edit(&self, command: &str) {
        if let (Some(lib), Some(view)) = (lib(), self.tabs.get(self.current).and_then(|t| t.view.as_ref())) {
            unsafe { (lib.editing_command)(ptr(view), c(command).as_ptr()) };
        }
    }

    /// The current tab's site (host), when it has one.
    pub fn site(&self) -> Option<String> {
        self.tab().map(|t| host_of(&t.uri).to_string()).filter(|h| !h.is_empty())
    }

    /// Loads `uri` in `view`, or once blocking is ready when it is getting ready.
    fn load(&mut self, view: &gtk4::Widget, uri: String) {
        match &mut self.waiting {
            Some(waiting) => waiting.push((view.downgrade(), uri)),
            None => load(view, &uri),
        }
    }

    fn stop_waiting(&mut self) {
        for (view, uri) in self.waiting.take().unwrap_or_default() {
            if let Some(view) = view.upgrade() {
                load(&view, &uri);
            }
        }
    }

    /// Browser mode on; `false` when WebKit isn't installed.
    pub fn show(&mut self, s: &Settings) -> bool {
        if !available() {
            return false;
        }
        self.apply(s);
        if !self.restored {
            self.restored = true;
            if s.flag("browser.restore") && !s.flag("browser.private") {
                for uri in std::fs::read_to_string(&self.tabs_file).unwrap_or_default().lines().filter(|l| !l.is_empty()) {
                    self.push(uri);
                }
            }
        }
        self.on = true;
        self.used = Instant::now();
        if self.tabs.is_empty() {
            self.new_tab(s);
        } else {
            self.select(s, self.current);
        }
        true
    }

    pub fn hide(&mut self) {
        self.on = false;
        self.address = None;
        self.used = Instant::now();
    }

    fn push(&mut self, uri: &str) -> usize {
        self.tabs.push(Tab { id: next_id(), title: String::new(), uri: uri.to_string(), progress: 0.0, view: None, shown: Instant::now(), history: None, opener: None });
        self.tabs.len() - 1
    }

    pub fn select(&mut self, s: &Settings, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        self.current = i;
        self.used = Instant::now();
        self.tabs[i].shown = self.used;
        if let Some(view) = self.loaded(s, i) {
            self.host.set_visible_child(&view);
            if self.address.is_none() {
                view.grab_focus();
            }
        }
        // A pop-up's opener stays loaded: the pop-up answers it (sign-ins).
        let opener = self.tabs[i].opener;
        let mut live: Vec<usize> = (0..self.tabs.len()).filter(|&j| j != i && self.tabs[j].view.is_some() && Some(self.tabs[j].id) != opener).collect();
        live.sort_by_key(|&j| std::cmp::Reverse(self.tabs[j].shown));
        for j in live.into_iter().skip((s.num("browser.live_tabs") as usize).saturating_sub(1)) {
            self.unload_tab(j);
        }
    }

    fn unload_tab(&mut self, i: usize) {
        if let Some(view) = self.tabs[i].view.take() {
            if let Some(lib) = lib() {
                let state = unsafe { (lib.history_get)(ptr(&view)) };
                self.tabs[i].history = (!state.is_null()).then_some(History(state));
            }
            self.host.remove(&view);
        }
        self.tabs[i].progress = 0.0;
    }

    pub fn open(&mut self, s: &Settings, uri: &str) {
        let i = self.push(uri);
        self.select(s, i);
        self.save(s);
    }

    pub fn new_tab(&mut self, s: &Settings) {
        let home = s.text("browser.home").trim().to_string();
        let uri = target(&home, s.text("browser.search")).unwrap_or_default();
        if uri.is_empty() {
            self.address = Some(String::new());
            self.address_caret = 0;
        }
        self.open(s, &uri);
    }

    pub fn close(&mut self, s: &Settings, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if let Some(view) = self.tabs.remove(i).view {
            self.host.remove(&view);
        }
        if self.tabs.is_empty() {
            self.new_tab(s);
            return;
        }
        let current = if self.current > i || self.current >= self.tabs.len() { self.current.saturating_sub(1) } else { self.current };
        self.select(s, current);
        self.save(s);
    }

    /// Ctrl+L or a click on the search bar: this tab's address, selected.
    pub fn edit_address(&mut self) {
        self.address = Some(self.tab().map_or_else(String::new, |t| t.uri.clone()));
        self.address_selected = true;
        self.address_caret = self.address.as_ref().map_or(0, String::len);
    }

    /// The search bar's Enter: an address or a search, in this tab.
    pub fn go(&mut self, s: &Settings, input: &str) {
        self.address = None;
        let Some(uri) = target(input, s.text("browser.search")).map(|u| self.clean(&u)) else { return };
        if self.tabs.is_empty() {
            self.open(s, &uri);
            return;
        }
        self.tabs[self.current].uri = uri.clone();
        let fresh = self.tabs[self.current].view.is_none();
        if let Some(view) = self.loaded(s, self.current) {
            if !fresh {
                self.load(&view, uri);
            }
            view.grab_focus();
        }
    }

    fn call(&self, f: impl FnOnce(&Lib) -> unsafe extern "C" fn(Obj)) {
        if let (Some(lib), Some(view)) = (lib(), self.tab().and_then(|t| t.view.as_ref())) {
            unsafe { f(lib)(ptr(view)) };
        }
    }

    /// Ctrl+= / Ctrl+- / Ctrl+0: this tab's zoom stepped, or back to `browser.zoom`; the new zoom
    /// (the page's own, before VVIM's zoom multiplies it).
    pub fn zoom(&self, step: Option<f64>, s: &Settings) -> Option<f64> {
        let view = self.tab()?.view.as_ref()?;
        let ui = ui_zoom(s);
        let zoom = step.map_or(s.num("browser.zoom"), |d| ((view.property::<f64>("zoom-level") / ui + d) * 10.0).round() / 10.0).clamp(0.3, 3.0);
        set(view.upcast_ref(), "zoom-level", zoom * ui);
        Some(zoom)
    }

    pub fn back(&self) {
        self.call(|l| l.go_back);
    }

    pub fn forward(&self) {
        self.call(|l| l.go_forward);
    }

    pub fn reload(&self) {
        self.call(|l| l.reload);
    }

    /// Settings changed: the shared policy, every page's settings, and the session's.
    pub fn apply(&mut self, s: &Settings) {
        {
            let mut p = self.policy.borrow_mut();
            p.https = s.flag("browser.https_only");
            p.strip = s.flag("browser.strip_tracking");
            p.camera = s.flag("browser.camera");
            p.location = s.flag("browser.location");
            p.notifications = s.flag("browser.notifications");
            p.prompts = s.flag("browser.permission_prompts");
            p.sites = s.text("browser.site_permissions").to_string();
            p.downloads = crate::rice::expand(s.text("browser.downloads"));
        }
        let new_session = self.session.as_ref().is_some_and(|(_, private)| *private != s.flag("browser.private"));
        let new_context = self.context.as_ref().is_some_and(|(_, key)| *key != Self::context_key(s));
        if new_session || new_context {
            // Pages can't change session or context: they reload in the new one.
            self.unload();
            if new_session {
                self.session = None;
            }
            if self.on {
                self.select(s, self.current);
            }
        }
        self.session_policy(s);
        if self.session.is_some() {
            self.block(s);
        }
        if !s.flag("browser.adblock") {
            self.stop_waiting();
        }
        for i in 0..self.tabs.len() {
            let Some(view) = self.tabs[i].view.clone() else { continue };
            configure(view.upcast_ref(), s);
            if let Some(lib) = lib() {
                let manager = content_manager(lib, view.upcast_ref());
                unsafe {
                    (lib.remove_scripts)(manager);
                    (lib.remove_styles)(manager);
                }
                self.scripts(lib, manager, s);
            }
            self.filter_tab(s, i);
        }
    }

    /// Lazy-load: the pages go (their processes with them); tabs keep their addresses and history.
    /// shortcut: unsent form input goes too; WebKit's session state doesn't hold it.
    pub fn unload(&mut self) {
        for i in 0..self.tabs.len() {
            self.unload_tab(i);
        }
    }

    /// Pages are loaded and browser mode has been off for `idle`.
    pub fn idle(&self, idle: Duration) -> bool {
        !self.on && self.used.elapsed() >= idle && self.tabs.iter().any(|t| t.view.is_some())
    }

    /// A page's news; returns what VVIM itself must act on.
    pub fn event(&mut self, s: &Settings, e: Event) -> Option<Event> {
        fn find(tabs: &mut [Tab], id: u64) -> Option<&mut Tab> {
            tabs.iter_mut().find(|t| t.id == id)
        }
        match e {
            Event::Title(id, title) => find(&mut self.tabs, id)?.title = title,
            Event::Uri(id, uri) => {
                let i = self.tabs.iter().position(|t| t.id == id)?;
                let moved = host_of(&self.tabs[i].uri) != host_of(&uri);
                self.tabs[i].uri = uri;
                // shortcut: the switch follows the address as it changes, so a site's first requests may go by the old one's; filter in decide-policy if that shows.
                if moved {
                    self.filter_tab(s, i);
                }
                self.save(s);
            }
            Event::Progress(id, p) => find(&mut self.tabs, id)?.progress = p,
            Event::Opened => {
                let opened = std::mem::take(&mut self.policy.borrow_mut().opened);
                for (id, opener, view) in opened {
                    let at = self.tabs.iter().position(|t| t.id == opener).map_or(self.tabs.len(), |i| i + 1);
                    self.host.add_child(&view);
                    self.tabs.insert(at, Tab { id, title: String::new(), uri: String::new(), progress: 0.0, view: Some(view), shown: Instant::now(), history: None, opener: Some(opener) });
                    // In the editor, the pop-up waits as a tab: it mustn't take the keyboard.
                    if self.on {
                        self.select(s, at);
                    } else if self.current >= at {
                        self.current += 1;
                    }
                }
                self.save(s);
            }
            Event::Closed(id) => {
                let i = self.tabs.iter().position(|t| t.id == id)?;
                let opener = self.tabs[i].opener;
                self.close(s, i);
                if let Some(o) = opener.and_then(|o| self.tabs.iter().position(|t| t.id == o)) {
                    self.select(s, o);
                }
            }
            Event::Lists(key) => self.filter_store(true, key, None),
            Event::Convert(key) => {
                let (sources, dir, notify) = (s.text("browser.blocklists").to_string(), self.cache.join("lists"), self.notify);
                std::thread::spawn(move || {
                    let rules = crate::blocklist::rules(crate::blocklist::lists(&sources, &dir));
                    send(notify, rules.map_or_else(|| Event::NoBlocker("ad blocking: the lists didn't convert".into()), |json| Event::Rules(key, json)));
                });
            }
            Event::Rules(key, json) => self.filter_store(false, key, Some(json)),
            Event::Blocker(filter, key) => {
                self.filter = Some(filter);
                self.apply(s);
                self.stop_waiting();
                // Each list change (and VVIM version) compiles a new ~45 MB copy: the old ones go.
                for entry in std::fs::read_dir(self.cache.join("filters")).into_iter().flatten().flatten() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    if name.starts_with("ContentRuleList-vvim-") && !name.ends_with(&key) {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
            Event::NoBlocker(why) => {
                self.stop_waiting();
                if !why.is_empty() {
                    return Some(Event::Notice(why));
                }
            }
            other => return Some(other),
        }
        None
    }

    /// The tabs' addresses, for `browser.restore`; never in private mode.
    fn save(&self, s: &Settings) {
        if s.flag("browser.restore") && !s.flag("browser.private") {
            let list: Vec<&str> = self.tabs.iter().map(|t| t.uri.as_str()).filter(|u| !u.is_empty()).collect();
            let _ = crate::save_file(&self.tabs_file, list.join("\n"));
        }
    }
}

/// A view for previews (Markdown, HTML): no cookies or storage kept, the browser's page
/// settings, and scripts on (the page is the user's own file; previews scroll with them).
pub fn preview_view(s: &Settings) -> Option<gtk4::Widget> {
    let lib = lib()?;
    let raw = unsafe { (lib.session_ephemeral)() };
    if raw.is_null() {
        return None;
    }
    let session: glib::Object = unsafe { glib::Object::from_glib_full(raw) };
    let ty: glib::Type = unsafe { from_glib((lib.view_type)()) };
    let view = glib::Object::builder_with_type(ty).property("network-session", session).build();
    configure(&view, s);
    if let Some(raw) = Some(unsafe { (lib.view_settings)(ptr(&view)) }).filter(|p| !p.is_null()) {
        let ws: glib::Object = unsafe { glib::Object::from_glib_none(raw) };
        set(&ws, "enable-javascript", true);
    }
    view.downcast::<gtk4::Widget>().ok()
}

/// Shows `html` in `view`, its relative links and pictures read from `base` (a file:// URI).
pub fn load_html(view: &gtk4::Widget, html: &str, base: &str) {
    if let Some(lib) = lib() {
        unsafe { (lib.load_html)(ptr(view), c(html).as_ptr(), c(base).as_ptr()) };
    }
}

/// Runs `script` in `view`'s page, its result unused.
pub fn run_script(view: &gtk4::Widget, script: &str) {
    if let Some(lib) = lib() {
        unsafe { (lib.evaluate)(ptr(view), c(script).as_ptr(), -1, std::ptr::null(), std::ptr::null(), std::ptr::null_mut(), None, std::ptr::null_mut()) };
    }
}

fn load(view: &impl IsA<glib::Object>, uri: &str) {
    if let Some(lib) = lib() {
        unsafe { (lib.load_uri)(ptr(view), c(uri).as_ptr()) };
    }
}

/// A view's WebKitUserContentManager (scripts, filters).
fn content_manager(lib: &Lib, view: &glib::Object) -> Obj {
    unsafe { (lib.view_content)(ptr(view)) }
}

/// The page settings: LibreWolf's defaults where VVIM has no row for them.
/// A page's signals: its news to VVIM (`notify`) as tab `id`, and the policy's answers.
fn wire(lib: &'static Lib, view: &glib::Object, id: u64, policy: &Rc<RefCell<Policy>>, notify: fn(Event)) {
    let pops = policy.clone();
    view.connect_local("web-process-terminated", false, move |args| {
        // WEBKIT_WEB_PROCESS_EXCEEDED_MEMORY_LIMIT
        if unsafe { glib::gobject_ffi::g_value_get_enum(args[1].to_glib_none().0) } == 1 {
            later(notify, Event::Notice("a page was stopped: it used twice the browser's memory limit (Ctrl+R reloads it)".into()));
        }
        None
    });
    for prop in ["title", "uri", "estimated-load-progress"] {
        view.connect_notify_local(Some(prop), move |v, _| {
            let e = match prop {
                "title" => Event::Title(id, v.property::<Option<String>>("title").unwrap_or_default()),
                "uri" => Event::Uri(id, v.property::<Option<String>>("uri").unwrap_or_default()),
                _ => Event::Progress(id, v.property::<f64>("estimated-load-progress")),
            };
            later(notify, e);
        });
    }
    // An upgraded address that fails (no https, a bad certificate): its http:// one.
    for (signal, uri_arg) in [("load-failed", 2), ("load-failed-with-tls-errors", 1)] {
        let (policy, weak) = (policy.clone(), view.downgrade());
        view.connect_local(signal, false, move |args| {
            let failing = args[uri_arg].get::<String>().unwrap_or_default();
            let cancelled = signal == "load-failed" && args[3].get::<glib::Error>().is_ok_and(|e| e.domain().as_str() == "WebKitNetworkError" && e.code() == 302);
            let mut p = policy.borrow_mut();
            let fallback = (!cancelled && p.upgraded.remove(&failing)).then(|| failing.replacen("https://", "http://", 1));
            if let Some(http) = &fallback {
                p.http_ok.insert(host_of(http).to_string());
                let (weak, http) = (weak.clone(), http.clone());
                glib::idle_add_local_once(move || {
                    if let Some(v) = weak.upgrade() {
                        load(&v, &http);
                    }
                });
            }
            Some(fallback.is_some().to_value())
        });
    }
    let policy = policy.clone();
    let weak = view.downgrade();
    view.connect_local("permission-request", false, move |args| {
        let Ok(request) = args[1].get::<glib::Object>() else { return Some(false.to_value()) };
        let mut p = policy.borrow_mut();
        let (kind, global) = match request.type_().name() {
            "WebKitUserMediaPermissionRequest" => ("camera", p.camera),
            "WebKitGeolocationPermissionRequest" => ("location", p.location),
            "WebKitNotificationPermissionRequest" => ("notifications", p.notifications),
            _ => ("", false),
        };
        let site = weak.upgrade().and_then(|v| v.property::<Option<String>>("uri")).map(|u| host_of(&u).to_string()).unwrap_or_default();
        let allow = match remembered(&p.sites, &site, kind) {
            Some(allow) => allow,
            None if p.prompts && !kind.is_empty() => {
                // Kept until the user answers (`Browser::answer`); WebKit waits for it.
                p.asking.push((request, kind, site));
                later(notify, Event::Ask);
                return Some(true.to_value());
            }
            None => global,
        };
        unsafe { if allow { (lib.allow)(ptr(&request)) } else { (lib.deny)(ptr(&request)) } };
        Some(true.to_value())
    });
    // window.open() and target=_blank: a tab whose page keeps its opener, so sign-in
    // pop-ups and school tools (LTI) can answer the page that opened them.
    view.connect_local("create", false, move |args| {
        let parent = args[0].get::<glib::Object>().ok()?;
        // What webkit_web_view_new_with_related_view shares (VVIM sets no website policies); the session and processes follow `related-view`.
        // shortcut: the pop-up shares its opener's content manager, so "ads allowed on" follows whichever of the two changed site last; give it its own manager if that shows.
        let (settings, manager) = unsafe { (glib::Object::from_glib_none((lib.view_settings)(ptr(&parent))), glib::Object::from_glib_none(content_manager(lib, &parent))) };
        let child = glib::Object::builder_with_type(parent.type_()).property("related-view", &parent).property("settings", settings).property("user-content-manager", manager).build();
        let child_id = next_id();
        wire(lib, &child, child_id, &pops, notify);
        let widget = child.downcast::<gtk4::Widget>().ok()?;
        pops.borrow_mut().opened.push((child_id, id, widget.clone()));
        later(notify, Event::Opened);
        Some(widget.to_value())
    });
    view.connect_local("close", false, move |_| {
        later(notify, Event::Closed(id));
        None
    });
}

fn next_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

fn configure(view: &glib::Object, s: &Settings) {
    // The view's `settings` property is write-only: WebKit's getter instead.
    let Some(raw) = lib().map(|lib| unsafe { (lib.view_settings)(ptr(view)) }).filter(|p| !p.is_null()) else { return };
    let ws: glib::Object = unsafe { glib::Object::from_glib_none(raw) };
    set(&ws, "enable-javascript", s.flag("browser.javascript"));
    set(&ws, "enable-webrtc", s.flag("browser.webrtc"));
    set(&ws, "enable-media-stream", s.flag("browser.camera"));
    set(&ws, "javascript-can-open-windows-automatically", s.flag("browser.popups"));
    set(&ws, "media-playback-requires-user-gesture", !s.flag("browser.autoplay"));
    set(&ws, "enable-developer-extras", s.flag("browser.dev_tools"));
    set(&ws, "enable-smooth-scrolling", s.flag("browser.smooth_scroll"));
    set(&ws, "default-font-size", s.num("browser.font_size") as u32);
    set(&ws, "enable-dns-prefetching", s.flag("browser.prefetch"));
    set(&ws, "enable-webgl", s.flag("browser.webgl"));
    set(&ws, "enable-page-cache", s.flag("browser.page_cache"));
    set(&ws, "user-agent", if s.flag("browser.resist_fingerprinting") { SAFARI } else { "" });
    set(view, "zoom-level", s.num("browser.zoom") * ui_zoom(s));
}

/// VVIM's zoom (`ui.scale`): pages follow it, times their own.
fn ui_zoom(s: &Settings) -> f64 {
    s.num("ui.scale") / 100.0
}

/// `dir/name`, or `dir/name (2)`… when taken; `name` is the site's suggestion, so only its file name counts.
fn free_name(dir: &Path, name: &str) -> PathBuf {
    let name = Path::new(name).file_name().map_or_else(|| "download".into(), |n| n.to_string_lossy().into_owned());
    let mut path = dir.join(&name);
    let (stem, ext) = name.split_once('.').map_or((name.as_str(), String::new()), |(s, e)| (s, format!(".{e}")));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    path
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    Tab(usize),
    Close(usize),
    New,
    Address,
    Back,
    Forward,
    Reload,
}

/// The tabs, in the tree's place: its header, rows and colours.
pub fn draw_tabs(cr: &Context, s: &Settings, b: &Browser, r: Rect) -> Vec<(Rect, Hit)> {
    let mut hits = Vec::new();
    cr.rectangle(r.x, r.y, r.w, r.h);
    back(cr, s.color(if crate::chrome::vrex(s) { "colors.window" } else { "colors.bg" }));
    let layout = pangocairo::functions::create_layout(cr);
    let (font, bold) = (crate::tree::ui_font(s, false), crate::tree::ui_font(s, true));
    let header = s.num("tree.header_height");
    let text = |f: &pango::FontDescription, t: &str, colour: u32, x: f64, y: f64, w: f64, h: f64| {
        layout.set_font_description(Some(f));
        layout.set_text(t);
        layout.set_width((w.max(1.0) * pango::SCALE as f64) as i32);
        layout.set_ellipsize(pango::EllipsizeMode::End);
        rgb(cr, colour);
        cr.move_to(x, y + (h - layout.pixel_size().1 as f64) / 2.0);
        pangocairo::functions::show_layout(cr, &layout);
    };
    text(&bold, "tabs", s.color("colors.fg"), r.x + 16.0, r.y, r.w - 60.0, header);
    let plus = Rect { x: r.x + r.w - 40.0, y: r.y + (header - 28.0) / 2.0, w: 28.0, h: 28.0 };
    text(&bold, "+", s.color("colors.add"), plus.x + 9.0, plus.y, 20.0, plus.h);
    hits.push((plus, Hit::New));
    let row_h = s.num("tree.row_height");
    for (i, tab) in b.tabs.iter().enumerate() {
        let y = r.y + header + i as f64 * row_h;
        if y + row_h > r.y + r.h {
            break;
        }
        let row = Rect { x: r.x + 8.0, y, w: r.w - 16.0, h: row_h };
        if i == b.current {
            rgb(cr, s.color("colors.select"));
            cr.rectangle(row.x, row.y, row.w, row.h);
            let _ = cr.fill();
        }
        let name = if !tab.title.is_empty() { tab.title.as_str() } else if !tab.uri.is_empty() { host_of(&tab.uri) } else { "new tab" };
        text(&font, name, s.color("colors.fg"), row.x + 8.0, row.y, row.w - 40.0, row.h);
        if tab.progress > 0.0 && tab.progress < 1.0 {
            rgb(cr, s.color("colors.focus"));
            cr.rectangle(row.x, row.y + row.h - 2.0, row.w * tab.progress, 2.0);
            let _ = cr.fill();
        }
        let close = Rect { x: row.x + row.w - 26.0, y: row.y, w: 26.0, h: row.h };
        hits.push((row, Hit::Tab(i)));
        text(&font, "×", s.color("colors.bar_text"), close.x + 8.0, close.y, 16.0, close.h);
        hits.push((close, Hit::Close(i)));
    }
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn site_permissions_are_kept_and_replaced() {
        let s = remember("", "meet.example", "camera", true);
        assert_eq!(s, "meet.example camera=allow");
        let s = remember(&s, "maps.example", "location", false);
        assert_eq!(remembered(&s, "meet.example", "camera"), Some(true));
        assert_eq!(remembered(&s, "maps.example", "location"), Some(false));
        assert_eq!(remembered(&s, "maps.example", "camera"), None);
        assert_eq!(remember(&s, "meet.example", "camera", false), "maps.example location=deny, meet.example camera=deny");
    }

    #[test]
    fn user_script_headers_become_webkit_lists() {
        let js = "// ==UserScript==\n// @name x\n// @match https://*.example.com/*\n// @include *\n// @exclude https://example.com/login*\n// @run-at document-idle\n// @noframes\n// ==/UserScript==\nalert(1)";
        assert_eq!(Meta::parse(js), Meta { allow: vec!["https://*.example.com/*".into()], block: vec!["https://example.com/login*".into()], end: true, top_only: true });
        let css = "/* ==UserStyle==\n@name dark\n@match *://news.ycombinator.com/*\n==/UserStyle== */\nbody { background: #000 }";
        assert_eq!(Meta::parse(css), Meta { allow: vec!["*://news.ycombinator.com/*".into()], ..Meta::default() });
        assert_eq!(Meta::parse("body {}"), Meta::default());
        assert!(Patterns::new(&[]).ptr().is_null());
    }

    #[test]
    fn the_search_bar_tells_addresses_from_searches() {
        assert_eq!(target("example.com/a b", "brave").unwrap(), "https://search.brave.com/search?q=example.com%2Fa%20b");
        assert_eq!(target("example.com/path?x=1", "duckduckgo").unwrap(), "https://example.com/path?x=1");
        assert_eq!(target("localhost:8000", "duckduckgo").unwrap(), "http://localhost:8000");
        assert_eq!(target("http://plain.org", "").unwrap(), "http://plain.org");
        assert_eq!(target("rust borrow checker", "").unwrap(), "https://duckduckgo.com/?q=rust%20borrow%20checker");
        assert_eq!(target("  ", ""), None);
    }

    #[test]
    fn addresses_lose_tracking_and_gain_https() {
        assert_eq!(strip("https://a.com/p?utm_source=x&id=3&fbclid=y#top").unwrap(), "https://a.com/p?id=3#top");
        assert_eq!(strip("https://a.com/p?gclid=1").unwrap(), "https://a.com/p");
        assert_eq!(strip("https://a.com/p?id=3"), None);
        let mut ok = HashSet::new();
        assert_eq!(upgrade("http://user@a.com:80/x", &ok).unwrap(), "https://user@a.com:80/x");
        assert_eq!(upgrade("http://localhost:3000/", &ok), None);
        assert_eq!(upgrade("https://a.com", &ok), None);
        ok.insert("a.com".into());
        assert_eq!(upgrade("http://a.com/", &ok), None, "a host without https stays on http");
        let mut p = Policy { https: true, strip: true, ..Policy::default() };
        assert_eq!(p.rewrite("http://b.org/?utm_medium=m").unwrap(), "https://b.org/");
        assert!(p.upgraded.contains("https://b.org/"), "its failure finds the http:// one");
    }

    #[test]
    fn downloads_never_overwrite_or_leave_the_folder() {
        let dir = std::env::temp_dir().join(format!("vvim-dl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(free_name(&dir, "../../etc/passwd"), dir.join("passwd"));
        std::fs::write(dir.join("a.tar.gz"), "").unwrap();
        assert_eq!(free_name(&dir, "a.tar.gz"), dir.join("a (2).tar.gz"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
