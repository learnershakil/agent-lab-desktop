//! Live WebKitGTK Multi-Profile Isolation Verification Harness.
//!
//! Spawns a local HTTP test server on `127.0.0.1` and verifies with real
//! `webkit2gtk::WebView` + `WebContext` + `WebsiteDataManager` instances that:
//! 1. Cookies (`HttpOnly` + `document.cookie`), `localStorage`, and `IndexedDB`
//!    are strictly isolated between Agent A and Agent B on the exact same origin.
//! 2. Closing and recreating WebViews across simulated restarts preserves each
//!    agent's independent session on disk.
//! 3. Clearing Agent A wipes only Agent A while leaving Agent B intact.

use std::cell::RefCell;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use agents_lab_desktop_lib::utils::paths::{safe_clear_profile_contents, AppPaths};
use gtk::prelude::*;
use tempfile::TempDir;
use webkit2gtk::{
    gio::Cancellable, glib::TimeSpan, CookieManagerExt, CookiePersistentStorage, LoadEvent,
    SettingsExt, WebContext, WebView, WebViewExt, WebsiteDataManager, WebsiteDataManagerExt,
    WebsiteDataManagerExtManual, WebsiteDataTypes,
};

#[derive(Default)]
struct ServerState {
    last_seen_cookie: Option<String>,
}

fn start_test_http_server() -> (u16, Arc<Mutex<ServerState>>, Arc<AtomicBool>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();

    let state = Arc::new(Mutex::new(ServerState::default()));
    let stop = Arc::new(AtomicBool::new(false));

    let state_srv = state.clone();
    let stop_srv = stop.clone();

    thread::spawn(move || {
        while !stop_srv.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let mut buf = [0u8; 4096];
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first_line = req.lines().next().unwrap_or("");
                    let path = first_line.split_whitespace().nth(1).unwrap_or("/");

                    let cookie_hdr = req
                        .lines()
                        .find(|l| l.to_ascii_lowercase().starts_with("cookie:"))
                        .map(|l| l[7..].trim().to_string());

                    if path.starts_with("/inspect") {
                        state_srv.lock().unwrap().last_seen_cookie = cookie_hdr.clone();
                    }

                    let (extra_headers, body) = if path.starts_with("/login?account=A") {
                        (
                            "Set-Cookie: session_token=TOKEN_A; Path=/; Max-Age=3600; SameSite=Lax\r\n",
                            build_login_html("Account_A"),
                        )
                    } else if path.starts_with("/login?account=B") {
                        (
                            "Set-Cookie: session_token=TOKEN_B; Path=/; Max-Age=3600; SameSite=Lax\r\n",
                            build_login_html("Account_B"),
                        )
                    } else if path.starts_with("/workspace") {
                        ("", build_workspace_html())
                    } else {
                        ("", build_inspect_html(cookie_hdr.as_deref().unwrap_or("")))
                    };

                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\n{extra_headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(resp.as_bytes());
                    let _ = stream.flush();
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });

    (port, state, stop)
}

fn build_workspace_html() -> String {
    r#"<!doctype html>
<html><head><title>WORKSPACE_READY</title></head>
<body style="margin:0;padding:16px;">
  <input id="draft" type="text" value="" />
  <div style="height:2400px;">Tall workspace content</div>
  <script>
    window.__instanceNonce = Math.random().toString(36).slice(2);
    window.readLiveState = () => {
      document.title = 'LIVE:' + JSON.stringify({
        draft: document.getElementById('draft').value,
        scrollY: Math.round(window.scrollY),
        nonce: window.__instanceNonce
      });
    };
  </script>
</body></html>"#
        .into()
}

fn build_login_html(account: &str) -> String {
    format!(
        r#"<!doctype html>
<html><head><title>PENDING</title></head><body>
<script>
(async () => {{
  localStorage.setItem('auth_user', '{account}');
  await new Promise((resolve, reject) => {{
    const req = indexedDB.open('agents_lab_test_db', 1);
    req.onupgradeneeded = () => {{
      const db = req.result;
      if (!db.objectStoreNames.contains('session')) db.createObjectStore('session');
    }};
    req.onsuccess = () => {{
      const tx = req.result.transaction('session', 'readwrite');
      tx.objectStore('session').put('{account}', 'user');
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error);
    }};
    req.onerror = () => reject(req.error);
  }});
  document.title = 'DONE:' + '{account}';
}})();
</script>
</body></html>"#
    )
}

