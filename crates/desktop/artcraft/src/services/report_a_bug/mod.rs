//! "Report a Bug": the call to publik, the Help menu and Dock menu entry, and the small window of the page for the
//! time before the sign-in. The page itself is `frontend/apps/artcraft/app/src/report/publik-report.js`.
//!
//! The report carries only what the page shows. Prompts, pictures and names of projects never go into it.

#[cfg(target_os = "macos")]
pub mod publik_dock;

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::multipart::{Form, Part};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent};

use crate::core::windows::main_window::constants::MAIN_WINDOW_NAME;
use crate::services::publik::gate::publik_gate_window::GATE_WINDOW_LABEL;
use crate::services::publik::state::publik_app_info::APP_SLUG;
use crate::version::ARTCRAFT_PUBLIK_VERSION;

/// The id of the menu items.
pub const MENU_ID: &str = "publik-report";
pub const MENU_TITLE: &str = "Report a Bug";
/// The window of the page before the sign-in.
const REPORT_WINDOW_LABEL: &str = "report";
const REPORT_API: &str = "/api/report";

/// The main window must open the page. It asks when it starts and on each event, so a call before it listens is not lost.
static ASKED: AtomicBool = AtomicBool::new(false);

#[derive(serde::Deserialize)]
pub struct Report {
  description: String,
  email: String,
  screenshots: Vec<String>,
}

#[tauri::command]
pub async fn publik_report(report: Report) -> serde_json::Value {
  let url = format!("{}{REPORT_API}", craft_publik::origin());
  let key = craft_publik::credential::read(APP_SLUG).map(|credential| credential.key).filter(|key| key.starts_with("pk_"));
  send(&url, key, report).await.unwrap_or_else(|_| serde_json::json!({ "ok": false }))
}

async fn send(url: &str, key: Option<String>, report: Report) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>> {
  let mut form = Form::new()
    .text("appSlug", APP_SLUG)
    .text("surface", "in_app")
    .text("platform", std::env::consts::OS)
    .text("appVersion", ARTCRAFT_PUBLIK_VERSION)
    .text("description", report.description);
  if !report.email.is_empty() {
    form = form.text("email", report.email);
  }
  for (i, picture) in report.screenshots.iter().take(3).enumerate() {
    let part = Part::bytes(STANDARD.decode(picture)?).file_name(format!("screenshot-{}.jpg", i + 1)).mime_str("image/jpeg")?;
    form = form.part("screenshots", part);
  }
  let mut call = reqwest::Client::new().post(url).timeout(Duration::from_secs(60)).multipart(form);
  if let Some(key) = key {
    call = call.bearer_auth(key);
  }
  Ok(call.send().await?.json().await?)
}

#[derive(serde::Serialize)]
pub struct Info {
  version: &'static str,
  /// A Mac's web view hides the version of macOS and the model.
  os: Option<String>,
}

#[tauri::command]
pub async fn publik_report_info() -> Info {
  #[cfg(target_os = "macos")]
  let os = std::process::Command::new("/usr/sbin/sysctl")
    .args(["-n", "kern.osproductversion", "hw.model"])
    .output()
    .ok()
    .map(|o| format!("macOS {}", String::from_utf8_lossy(&o.stdout).trim().replace('\n', ", ")));
  #[cfg(not(target_os = "macos"))]
  let os = None;
  Info { version: ARTCRAFT_PUBLIK_VERSION, os }
}

/// Must the main window open the page now? True once for each call.
#[tauri::command]
pub fn publik_report_asked() -> bool {
  ASKED.swap(false, SeqCst)
}

/// Opens the page: in the main window, or in its own window while the sign-in window is there (that window stays on
/// top, so the page must too). On its own thread, because the app can still be on its way to its first window.
pub fn open(app: &AppHandle) {
  let app = app.clone();
  std::thread::spawn(move || {
    let there = |label: &str| app.get_webview_window(label).is_some();
    while !there(MAIN_WINDOW_NAME) && !there(GATE_WINDOW_LABEL) {
      std::thread::sleep(Duration::from_millis(100));
    }
    if let Some(window) = app.get_webview_window(REPORT_WINDOW_LABEL) {
      if there(GATE_WINDOW_LABEL) || window.is_visible().unwrap_or(false) {
        let _ = (window.unminimize(), window.show(), window.set_focus());
        let _ = window.eval("PublikReport.openReport()");
        return;
      }
    }
    if !there(GATE_WINDOW_LABEL) {
      ASKED.store(true, SeqCst);
      if let Some(window) = app.get_webview_window(MAIN_WINDOW_NAME) {
        let _ = (window.unminimize(), window.show(), window.set_focus());
      }
      let _ = app.emit_to(MAIN_WINDOW_NAME, "publik-report-open", ());
      return;
    }
    let built = WebviewWindowBuilder::new(&app, REPORT_WINDOW_LABEL, WebviewUrl::App("report.html".into()))
      .title("ArtCraft")
      .inner_size(480.0, 660.0)
      .min_inner_size(360.0, 480.0)
      .always_on_top(true)
      .focused(true)
      .center()
      .build();
    if let Err(err) = built {
      log::error!("report: the window could not open: {:?}", err);
    }
  });
}

