// Trinitas Edu Test — aplikasi kiosk portal pembelajaran SMA Trinitas untuk Linux.
//
// Padanan Rust dari aplikasi macOS (Swift/WKWebView) dan Windows (Electron).
// Memakai GTK 3 + WebKitGTK, dengan layar gerbang, panel Wi-Fi (nmcli),
// mode kiosk, dan penyimpanan sesi terpisah untuk setiap kelas.

use std::cell::{Cell, RefCell};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use fs2::FileExt;
use gtk::gdk;
use gtk::gdk_pixbuf::Pixbuf;
use x11_dl::xlib;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use webkit2gtk::{
    CookieManagerExt, CookiePersistentStorage, DownloadExt, LoadEvent,
    NavigationPolicyDecision, NavigationPolicyDecisionExt, PermissionRequestExt, PolicyDecisionExt,
    PolicyDecisionType, URIRequestExt, UserContentInjectedFrames, UserContentManager,
    UserContentManagerExt, UserScript, UserScriptInjectionTime, WebContext, WebContextExt,
    WebView, WebViewExt, WebsiteDataManager, WebsiteDataManagerExt,
};

// ---------------------------------------------------------------------------
// Konfigurasi aplikasi
// ---------------------------------------------------------------------------

const APP_NAME: &str = "Trinitas Edu Test";
const VERSION: &str = "1.0.0";
const CREDIT: &str = "Johannes Alexander Putra, S.Pd.";
const PASSWORD: &str = "trinitas.mulia";

#[derive(Clone, Copy)]
struct Class {
    id: &'static str,
    short: &'static str,
    label: &'static str,
    host: &'static str,
}

const CLASSES: [Class; 3] = [
    Class { id: "x", short: "X", label: "Kelas 10", host: "192.168.10.250" },
    Class { id: "xi", short: "XI", label: "Kelas 11", host: "192.168.10.251" },
    Class { id: "xii", short: "XII", label: "Kelas 12", host: "192.168.10.252" },
];

fn find_class(id: &str) -> Option<Class> {
    CLASSES.iter().copied().find(|class| class.id == id)
}

fn class_url(class: Class) -> String {
    format!("http://{}", class.host)
}

// ---------------------------------------------------------------------------
// Aset antarmuka (dibundel ke dalam binary)
// ---------------------------------------------------------------------------

const THEME_CSS: &str = include_str!("../ui/theme.css");
const GATE_HTML: &str = include_str!("../ui/gate.html");
const GATE_CSS: &str = include_str!("../ui/gate.css");
const GATE_JS: &str = include_str!("../ui/gate.js");
const WIFI_HTML: &str = include_str!("../ui/wifi.html");
const WIFI_CSS: &str = include_str!("../ui/wifi.css");
const WIFI_JS: &str = include_str!("../ui/wifi.js");
const OFFLINE_HTML: &str = include_str!("../ui/offline.html");
const OFFLINE_CSS: &str = include_str!("../ui/offline.css");
const OFFLINE_JS: &str = include_str!("../ui/offline.js");
const ICON_PNG: &[u8] = include_bytes!("../assets/icon-128.png");

const BRIDGE_JS: &str = r#"
(() => {
  'use strict';
  const TOKEN = "__TOKEN__";
  const pending = new Map();
  let sequence = 0;

  window.__trinitasReply = (id, value) => {
    const resolve = pending.get(id);
    if (!resolve) return;
    pending.delete(id);
    resolve(value === undefined ? null : value);
  };

  const call = (cmd, payload) => new Promise((resolve) => {
    const id = ++sequence;
    pending.set(id, resolve);
    try {
      window.webkit.messageHandlers.trinitas.postMessage(
        JSON.stringify({ token: TOKEN, id, cmd, payload: payload || null })
      );
    } catch {
      pending.delete(id);
      resolve({ ok: false, error: 'Jembatan aplikasi tidak tersedia.' });
      return;
    }
    setTimeout(() => {
      if (!pending.has(id)) return;
      pending.delete(id);
      resolve({ ok: false, error: 'Waktu habis.' });
    }, 45000);
  });

  window.trinitas = {
    gate: {
      state: () => call('gate.state'),
      select: (classId) => call('gate.select', { classId }),
      start: (payload) => call('gate.start', payload),
      confirmFresh: (label, host) => call('gate.confirmFresh', { label, host }),
      wifi: () => call('gate.wifi'),
      minimize: () => call('gate.minimize'),
      quit: () => call('gate.quit')
    },
    wifi: {
      scan: () => call('wifi.scan'),
      connect: (payload) => call('wifi.connect', payload),
      current: () => call('wifi.current'),
      openSettings: () => call('wifi.openSettings'),
      close: () => call('wifi.close')
    },
    portal: {
      retry: () => call('portal.retry'),
      wifi: () => call('portal.wifi'),
      quit: () => call('portal.quit')
    },
    hud: {
      wifi: () => call('hud.wifi'),
      reload: () => call('hud.reload'),
      toggleKiosk: () => call('hud.toggleKiosk'),
      quit: () => call('hud.quit')
    }
  };
})();
"#;