fn build_inspect_html(server_cookie: &str) -> String {
    format!(
        r#"<!doctype html>
<html><head><title>PENDING</title></head><body>
<script>
(async () => {{
  const ls = localStorage.getItem('auth_user') || '';
  const idb = await new Promise((resolve) => {{
    const req = indexedDB.open('agents_lab_test_db', 1);
    req.onupgradeneeded = () => {{
      const db = req.result;
      if (!db.objectStoreNames.contains('session')) db.createObjectStore('session');
    }};
    req.onsuccess = () => {{
      const tx = req.result.transaction('session', 'readonly');
      const get = tx.objectStore('session').get('user');
      get.onsuccess = () => resolve(get.result || '');
      get.onerror = () => resolve('');
    }};
    req.onerror = () => resolve('');
  }});
  document.title = 'STATE:' + JSON.stringify({{
    serverCookie: {server_cookie_json},
    documentCookie: document.cookie || '',
    localStorageUser: ls,
    indexedDbUser: idb
  }});
}})();
</script>
</body></html>"#,
        server_cookie_json = serde_json::to_string(server_cookie).unwrap()
    )
}

fn build_isolated_webview(profile_dir: &Path) -> (gtk::Window, WebView, WebsiteDataManager) {
    let data_manager = WebsiteDataManager::builder()
        .base_cache_directory(profile_dir.to_string_lossy())
        .base_data_directory(profile_dir.to_string_lossy())
        .build();

    let cookie_manager = data_manager
        .cookie_manager()
        .expect("WebsiteDataManager must expose CookieManager");
    cookie_manager.set_persistent_storage(
        &profile_dir.join("cookies").to_string_lossy(),
        CookiePersistentStorage::Text,
    );

    let context = WebContext::builder()
        .website_data_manager(&data_manager)
        .build();

    assert_eq!(
        Path::new(data_manager.base_data_directory().unwrap().as_str()),
        profile_dir
    );

    let webview = WebView::builder().web_context(&context).build();
    if let Some(settings) = WebViewExt::settings(&webview) {
        settings.set_enable_javascript(true);
    }

    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_default_size(300, 200);
    window.add(&webview);
    window.realize();
    webview.realize();

    (window, webview, data_manager)
}