/// The page's own window keeps the text while the sign-in window is there, so closing only hides it. It ends with the
/// sign-in window, so that the app still ends with its last window.
pub fn window_event(window: &Window, event: &WindowEvent) {
  let app = window.app_handle();
  match event {
    WindowEvent::CloseRequested { api, .. } if window.label() == REPORT_WINDOW_LABEL && app.get_webview_window(GATE_WINDOW_LABEL).is_some() => {
      api.prevent_close();
      let _ = window.hide();
    }
    WindowEvent::Destroyed if window.label() == GATE_WINDOW_LABEL => {
      if let Some(report) = app.get_webview_window(REPORT_WINDOW_LABEL).filter(|report| !report.is_visible().unwrap_or(true)) {
        let _ = report.destroy();
      }
    }
    _ => {}
  }
}

/// Call it in `setup`, on the main thread. The app menu of the main window adds its own Help item
/// (`setup_main_window`); this adds the item to the menu of the sign-in time, and the Dock menu.
pub fn setup(app: &AppHandle) -> tauri::Result<()> {
  app.on_menu_event(|app, event| {
    if event.id() == MENU_ID {
      open(app)
    }
  });
  #[cfg(target_os = "macos")]
  {
    use tauri::menu::{Menu, MenuItem, HELP_SUBMENU_ID};
    let menu = match app.menu() {
      Some(menu) => menu,
      None => Menu::default(app)?,
    };
    if let Some(help) = menu.get(HELP_SUBMENU_ID).and_then(|help| help.as_submenu().cloned()) {
      help.append(&MenuItem::with_id(app, MENU_ID, MENU_TITLE, true, None::<&str>)?)?;
    }
    app.set_menu(menu)?;

    static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();
    let _ = APP.set(app.clone());
    if !publik_dock::install(|| {
      if let Some(app) = APP.get() {
        open(app)
      }
    }) {
      log::warn!("report: no Dock menu entry");
    }
  }
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::io::{Read, Write};

  /// Takes one call, gives back `answer`, and returns what arrived.
  fn one_call(answer: &'static str) -> (String, std::thread::JoinHandle<String>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}{REPORT_API}", listener.local_addr().unwrap());
    let got = std::thread::spawn(move || {
      let (mut stream, _) = listener.accept().unwrap();
      stream.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
      let (mut all, mut buf) = (Vec::new(), [0u8; 4096]);
      while let Ok(n @ 1..) = stream.read(&mut buf) {
        all.extend_from_slice(&buf[..n]);
      }
      let _ = write!(stream, "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}", answer.len());
      String::from_utf8_lossy(&all).into_owned()
    });
    (url, got)
  }

  #[test]
  fn a_report_carries_the_fields_the_picture_and_the_key() {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let report = || Report { description: "The button does nothing.".into(), email: "a@b.co".into(), screenshots: vec![STANDARD.encode("JPEG")] };
    let (url, got) = one_call(r#"{"ok":true,"statusPath":"/reports/1"}"#);
    let answer = rt.block_on(send(&url, Some("pk_test".into()), report())).unwrap();
    assert_eq!(answer["ok"], true);
    let got = got.join().unwrap();
    assert!(got.starts_with("POST /api/report HTTP/1.1"));
    assert!(got.to_lowercase().contains("authorization: bearer pk_test"));
    for (name, value) in [("appSlug", "artcraft"), ("surface", "in_app"), ("platform", std::env::consts::OS), ("appVersion", ARTCRAFT_PUBLIK_VERSION), ("description", "The button does nothing."), ("email", "a@b.co")] {
      assert!(got.contains(&format!("name=\"{name}\"\r\n\r\n{value}\r\n")), "{name}: {got}");
    }
    assert!(got.contains("name=\"screenshots\"; filename=\"screenshot-1.jpg\"\r\nContent-Type: image/jpeg\r\n\r\nJPEG"));
    // Nobody answers: an error, so the page says that the report was not sent.
    assert!(rt.block_on(send("http://127.0.0.1:1/api/report", None, report())).is_err());
  }
}