const PORTAL_SCRIPT: &str = r#"
(() => {
  'use strict';
  if (window.__trinitasPortalInstalled) return;
  window.__trinitasPortalInstalled = true;

  const send = (cmd) => {
    try {
      window.webkit.messageHandlers.trinitas.postMessage(
        JSON.stringify({ portal: true, cmd })
      );
    } catch {}
  };

  const installHud = () => {
    if (document.getElementById('__trinitas_hud')) return;
    const host = document.createElement('div');
    host.id = '__trinitas_hud';
    host.style.cssText = 'position:fixed;top:14px;right:14px;z-index:2147483647;display:none;';
    const shadow = host.attachShadow({ mode: 'open' });
    shadow.innerHTML = `
      <style>
        .hud{display:flex;gap:6px;padding:6px;border-radius:12px;background:rgba(17,22,38,.92);
          box-shadow:0 8px 24px rgba(0,0,0,.45);border:1px solid rgba(255,255,255,.12);
          font-family:system-ui,sans-serif}
        button{width:34px;height:34px;border:0;border-radius:8px;background:rgba(255,255,255,.08);
          color:#e7ecf7;font-size:15px;cursor:pointer;display:grid;place-items:center}
        button:hover{background:rgba(77,133,255,.35)}
        button.danger:hover{background:rgba(255,115,115,.35)}
      </style>
      <div class="hud">
        <button data-cmd="wifi" title="Pengaturan Wi-Fi (Ctrl + ,)">&#128246;</button>
        <button data-cmd="reload" title="Muat ulang (Ctrl + R)">&#8635;</button>
        <button data-cmd="toggleKiosk" title="Layar penuh (Ctrl + Shift + F)">&#9974;</button>
        <button class="danger" data-cmd="quit" title="Keluar (Ctrl + C lalu B)">&#x2715;</button>
      </div>`;
    shadow.addEventListener('click', (event) => {
      const button = event.target.closest('button[data-cmd]');
      if (button) send(button.dataset.cmd);
    });
    (document.body || document.documentElement).appendChild(host);
  };

  const boot = () => {
    installHud();
    window.__trinitasSetHud = (show) => {
      const host = document.getElementById('__trinitas_hud');
      if (host) host.style.display = show ? 'block' : 'none';
    };
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', boot, { once: true });
  } else {
    boot();
  }
})();
"#;

// ---------------------------------------------------------------------------
// Folder data, pengaturan, dan log
// ---------------------------------------------------------------------------

fn app_data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_NAME)
}

fn class_dir(class: Class) -> PathBuf {
    app_data_dir().join("classes").join(class.id)
}

fn settings_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

fn log_path() -> PathBuf {
    app_data_dir().join("logs").join("main.log")
}

fn download_dir() -> PathBuf {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."))
}

static LOG_TARGET: OnceLock<PathBuf> = OnceLock::new();

fn init_logging() {
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = LOG_TARGET.set(path);
}

fn write_log(level: &str, message: &str, error: Option<&str>) {
    let line = format!(
        "[{}] [{}] {}{}\n",
        timestamp(),
        level,
        message,
        error.map(|value| format!(" :: {value}")).unwrap_or_default()
    );
    eprintln!("{}", line.trim_end());
    if let Some(target) = LOG_TARGET.get() {
        rotate_log(target);
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(target) {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

fn rotate_log(target: &Path) {
    if let Ok(metadata) = fs::metadata(target) {
        if metadata.len() > 512 * 1024 {
            let _ = fs::rename(target, target.with_extension("log.1"));
        }
    }
}

fn timestamp() -> String {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(value) => value.as_secs().to_string(),
        Err(_) => "0".to_string(),
    }
}

fn log_info(message: &str) {
    write_log("INFO", message, None);
}

fn log_error(message: &str, error: impl std::fmt::Display) {
    write_log("ERROR", message, Some(&error.to_string()));
}

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    #[serde(rename = "lastClass", default)]
    last_class: Option<String>,
}

fn read_settings() -> Settings {
    fs::read_to_string(settings_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn write_settings(settings: &Settings) {
    if let Some(parent) = settings_path().parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(raw) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(settings_path(), raw);
    }
}

fn unique_download_path(directory: &Path, suggested: Option<&str>) -> PathBuf {
    let _ = fs::create_dir_all(directory);
    let name = suggested
        .filter(|value| !value.is_empty())
        .unwrap_or("unduhan")
        .chars()
        .map(|character| {
            if "<>:\"/\\|?*".contains(character) || (character as u32) < 32 {
                '_'
            } else {
                character
            }
        })
        .collect::<String>();
    let mut candidate = directory.join(if name.is_empty() { "unduhan".into() } else { name });
    if !candidate.exists() {
        return candidate;
    }
    let extension = candidate
        .extension()
        .map(|value| format!(".{}", value.to_string_lossy()))
        .unwrap_or_default();
    let stem = candidate
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "unduhan".to_string());
    let mut index = 1;
    loop {
        let next = directory.join(format!("{stem} ({index}){extension}"));
        if !next.exists() {
            candidate = next;
            break;
        }
        index += 1;
    }
    candidate
}

// ---------------------------------------------------------------------------
// Halaman lokal (CSS/JS disisipkan langsung)
// ---------------------------------------------------------------------------

fn style_tag(css: &str) -> String {
    format!("<style>{css}</style>")
}

fn inline_page(html: &str, styles: &[(&str, &str)]) -> String {
    let mut page = html.to_string();
    for (name, css) in styles {
        let tag = format!("<link rel=\"stylesheet\" href=\"{name}\" />");
        page = page.replace(&tag, &style_tag(css));
    }
    page
}

fn bridge(token: &str) -> String {
    format!(
        "<script>{}</script>",
        BRIDGE_JS.replace("__TOKEN__", token)
    )
}

fn gate_page(token: &str) -> String {
    inline_page(
        GATE_HTML,
        &[("theme.css", THEME_CSS), ("gate.css", GATE_CSS)],
    )
    .replace(
        "<script src=\"gate.js\"></script>",
        &format!("{}<script>{GATE_JS}</script>", bridge(token)),
    )
}

fn wifi_page(token: &str) -> String {
    inline_page(
        WIFI_HTML,
        &[("theme.css", THEME_CSS), ("wifi.css", WIFI_CSS)],
    )
    .replace(
        "<script src=\"wifi.js\"></script>",
        &format!("{}<script>{WIFI_JS}</script>", bridge(token)),
    )
}

fn offline_page(token: &str, class: Class, detail: &str) -> String {
    let config = json!({
        "label": class.label,
        "host": class.host,
        "detail": detail,
    });
    let extra = format!(
        "<script>window.__TRINITAS_OFFLINE = {};</script>",
        serde_json::to_string(&config).unwrap_or_else(|_| "{}".into())
    );
    inline_page(
        OFFLINE_HTML,
        &[("theme.css", THEME_CSS), ("offline.css", OFFLINE_CSS)],
    )
    .replace(
        "<script src=\"offline.js\"></script>",
        &format!("{extra}{}<script>{OFFLINE_JS}</script>", bridge(token)),
    )
}

// ---------------------------------------------------------------------------
// Status aplikasi
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Gate,
    Wifi,
    Main,
}