fn pump_ms(ms: u64) {
    let deadline = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < deadline {
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn pump_until<F: Fn() -> bool>(timeout_secs: u64, predicate: F) {
    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    while Instant::now() < deadline {
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
        if predicate() {
            return;
        }
        thread::sleep(Duration::from_millis(15));
    }
    panic!("Timed out waiting for WebKitGTK condition");
}

fn load_and_wait_title_prefix(webview: &WebView, url: &str, prefix: &str) -> String {
    let loaded = Rc::new(RefCell::new(false));
    let loaded_cb = loaded.clone();
    let sig = webview.connect_load_changed(move |_, evt| {
        if evt == LoadEvent::Finished {
            *loaded_cb.borrow_mut() = true;
        }
    });

    webview.load_uri(url);
    pump_until(10, || *loaded.borrow());
    webview.disconnect(sig);

    pump_until(10, || {
        webview
            .title()
            .is_some_and(|t| t.as_str().starts_with(prefix))
    });

    webview
        .title()
        .map(|t| t.as_str()[prefix.len()..].to_string())
        .unwrap_or_default()
}

fn main() {
    gtk::init().expect("GTK init failed (requires DISPLAY or WAYLAND_DISPLAY)");

    let tmp = TempDir::new().unwrap();
    let paths = AppPaths::initialize(tmp.path().to_path_buf()).unwrap();
    let dir_a = paths.ensure_profile_dir("agent_profile_A").unwrap();
    let dir_b = paths.ensure_profile_dir("agent_profile_B").unwrap();

    let (port, srv_state, stop_flag) = start_test_http_server();
    let base_url = format!("http://127.0.0.1:{port}");

    // 1. Open Agent A and log into Account_A
    {
        let (win_a, wv_a, _) = build_isolated_webview(&dir_a);
        let done_a =
            load_and_wait_title_prefix(&wv_a, &format!("{base_url}/login?account=A"), "DONE:");
        assert_eq!(done_a, "Account_A");
        pump_ms(600);
        win_a.close();
    }

    // 2. Open Agent B on exact same origin: must be completely logged out
    {
        let (win_b, wv_b, _) = build_isolated_webview(&dir_b);
        let state_b_raw =
            load_and_wait_title_prefix(&wv_b, &format!("{base_url}/inspect"), "STATE:");
        let state_b: serde_json::Value = serde_json::from_str(&state_b_raw).unwrap();
        assert_eq!(
            state_b["serverCookie"], "",
            "Agent B leaked Agent A's HTTP cookie!"
        );
        assert_eq!(
            state_b["documentCookie"], "",
            "Agent B leaked document.cookie!"
        );
        assert_eq!(
            state_b["localStorageUser"], "",
            "Agent B leaked localStorage!"
        );
        assert_eq!(state_b["indexedDbUser"], "", "Agent B leaked IndexedDB!");

        // Log Agent B into Account_B
        let done_b =
            load_and_wait_title_prefix(&wv_b, &format!("{base_url}/login?account=B"), "DONE:");
        assert_eq!(done_b, "Account_B");
        pump_ms(600);
        win_b.close();
    }

    // 3. Reopen fresh WebViews (simulating app restart) for Agent A and Agent B
    {
        let (win_a2, wv_a2, mgr_a2) = build_isolated_webview(&dir_a);
        let state_a_raw =
            load_and_wait_title_prefix(&wv_a2, &format!("{base_url}/inspect"), "STATE:");
        let state_a: serde_json::Value = serde_json::from_str(&state_a_raw).unwrap();
        assert!(
            state_a["serverCookie"]
                .as_str()
                .unwrap()
                .contains("session_token=TOKEN_A"),
            "Agent A lost its HTTP cookie: {state_a}"
        );
        assert_eq!(state_a["localStorageUser"], "Account_A");
        assert_eq!(state_a["indexedDbUser"], "Account_A");
        assert!(srv_state
            .lock()
            .unwrap()
            .last_seen_cookie
            .as_deref()
            .unwrap_or("")
            .contains("TOKEN_A"));

        let (win_b2, wv_b2, _) = build_isolated_webview(&dir_b);
        let state_b2_raw =
            load_and_wait_title_prefix(&wv_b2, &format!("{base_url}/inspect"), "STATE:");
        let state_b2: serde_json::Value = serde_json::from_str(&state_b2_raw).unwrap();
        assert!(
            state_b2["serverCookie"]
                .as_str()
                .unwrap()
                .contains("session_token=TOKEN_B"),
            "Agent B lost its HTTP cookie: {state_b2}"
        );
        assert_eq!(state_b2["localStorageUser"], "Account_B");
        assert_eq!(state_b2["indexedDbUser"], "Account_B");

        // 4. Clear Agent A via WebsiteDataManager + directory wipe; Agent B must stay logged in
        let cleared = Arc::new(AtomicBool::new(false));
        let cleared_cb = cleared.clone();
        mgr_a2.clear(
            WebsiteDataTypes::ALL,
            TimeSpan::from_seconds(0),
            None::<&Cancellable>,
            move |_| {
                cleared_cb.store(true, Ordering::Relaxed);
            },
        );
        pump_until(5, || cleared.load(Ordering::Relaxed));
        win_a2.close();
        win_b2.close();
        pump_ms(200);
        safe_clear_profile_contents(&paths.browser_profiles_dir, &dir_a).unwrap();
    }

    // 5. Verify Agent A is clean and Agent B STILL retains Account_B
    {
        let (win_a3, wv_a3, _) = build_isolated_webview(&dir_a);
        let state_a3_raw =
            load_and_wait_title_prefix(&wv_a3, &format!("{base_url}/inspect"), "STATE:");
        let state_a3: serde_json::Value = serde_json::from_str(&state_a3_raw).unwrap();
        assert_eq!(state_a3["serverCookie"], "");
        assert_eq!(state_a3["localStorageUser"], "");
        assert_eq!(state_a3["indexedDbUser"], "");

        let (win_b3, wv_b3, _) = build_isolated_webview(&dir_b);
        let state_b3_raw =
            load_and_wait_title_prefix(&wv_b3, &format!("{base_url}/inspect"), "STATE:");
        let state_b3: serde_json::Value = serde_json::from_str(&state_b3_raw).unwrap();
        assert!(state_b3["serverCookie"]
            .as_str()
            .unwrap()
            .contains("TOKEN_B"));
        assert_eq!(state_b3["localStorageUser"], "Account_B");
        assert_eq!(state_b3["indexedDbUser"], "Account_B");

        win_a3.close();
        win_b3.close();
    }

    // 6. Verify single-window GtkFixed multi-WebView switching preserves input, scroll & DOM state
    //    and explicit Exit Agent destroys only one live WebView while preserving persistent data.
    {
        let build_child = |profile_dir: &Path| -> WebView {
            let dm = WebsiteDataManager::builder()
                .base_cache_directory(profile_dir.to_string_lossy())
                .base_data_directory(profile_dir.to_string_lossy())
                .build();
            if let Some(cm) = dm.cookie_manager() {
                cm.set_persistent_storage(
                    &profile_dir.join("cookies").to_string_lossy(),
                    CookiePersistentStorage::Text,
                );
            }
            let ctx = WebContext::builder().website_data_manager(&dm).build();
            let wv = WebView::builder().web_context(&ctx).build();
            if let Some(s) = WebViewExt::settings(&wv) {
                s.set_enable_javascript(true);
            }
            wv
        };

        let host_win = gtk::Window::new(gtk::WindowType::Toplevel);
        host_win.set_default_size(640, 480);
        let fixed = gtk::Fixed::new();
        host_win.add(&fixed);

        // Log A into workspace first so A also has a persisted cookie
        let wv_a = build_child(&dir_a);
        wv_a.set_size_request(600, 440);
        fixed.put(&wv_a, 20, 20);
        let wv_b = build_child(&dir_b);
        wv_b.set_size_request(600, 440);
        fixed.put(&wv_b, 20, 20);

        host_win.show_all();
        wv_b.hide();

        let _ = load_and_wait_title_prefix(&wv_a, &format!("{base_url}/login?account=A"), "DONE:");
        let _ =
            load_and_wait_title_prefix(&wv_a, &format!("{base_url}/workspace"), "WORKSPACE_READY");
        wv_a.evaluate_javascript(
            "document.getElementById('draft').value='Unsaved A'; window.scrollTo(0, 420); window.readLiveState(); 1",
            None,
            None,
            None::<&Cancellable>,
            |_| {},
        );
        pump_until(5, || wv_a.title().is_some_and(|t| t.starts_with("LIVE:")));
        let before_switch_a: serde_json::Value =
            serde_json::from_str(&wv_a.title().unwrap().as_str()["LIVE:".len()..]).unwrap();

        // Hide A (never destroy/reload) and show B
        wv_a.hide();
        wv_b.show();
        let _ =
            load_and_wait_title_prefix(&wv_b, &format!("{base_url}/workspace"), "WORKSPACE_READY");
        wv_b.evaluate_javascript(
            "document.getElementById('draft').value='Unsaved B'; window.scrollTo(0, 180); window.readLiveState(); 1",
            None,
            None,
            None::<&Cancellable>,
            |_| {},
        );
        pump_until(5, || wv_b.title().is_some_and(|t| t.starts_with("LIVE:")));

        // Switch back to A -> must keep exact same DOM instance, input value & scroll position
        wv_b.hide();
        wv_a.show();
        wv_a.evaluate_javascript(
            "window.readLiveState(); 1",
            None,
            None,
            None::<&Cancellable>,
            |_| {},
        );
        pump_until(5, || wv_a.title().is_some_and(|t| t.starts_with("LIVE:")));
        let after_switch_a: serde_json::Value =
            serde_json::from_str(&wv_a.title().unwrap().as_str()["LIVE:".len()..]).unwrap();
        assert_eq!(after_switch_a["draft"], "Unsaved A");
        assert_eq!(
            after_switch_a["nonce"], before_switch_a["nonce"],
            "WebView A unexpectedly reloaded!"
        );
        assert!(
            after_switch_a["scrollY"].as_i64().unwrap() > 300,
            "Scroll position lost on switch: {after_switch_a}"
        );

        // Explicit Exit Agent on A: remove & destroy wv_a while wv_b keeps running
        fixed.remove(&wv_a);
        drop(wv_a);
        pump_ms(200);

        wv_b.show();
        wv_b.evaluate_javascript(
            "window.readLiveState(); 1",
            None,
            None,
            None::<&Cancellable>,
            |_| {},
        );
        pump_until(5, || wv_b.title().is_some_and(|t| t.starts_with("LIVE:")));
        let b_after_a_exit: serde_json::Value =
            serde_json::from_str(&wv_b.title().unwrap().as_str()["LIVE:".len()..]).unwrap();
        assert_eq!(b_after_a_exit["draft"], "Unsaved B");

        // Reopen A from persisted disk directory -> cookie Account A intact!
        let wv_a_reopened = build_child(&dir_a);
        wv_a_reopened.set_size_request(600, 440);
        fixed.put(&wv_a_reopened, 20, 20);
        wv_b.hide();
        wv_a_reopened.show();
        let state_reopened_raw =
            load_and_wait_title_prefix(&wv_a_reopened, &format!("{base_url}/inspect"), "STATE:");
        let state_reopened: serde_json::Value = serde_json::from_str(&state_reopened_raw).unwrap();
        assert!(state_reopened["serverCookie"]
            .as_str()
            .unwrap()
            .contains("TOKEN_A"));

        host_win.close();
    }

    stop_flag.store(true, Ordering::Relaxed);
    println!("PASS: WebKitGTK isolation, single-window state switching, Exit Agent, persistence, and selective clear verified.");
}