struct LocalWindow {
    window: gtk::Window,
    view: WebView,
    _context: WebContext,
    _manager: UserContentManager,
}

struct MainWindow {
    window: gtk::Window,
    view: WebView,
    _context: WebContext,
    _data: WebsiteDataManager,
    _manager: UserContentManager,
    class: Class,
    loaded: bool,
    offline: bool,
    seq: u64,
}

struct App {
    token: String,
    gate: Option<LocalWindow>,
    wifi: Option<LocalWindow>,
    main: Option<MainWindow>,
    settings: Settings,
    quitting: bool,
    inhibitor: Option<Child>,
    next_seq: u64,
    _lock: Option<File>,
}

fn quit(state: &Rc<RefCell<App>>) {
    log_info("Keluar aplikasi.");
    let mut app = state.borrow_mut();
    if app.quitting {
        return;
    }
    app.quitting = true;
    if let Some(mut child) = app.inhibitor.take() {
        let _ = child.kill();
        let _ = child.wait();
    }
    drop(app);
    std::process::exit(0);
}

fn start_inhibitor(app: &mut App) {
    if app.inhibitor.is_some() {
        return;
    }
    let child = Command::new("systemd-inhibit")
        .arg("--what=idle:sleep")
        .arg(format!("--who={APP_NAME}"))
        .arg("--why=Sesi ujian di portal pembelajaran")
        .arg("--mode=block")
        .arg("sleep")
        .arg("infinity")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Ok(child) = child {
        app.inhibitor = Some(child);
    }
}

// ---------------------------------------------------------------------------
// WebView dan jembatan pesan
// ---------------------------------------------------------------------------

fn apply_window_icon(window: &gtk::Window) {
    if let Ok(pixbuf) = Pixbuf::from_read(std::io::Cursor::new(ICON_PNG)) {
        window.set_icon(Some(&pixbuf));
    }
}


/// Ambil keyboard secara eksklusif (X11) supaya tombol Super/Meta, Alt+Tab,
/// dan pintasan window manager lain tidak bisa keluar dari mode kiosk.
fn x11_display() -> Option<*mut std::ffi::c_void> {
    let display = gdk::Display::default()?;
    let x11_display = display.downcast::<gdkx11::X11Display>().ok()?;
    Some(unsafe {
        gdkx11::ffi::gdk_x11_display_get_xdisplay(x11_display.as_ptr()) as *mut std::ffi::c_void
    })
}

fn window_xid(window: &gtk::Window) -> Option<u64> {
    let gdk_window = window.window()?;
    let x11_window = gdk_window.downcast::<gdkx11::X11Window>().ok()?;
    Some(x11_window.xid() as u64)
}

fn grab_keyboard(window: &gtk::Window) -> bool {
    let display = match x11_display() {
        Some(display) => display,
        None => return false,
    };
    let xid = match window_xid(window) {
        Some(xid) => xid,
        None => return false,
    };
    let xlib = match xlib::Xlib::open() {
        Ok(xlib) => xlib,
        Err(_) => return false,
    };
    let status = unsafe {
        (xlib.XGrabKeyboard)(
            display as *mut xlib::Display,
            xid as xlib::Window,
            xlib::True,
            xlib::GrabModeAsync,
            xlib::GrabModeAsync,
            xlib::CurrentTime,
        )
    };
    if status != xlib::GrabSuccess {
        log_info(&format!("XGrabKeyboard status={status}"));
    }
    status == xlib::GrabSuccess
}

fn ungrab_keyboard() {
    if let (Some(display), Ok(xlib)) = (x11_display(), xlib::Xlib::open()) {
        unsafe {
            (xlib.XUngrabKeyboard)(display as *mut xlib::Display, xlib::CurrentTime);
        }
    }
}

fn grab_window_for(state: &Rc<RefCell<App>>, kind: Kind) -> Option<gtk::Window> {
    let app = state.borrow();
    match kind {
        Kind::Main => app.main.as_ref().map(|main| main.window.clone()),
        Kind::Wifi => app.wifi.as_ref().map(|wifi| wifi.window.clone()),
        Kind::Gate => app.gate.as_ref().map(|gate| gate.window.clone()),
    }
}

fn schedule_grab(state: &Rc<RefCell<App>>, kind: Kind, attempts: u32) {
    if attempts == 0 {
        log_info("Peringatan: keyboard tidak dapat diambil alih; kiosk X11 tidak aktif.");
        return;
    }
    let retry_state = state.clone();
    glib::timeout_add_local(Duration::from_millis(300), move || {
        if let Some(window) = grab_window_for(&retry_state, kind) {
            if !grab_keyboard(&window) {
                schedule_grab(&retry_state, kind, attempts - 1);
            }
        }
        glib::ControlFlow::Break
    });
}

fn grab_for_main(state: &Rc<RefCell<App>>) {
    if let Some(window) = grab_window_for(state, Kind::Main) {
        if !grab_keyboard(&window) {
            log_info("Mengambil alih keyboard setelah jendela tampil…");
            schedule_grab(state, Kind::Main, 8);
        }
    }
}

fn grab_for_wifi(state: &Rc<RefCell<App>>) {
    ungrab_keyboard();
    if let Some(window) = grab_window_for(state, Kind::Wifi) {
        if !grab_keyboard(&window) {
            log_info("Mengambil alih keyboard panel Wi-Fi setelah tampil…");
            schedule_grab(state, Kind::Wifi, 8);
        }
    }
}

fn eval(view: &WebView, script: &str) {
    view.run_javascript(script, None::<&gio::Cancellable>, |_| {});
}

fn view_for<'a>(app: &'a App, kind: Kind) -> Option<&'a WebView> {
    match kind {
        Kind::Gate => app.gate.as_ref().map(|entry| &entry.view),
        Kind::Wifi => app.wifi.as_ref().map(|entry| &entry.view),
        Kind::Main => app.main.as_ref().map(|entry| &entry.view),
    }
}

fn reply(state: &Rc<RefCell<App>>, kind: Kind, id: u64, value: &Value) {
    let app = state.borrow();
    if let Some(view) = view_for(&app, kind) {
        let script = format!(
            "window.__trinitasReply && window.__trinitasReply({}, {});",
            id,
            serde_json::to_string(value).unwrap_or_else(|_| "null".into())
        );
        eval(view, &script);
    }
}

fn reply_ok(state: &Rc<RefCell<App>>, kind: Kind, id: u64) {
    reply(state, kind, id, &json!({ "ok": true }));
}

fn reply_error(state: &Rc<RefCell<App>>, kind: Kind, id: u64, message: &str) {
    reply(state, kind, id, &json!({ "ok": false, "error": message }));
}

fn make_content_manager(
    state: &Rc<RefCell<App>>,
    kind: Kind,
    token: &str,
    inject_portal_script: bool,
) -> UserContentManager {
    let manager = UserContentManager::new();
    manager.register_script_message_handler("trinitas");

    let message_state = state.clone();
    let message_token = token.to_string();
    manager.connect_script_message_received(Some("trinitas"), move |_manager, result| {
        let body = result
            .js_value()
            .map(|value| value.to_string())
            .unwrap_or_default();
        handle_message(&message_state, kind, &message_token, &body);
    });

    if inject_portal_script {
        manager.add_script(&UserScript::new(
            PORTAL_SCRIPT,
            UserContentInjectedFrames::TopFrame,
            UserScriptInjectionTime::Start,
            &[],
            &[],
        ));
    }

    manager
}

fn make_webview(context: &WebContext, manager: &UserContentManager) -> WebView {
    let view = WebView::builder()
        .web_context(context)
        .user_content_manager(manager)
        .build();
    view.set_background_color(&gdk::RGBA::new(5.0 / 255.0, 7.0 / 255.0, 15.0 / 255.0, 1.0));
    view
}

fn allow_scheme(uri: &str) -> bool {
    matches!(
        uri.split(':').next().unwrap_or("").to_ascii_lowercase().as_str(),
        "http" | "https" | "about" | "blob" | "data" | "file"
    )
}

fn open_external(uri: &str) {
    if uri.starts_with("mailto:") || uri.starts_with("tel:") || !allow_scheme(uri) {
        let _ = Command::new("xdg-open").arg(uri).spawn();
    }
}

fn connect_navigation(view: &WebView) {
    let create_view = view.clone();
    view.connect_create(move |_view, action| {
        if let Some(request) = action.request() {
            if let Some(uri) = request.uri() {
                let uri = uri.to_string();
                if allow_scheme(&uri) {
                    create_view.load_uri(&uri);
                } else {
                    open_external(&uri);
                }
            }
        }
        None
    });

    view.connect_decide_policy(|_view, decision, kind| {
        if kind == PolicyDecisionType::NavigationAction {
            if let Some(navigation) = decision.downcast_ref::<NavigationPolicyDecision>() {
                if let Some(request) = navigation.request() {
                    if let Some(uri) = request.uri() {
                        let uri = uri.to_string();
                        if !allow_scheme(&uri) {
                            decision.ignore();
                            open_external(&uri);
                            return true;
                        }
                    }
                }
            }
        }
        false
    });

    view.connect_permission_request(|_view, request| {
        request.deny();
        true
    });
}

// ---------------------------------------------------------------------------
// Jendela gerbang
// ---------------------------------------------------------------------------

fn create_gate(state: &Rc<RefCell<App>>) {
    if let Some(gate) = &state.borrow().gate {
        gate.window.show_all();
        gate.window.present();
        return;
    }

    let (token, html) = {
        let app = state.borrow();
        (app.token.clone(), gate_page(&app.token))
    };

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title(APP_NAME);
    window.set_default_size(600, 720);
    window.set_resizable(false);
    window.set_decorated(false);
    window.set_keep_above(true);
    window.set_position(gtk::WindowPosition::Center);
    apply_window_icon(&window);

    let close_state = state.clone();
    window.connect_delete_event(move |_window, _event| {
        quit(&close_state);
        glib::Propagation::Stop
    });

    let key_state = state.clone();
    window.connect_key_press_event(move |_window, key| {
        let name = key_name(key);
        let modifiers = key.state();
        if name == "f11" || name == "f12" {
            return glib::Propagation::Stop;
        }
        if modifiers.contains(gdk::ModifierType::CONTROL_MASK) && name == "q" {
            quit(&key_state);
        }
        glib::Propagation::Proceed
    });

    let manager = make_content_manager(state, Kind::Gate, &token, false);
    let context = WebContext::new();
    let view = make_webview(&context, &manager);
    view.load_html(&html, None);

    window.add(&view);
    window.show_all();
    view.grab_focus();
    window.present();

    state.borrow_mut().gate = Some(LocalWindow {
        window,
        view,
        _context: context,
        _manager: manager,
    });
}

fn show_gate(state: &Rc<RefCell<App>>) {
    if let Some(gate) = &state.borrow().gate {
        gate.window.show_all();
        gate.window.present();
    }
}

fn hide_gate(state: &Rc<RefCell<App>>) {
    if let Some(gate) = &state.borrow().gate {
        gate.window.hide();
    }
}

// ---------------------------------------------------------------------------
// Dialog konfirmasi sesi baru
// ---------------------------------------------------------------------------

fn confirm_fresh(state: &Rc<RefCell<App>>, label: &str, host: &str) -> bool {
    let parent = state.borrow().gate.as_ref().map(|gate| gate.window.clone());
    let dialog = gtk::MessageDialog::new(
        parent.as_ref(),
        gtk::DialogFlags::MODAL,
        gtk::MessageType::Warning,
        gtk::ButtonsType::None,
        &format!("Hapus data {label}?"),
    );
    dialog.set_title("Konfirmasi Sesi Baru");
    dialog.add_button("Batal", gtk::ResponseType::Cancel);
    dialog.add_button("Lanjutkan", gtk::ResponseType::Accept);
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.set_secondary_text(Some(&format!(
        "Sesi baru {label} akan menghapus local storage, cookie, dan cache portal {host}. \
         Kelas lain tidak terpengaruh. Kamu perlu login ulang di portal."
    )));
    let response = dialog.run();
    dialog.close();
    response == gtk::ResponseType::Accept
}

// ---------------------------------------------------------------------------
// Jendela portal utama
// ---------------------------------------------------------------------------

fn clear_class_data(class: Class) {
    let directory = class_dir(class);
    if directory.exists() {
        if let Err(error) = fs::remove_dir_all(&directory) {
            log_error("Gagal menghapus data kelas", error);
        }
    }
}

fn make_class_context(class: Class) -> Result<(WebContext, WebsiteDataManager), String> {
    let directory = class_dir(class);
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let cookie_file = directory.join("cookies.txt");

    let manager = WebsiteDataManager::builder()
        .base_data_directory(directory.to_string_lossy().as_ref())
        .build();
    if let Some(cookies) = manager.cookie_manager() {
        cookies.set_persistent_storage(
            cookie_file.to_string_lossy().as_ref(),
            CookiePersistentStorage::Text,
        );
    }
    let context = WebContext::builder().website_data_manager(&manager).build();
    Ok((context, manager))
}

fn start_main(
    state: &Rc<RefCell<App>>,
    class: Class,
    keep_data: bool,
) -> Result<(), String> {
    if state.borrow().main.is_some() {
        return Ok(());
    }

    if !keep_data {
        clear_class_data(class);
    }
    let (context, data_manager) = make_class_context(class)?;

    let (token, seq) = {
        let mut app = state.borrow_mut();
        app.next_seq += 1;
        (app.token.clone(), app.next_seq)
    };

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title(&format!("{APP_NAME} — {}", class.label));
    window.set_default_size(1280, 820);
    window.set_decorated(false);
    window.set_keep_above(true);
    window.set_position(gtk::WindowPosition::Center);
    apply_window_icon(&window);

    // Jendela portal tidak boleh ditutup dari window manager.
    // Satu-satunya jalan keluar adalah Ctrl + C lalu B.
    window.connect_delete_event(|_window, _event| glib::Propagation::Stop);

    let manager = make_content_manager(state, Kind::Main, &token, true);
    let view = make_webview(&context, &manager);

    connect_navigation(&view);

    let download_context = context.clone();
    download_context.connect_download_started(|_context, download| {
        if let Some(request) = download.request() {
            let uri = request.uri().map(|value| value.to_string()).unwrap_or_default();
            let name = uri.rsplit('/').next().unwrap_or("unduhan");
            let target = unique_download_path(&download_dir(), Some(name));
            download.set_allow_overwrite(true);
            download.set_destination(target.to_string_lossy().as_ref());
        }
    });

    let loaded_state = state.clone();
    let class_id = class.id.to_string();
    view.connect_load_changed(move |_view, event| {
        if event == LoadEvent::Finished {
            let mut app = loaded_state.borrow_mut();
            if let Some(main) = app.main.as_mut() {
                if main.class.id == class_id && main.seq == seq {
                    main.loaded = true;
                    main.offline = false;
                }
            }
        }
    });

    let failed_state = state.clone();
    view.connect_load_failed(move |_view, _event, _uri, error| {
        let already_offline = failed_state
            .borrow()
            .main
            .as_ref()
            .map(|main| main.offline || main.class.id != class.id || main.seq != seq)
            .unwrap_or(true);
        if !already_offline {
            load_offline(&failed_state, class, &error.message().to_string());
        }
        true
    });

    install_main_keys(state, &view);

    window.add(&view);
    window.show_all();
    window.fullscreen();
    window.present();
    view.grab_focus();
    let focus_view = view.clone();
    glib::idle_add_local(move || {
        focus_view.grab_focus();
        glib::ControlFlow::Break
    });

    {
        let mut app = state.borrow_mut();
        app.main = Some(MainWindow {
            window,
            view: view.clone(),
            _context: context,
            _data: data_manager,
            _manager: manager,
            class,
            loaded: false,
            offline: false,
            seq,
        });
        start_inhibitor(&mut app);
    }

    hide_gate(state);
    close_wifi(state);

    view.load_uri(&class_url(class));
    arm_watchdog(state, class, seq);

    log_info(&format!(
        "Membuka {} ({}) — data {}.",
        class.label,
        class.host,
        if keep_data { "dipertahankan" } else { "baru" }
    ));
    Ok(())
}

fn arm_watchdog(state: &Rc<RefCell<App>>, class: Class, seq: u64) {
    let watchdog_state = state.clone();
    glib::timeout_add_seconds_local(20, move || {
        let pending = {
            let app = watchdog_state.borrow();
            app.main.as_ref().and_then(|main| {
                if main.class.id == class.id && main.seq == seq && !main.loaded && !main.offline {
                    Some(main.class)
                } else {
                    None
                }
            })
        };
        if let Some(class) = pending {
            log_info("Portal belum selesai dimuat; menampilkan halaman offline.");
            load_offline(
                &watchdog_state,
                class,
                "Portal tidak merespons. Periksa koneksi Wi-Fi, lalu coba lagi.",
            );
        }
        glib::ControlFlow::Break
    });
}

fn load_offline(state: &Rc<RefCell<App>>, class: Class, detail: &str) {
    log_info("Menampilkan halaman offline.");
    let token = state.borrow().token.clone();
    let html = offline_page(&token, class, detail);
    let mut app = state.borrow_mut();
    if let Some(main) = app.main.as_mut() {
        main.offline = true;
        main.loaded = true;
        main.view.load_html(&html, None);
    }
}

fn reload_main(state: &Rc<RefCell<App>>) {
    let (view, class, seq) = {
        let mut app = state.borrow_mut();
        let next = app.next_seq + 1;
        app.next_seq = next;
        match app.main.as_mut() {
            Some(main) => {
                main.seq = next;
                main.loaded = false;
                main.offline = false;
                (main.view.clone(), main.class, next)
            }
            None => return,
        }
    };
    view.load_uri(&class_url(class));
    arm_watchdog(state, class, seq);
}

fn focus_main(state: &Rc<RefCell<App>>) {
    let app = state.borrow();
    if let Some(main) = app.main.as_ref() {
        main.window.show_all();
        main.window.present();
    } else if let Some(gate) = app.gate.as_ref() {
        gate.window.show_all();
        gate.window.present();
    }
}

fn key_name(key: &gdk::EventKey) -> String {
    key.keyval()
        .name()
        .map(|value| value.to_string().to_ascii_lowercase())
        .unwrap_or_default()
}

fn install_main_keys(state: &Rc<RefCell<App>>, view: &WebView) {
    let key_state = state.clone();
    let last_ctrl_c: Rc<Cell<Option<Instant>>> = Rc::new(Cell::new(None));
    view.connect_key_press_event(move |_view, key| {
        let name = key_name(key);
        let modifiers = key.state();
        let ctrl = modifiers.contains(gdk::ModifierType::CONTROL_MASK);
        let alt = modifiers.contains(gdk::ModifierType::MOD1_MASK);
        let shift = modifiers.contains(gdk::ModifierType::SHIFT_MASK);

        if name == "f11" || name == "f12" {
            return glib::Propagation::Stop;
        }
        if name.contains("super")
            || name.contains("meta")
            || name == "menu"
            || (alt && name == "tab")
            || (alt && name == "f4")
            || (ctrl && name == "escape")
            || (ctrl && alt && name == "delete")
        {
            return glib::Propagation::Stop;
        }
        if ctrl && shift && ["i", "j", "c"].contains(&name.as_str()) {
            return glib::Propagation::Stop;
        }
        if ctrl && ["w", "n", "p", "s", "o"].contains(&name.as_str()) {
            return glib::Propagation::Stop;
        }
        if name == "f5" || (ctrl && name == "r") {
            reload_main(&key_state);
            return glib::Propagation::Stop;
        }
        if ctrl && name == "comma" {
            open_wifi(&key_state);
            return glib::Propagation::Stop;
        }
        if ctrl && !alt && name == "c" {
            last_ctrl_c.set(Some(Instant::now()));
            return glib::Propagation::Proceed;
        }
        if !alt && name == "b" {
            let recent = last_ctrl_c
                .get()
                .map(|at| at.elapsed() < Duration::from_millis(2500))
                .unwrap_or(false);
            if ctrl || recent {
                last_ctrl_c.set(None);
                quit(&key_state);
            }
        }
        if ctrl && alt && name == "b" {
            quit(&key_state);
        }
        glib::Propagation::Proceed
    });
}

// ---------------------------------------------------------------------------
// Panel Wi-Fi
// ---------------------------------------------------------------------------

fn open_wifi(state: &Rc<RefCell<App>>) {
    let token = state.borrow().token.clone();
    let html = wifi_page(&token);

    if let Some(wifi) = &state.borrow().wifi {
        wifi.view.load_html(&html, None);
        wifi.window.show_all();
        wifi.window.fullscreen();
        wifi.window.present();
        let app = state.borrow();
        if let Some(main) = app.main.as_ref() {
            main.window.hide();
        } else if let Some(gate) = app.gate.as_ref() {
            gate.window.hide();
        }
        drop(app);
        grab_for_wifi(state);
        return;
    }

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_title("Pengaturan Wi-Fi");
    window.set_default_size(900, 700);
    window.set_decorated(false);
    window.set_keep_above(true);
    apply_window_icon(&window);

    let close_state = state.clone();
    window.connect_delete_event(move |_window, _event| {
        close_wifi(&close_state);
        glib::Propagation::Stop
    });

    let manager = make_content_manager(state, Kind::Wifi, &token, false);
    let context = WebContext::new();
    let view = make_webview(&context, &manager);
    view.load_html(&html, None);

    let key_state = state.clone();
    view.connect_key_press_event(move |_view, key| {
        let name = key_name(key);
        let modifiers = key.state();
        if name == "escape" {
            close_wifi(&key_state);
            return glib::Propagation::Stop;
        }
        if name == "f11" || name == "f12" {
            return glib::Propagation::Stop;
        }
        if modifiers.contains(gdk::ModifierType::CONTROL_MASK) && name == "q" {
            close_wifi(&key_state);
            return glib::Propagation::Stop;
        }
        if name == "f11" || name == "f12" {
            return glib::Propagation::Stop;
        }
        if modifiers.contains(gdk::ModifierType::CONTROL_MASK) && name == "q" {
            close_wifi(&key_state);
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });

    window.add(&view);
    window.show_all();
    window.fullscreen();
    window.present();
    view.grab_focus();
    let focus_view = view.clone();
    glib::idle_add_local(move || {
        focus_view.grab_focus();
        glib::ControlFlow::Break
    });

    state.borrow_mut().wifi = Some(LocalWindow {
        window,
        view,
        _context: context,
        _manager: manager,
    });

    let app = state.borrow();
    if let Some(main) = app.main.as_ref() {
        main.window.hide();
    } else if let Some(gate) = app.gate.as_ref() {
        gate.window.hide();
    }
    drop(app);
    grab_for_wifi(state);
}

fn close_wifi(state: &Rc<RefCell<App>>) {
    ungrab_keyboard();
    if let Some(wifi) = &state.borrow().wifi {
        wifi.window.hide();
    }
    focus_main(state);
    if state.borrow().main.is_some() {
        grab_for_main(state);
    }
}

// ---------------------------------------------------------------------------
// Wi-Fi lewat NetworkManager (nmcli)
// ---------------------------------------------------------------------------

struct WifiNetwork {
    ssid: String,
    signal: u32,
    secured: bool,
    enterprise: bool,
    auth: String,
    saved: bool,
    active: bool,
}

fn split_terse(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for character in line.chars() {
        if escaped {
            current.push(character);
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == ':' {
            fields.push(std::mem::take(&mut current));
        } else {
            current.push(character);
        }
    }
    fields.push(current);
    fields
}

fn nmcli(args: &[&str]) -> Result<String, String> {
    let output = Command::new("nmcli")
        .args(args)
        .output()
        .map_err(|error| format!("nmcli tidak tersedia: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if message.is_empty() {
            "Perintah nmcli gagal.".to_string()
        } else {
            message
        })
    }
}

fn current_ssid() -> Option<String> {
    if let Ok(output) = nmcli(&["-t", "-f", "ACTIVE,SSID", "device", "wifi"]) {
        for line in output.lines() {
            let fields = split_terse(line);
            if fields.first().map(String::as_str) == Some("*") {
                if let Some(ssid) = fields.get(1) {
                    if !ssid.is_empty() {
                        return Some(ssid.clone());
                    }
                }
            }
        }
    }
    if let Ok(output) = nmcli(&["-t", "-f", "GENERAL.CONNECTION", "device", "show"]) {
        for line in output.lines() {
            let fields = split_terse(line);
            if fields.len() >= 2 && fields[0] == "GENERAL.CONNECTION" && fields[1] != "--" {
                return Some(fields[1].clone());
            }
        }
    }
    None
}

fn saved_networks() -> Vec<String> {
    let mut saved = Vec::new();
    if let Ok(output) = nmcli(&["-t", "-f", "NAME,TYPE", "connection", "show"]) {
        for line in output.lines() {
            let fields = split_terse(line);
            if fields.len() >= 2 && fields[1] == "802-11-wireless" {
                saved.push(fields[0].clone());
            }
        }
    }
    saved
}

fn scan_wifi() -> Value {
    let output = match nmcli(&[
        "-t",
        "-f",
        "IN-USE,SSID,SIGNAL,SECURITY",
        "device",
        "wifi",
        "list",
        "--rescan",
        "yes",
    ]) {
        Ok(output) => output,
        Err(error) => {
            return json!({
                "ok": false,
                "error": format!(
                    "{error} Pastikan NetworkManager aktif dan adaptor Wi-Fi tersedia."
                ),
            });
        }
    };

    let saved = saved_networks();
    let mut networks: Vec<WifiNetwork> = Vec::new();

    for line in output.lines() {
        let fields = split_terse(line);
        if fields.len() < 4 {
            continue;
        }
        let ssid = fields[1].trim().to_string();
        if ssid.is_empty() {
            continue;
        }
        let signal = fields[2].trim().parse::<u32>().unwrap_or(0);
        let auth = fields[3].trim().to_string();
        let enterprise = auth.contains("802.1X") || auth.contains("802.1x");
        let secured = !auth.is_empty() && auth != "--";
        let active = fields[0].trim() == "*";
        let is_saved = saved.iter().any(|name| name == &ssid);

        if let Some(existing) = networks.iter_mut().find(|item| item.ssid == ssid) {
            if signal > existing.signal {
                existing.signal = signal;
                existing.auth = auth.clone();
                existing.secured = secured;
                existing.enterprise = enterprise;
                existing.saved = existing.saved || is_saved;
                existing.active = existing.active || active;
            }
            continue;
        }

        networks.push(WifiNetwork {
            ssid,
            signal,
            secured,
            enterprise,
            auth,
            saved: is_saved,
            active,
        });
    }

    networks.sort_by(|left, right| right.signal.cmp(&left.signal));
    let current = networks
        .iter()
        .find(|network| network.active)
        .map(|network| network.ssid.clone())
        .or_else(current_ssid);

    let list: Vec<Value> = networks
        .iter()
        .map(|network| {
            json!({
                "ssid": network.ssid,
                "signal": network.signal,
                "secured": network.secured,
                "enterprise": network.enterprise,
                "auth": network.auth,
                "saved": network.saved,
            })
        })
        .collect();

    let count = list.len();
    json!({
        "ok": true,
        "networks": list,
        "currentSsid": current.unwrap_or_else(|| "Tidak terhubung".to_string()),
        "message": if count == 0 {
            "Tidak ada jaringan ditemukan.".to_string()
        } else {
            format!("{count} jaringan ditemukan.")
        },
    })
}

fn connect_wifi(payload: &Value) -> Value {
    let ssid = payload.get("ssid").and_then(Value::as_str).unwrap_or("").trim();
    if ssid.is_empty() {
        return json!({ "ok": false, "error": "Jaringan tidak valid." });
    }
    let password = payload.get("password").and_then(Value::as_str).unwrap_or("");
    let saved = payload.get("saved").and_then(Value::as_bool).unwrap_or(false);
    let secured = payload.get("secured").and_then(Value::as_bool).unwrap_or(true);
    let enterprise = payload
        .get("enterprise")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let auth = payload.get("auth").and_then(Value::as_str).unwrap_or("");

    if enterprise || auth.contains("802.1X") {
        return json!({
            "ok": false,
            "error": "Jaringan enterprise (802.1X) belum didukung di panel ini. Hubungkan lewat pengaturan jaringan Linux.",
        });
    }
    if secured && !saved && password.is_empty() {
        return json!({ "ok": false, "error": format!("Masukkan password untuk {ssid}.") });
    }

    let result = if saved && password.is_empty() {
        nmcli(&["--wait", "30", "connection", "up", "id", ssid])
    } else if secured {
        nmcli(&["--wait", "30", "device", "wifi", "connect", ssid, "password", password])
    } else {
        nmcli(&["--wait", "30", "device", "wifi", "connect", ssid])
    };

    match result {
        Ok(_) => json!({
            "ok": true,
            "currentSsid": current_ssid().unwrap_or_else(|| ssid.to_string()),
            "message": format!("Terhubung ke {ssid}."),
        }),
        Err(error) => json!({ "ok": false, "error": format!("Gagal terhubung: {error}") }),
    }
}

fn open_network_settings() {
    let _ = Command::new("nmcli")
        .args(["radio", "wifi", "on"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    for (program, args) in [
        ("gnome-control-center", vec!["wifi"]),
        ("systemsettings5", vec!["kcm_networkmanagement"]),
        ("nm-connection-editor", vec![]),
        ("xfce4-network-settings", vec![]),
    ] {
        if Command::new(program)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return;
        }
    }
}

fn spawn_wifi_task(state: &Rc<RefCell<App>>, id: u64, payload: Value, is_connect: bool) {
    let (sender, receiver) = glib::MainContext::channel::<Value>(glib::Priority::DEFAULT);
    let reply_state = state.clone();
    receiver.attach(None, move |result| {
        reply(&reply_state, Kind::Wifi, id, &result);
        glib::ControlFlow::Continue
    });
    thread::spawn(move || {
        let result = if is_connect {
            connect_wifi(&payload)
        } else {
            scan_wifi()
        };
        let _ = sender.send(result);
    });
}

// ---------------------------------------------------------------------------
// Penanganan pesan
// ---------------------------------------------------------------------------

fn handle_message(state: &Rc<RefCell<App>>, kind: Kind, token: &str, body: &str) {
    let message: Value = match serde_json::from_str(body) {
        Ok(value) => value,
        Err(_) => return,
    };

    if kind == Kind::Main {
        if message.get("portal").and_then(Value::as_bool) != Some(true) {
            return;
        }
        match message.get("cmd").and_then(Value::as_str).unwrap_or("") {
            "reload" => reload_main(state),
            "wifi" => open_wifi(state),
            _ => {}
        }
        return;
    }

    if message.get("token").and_then(Value::as_str) != Some(token) {
        return;
    }

    let command = message
        .get("cmd")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let id = message.get("id").and_then(Value::as_u64).unwrap_or(0);
    let payload = message.get("payload").cloned().unwrap_or(Value::Null);

    match command.as_str() {
        "gate.state" => {
            let app = state.borrow();
            let last = app
                .settings
                .last_class
                .clone()
                .filter(|value| find_class(value).is_some())
                .unwrap_or_else(|| CLASSES[0].id.to_string());
            let classes: Vec<Value> = CLASSES
                .iter()
                .map(|class| {
                    json!({
                        "id": class.id,
                        "short": class.short,
                        "label": class.label,
                        "host": class.host,
                    })
                })
                .collect();
            drop(app);
            reply(
                state,
                kind,
                id,
                &json!({
                    "appName": APP_NAME,
                    "version": VERSION,
                    "credit": CREDIT,
                    "classes": classes,
                    "lastClass": last,
                }),
            );
        }
        "gate.select" => {
            let class_id = payload
                .get("classId")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if find_class(&class_id).is_none() {
                reply_error(state, kind, id, "Kelas tidak dikenal.");
                return;
            }
            let mut app = state.borrow_mut();
            app.settings.last_class = Some(class_id);
            let settings = Settings {
                last_class: app.settings.last_class.clone(),
            };
            drop(app);
            write_settings(&settings);
            reply_ok(state, kind, id);
        }
        "gate.confirmFresh" => {
            let label = payload
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or("kelas ini");
            let host = payload.get("host").and_then(Value::as_str).unwrap_or("");
            let confirmed = confirm_fresh(state, label, host);
            reply(state, kind, id, &json!({ "ok": confirmed }));
        }
        "gate.start" => {
            let class_id = payload
                .get("classId")
                .and_then(Value::as_str)
                .unwrap_or("");
            let class = match find_class(class_id) {
                Some(class) => class,
                None => {
                    reply_error(state, kind, id, "Kelas tidak dikenal.");
                    return;
                }
            };
            let mode = payload
                .get("mode")
                .and_then(Value::as_str)
                .unwrap_or("keep");
            let keep = mode == "keep";

            if keep {
                let password = payload
                    .get("password")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if password.is_empty() {
                    reply_error(state, kind, id, "Masukkan password terlebih dahulu.");
                    return;
                }
                if password != PASSWORD {
                    reply_error(state, kind, id, "Password salah. Silakan coba lagi.");
                    return;
                }
            }

            {
                let mut app = state.borrow_mut();
                app.settings.last_class = Some(class.id.to_string());
                let settings = Settings {
                    last_class: app.settings.last_class.clone(),
                };
                drop(app);
                write_settings(&settings);
            }

            match start_main(state, class, keep) {
                Ok(()) => reply_ok(state, kind, id),
                Err(error) => {
                    log_error("Gagal membuka portal", &error);
                    show_gate(state);
                    reply_error(state, kind, id, "Gagal membuka portal. Coba lagi.");
                }
            }
        }
        "gate.wifi" => {
            open_wifi(state);
            reply_ok(state, kind, id);
        }
        "gate.minimize" => {
            if let Some(gate) = &state.borrow().gate {
                gate.window.iconify();
            }
            reply_ok(state, kind, id);
        }
        "gate.quit" => quit(state),
        "wifi.scan" => spawn_wifi_task(state, id, Value::Null, false),
        "wifi.connect" => spawn_wifi_task(state, id, payload, true),
        "wifi.current" => {
            let ssid = current_ssid().unwrap_or_else(|| "Tidak terhubung".to_string());
            reply(state, kind, id, &json!({ "ok": true, "ssid": ssid }));
        }
        "wifi.openSettings" => {
            thread::spawn(open_network_settings);
            reply_ok(state, kind, id);
        }
        "wifi.close" => {
            close_wifi(state);
            reply_ok(state, kind, id);
        }
        "portal.retry" => {
            reload_main(state);
            reply_ok(state, kind, id);
        }
        "portal.wifi" => {
            open_wifi(state);
            reply_ok(state, kind, id);
        }
        "hud.wifi" => {
            open_wifi(state);
            reply_ok(state, kind, id);
        }
        "hud.reload" => {
            reload_main(state);
            reply_ok(state, kind, id);
        }
        _ => reply_error(state, kind, id, "Perintah tidak dikenal."),
    }
}

// ---------------------------------------------------------------------------
// Titik masuk
// ---------------------------------------------------------------------------

fn main() {
    let base = app_data_dir();
    let _ = fs::create_dir_all(&base);
    init_logging();

    let lock = OpenOptions::new()
        .create(true)
        .write(true)
        .open(base.join("app.lock"))
        .ok()
        .and_then(|file| {
            if file.try_lock_exclusive().is_ok() {
                Some(file)
            } else {
                None
            }
        });
    if lock.is_none() {
        eprintln!("{APP_NAME} sudah berjalan.");
        return;
    }

    if gtk::init().is_err() {
        log_error("Gagal memulai GTK", "display tidak tersedia");
        return;
    }

    let token = format!(
        "{:x}{:x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_nanos())
            .unwrap_or(0)
    );

    let state = Rc::new(RefCell::new(App {
        token,
        gate: None,
        wifi: None,
        main: None,
        settings: read_settings(),
        quitting: false,
        inhibitor: None,
        next_seq: 0,
        _lock: lock,
    }));

    create_gate(&state);
    gtk::main();
}
