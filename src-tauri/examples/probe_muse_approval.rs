use gtk::prelude::*;
use std::path::Path;
use std::time::Duration;
use webkit2gtk::{
    glib, LoadEvent, NavigationPolicyDecisionExt, PolicyDecisionType, SettingsExt, URIRequestExt,
    UserContentInjectedFrames, UserContentManager, UserContentManagerExt, UserScript,
    UserScriptInjectionTime, WebContext, WebView, WebViewExt, WebsiteDataManager,
    WebsiteDataManagerExt,
};

fn main() {
    gtk::init().unwrap();
    let profile_dir = Path::new("/tmp/muse_diag_profile");

    let dm = WebsiteDataManager::builder()
        .base_data_directory(&*profile_dir.to_string_lossy())
        .base_cache_directory(&*profile_dir.join("WebKitCache").to_string_lossy())
        .build();

    if let Some(cm) = dm.cookie_manager() {
        use webkit2gtk::CookieManagerExt;
        cm.set_persistent_storage(
            &profile_dir.join("cookies").to_string_lossy(),
            webkit2gtk::CookiePersistentStorage::Text,
        );
    }

    let ctx = WebContext::builder().website_data_manager(&dm).build();
    let ucm = UserContentManager::new();

    ucm.add_script(&UserScript::new(
        r#"
        (function() {
          var v = document.createElement('video');
          if (typeof v.pause !== 'function') {
            var proto = Object.getPrototypeOf(v);
            if (proto) {
              if (typeof proto.pause !== 'function') proto.pause = function() {};
              if (typeof proto.play !== 'function') proto.play = function() { return Promise.resolve(); };
              if (typeof proto.load !== 'function') proto.load = function() {};
            }
          }
          window.__diag = [];
          const push = (m) => { if (window.__diag.length < 200) window.__diag.push(m); };
          window.addEventListener('error', e => push('ERR: ' + e.message + ' @ ' + (e.filename || '') + ':' + e.lineno));
          window.addEventListener('unhandledrejection', e => push('REJ: ' + String(e.reason)));
          const origErr = console.error;
          console.error = (...a) => { push('C_ERR: ' + a.map(String).join(' ').slice(0, 260)); origErr.apply(console, a); };
          const origWarn = console.warn;
          console.warn = (...a) => { push('C_WARN: ' + a.map(String).join(' ').slice(0, 260)); origWarn.apply(console, a); };

          const origFetch = window.fetch;
          window.fetch = async (...args) => {
            const raw = typeof args[0] === 'string' ? args[0] : (args[0] && args[0].url) || '';
            const safeUrl = raw.split('?')[0].slice(0, 120);
            try {
              const res = await origFetch(...args);
              if (!res.ok) push('FETCH_FAIL ' + res.status + ' ' + safeUrl);
              else if (safeUrl.includes('/api/')) push('FETCH_OK ' + res.status + ' ' + safeUrl);
              return res;
            } catch (err) {
              push('FETCH_ERR ' + String(err) + ' ' + safeUrl);
              throw err;
            }
          };

          const OrigWS = window.WebSocket;
          if (OrigWS) {
            window.WebSocket = function(url, protocols) {
              const safeUrl = String(url).split('?')[0].slice(0, 120);
              push('WS_NEW ' + safeUrl);
              const ws = protocols !== undefined ? new OrigWS(url, protocols) : new OrigWS(url);
              ws.addEventListener('open', () => push('WS_OPEN ' + safeUrl));
              ws.addEventListener('error', () => push('WS_ERR ' + safeUrl));
              ws.addEventListener('close', (ev) => push('WS_CLOSE ' + ev.code + ' ' + ev.reason + ' ' + safeUrl));
              return ws;
            };
            window.WebSocket.prototype = OrigWS.prototype;
            Object.assign(window.WebSocket, OrigWS);
          }

          const OrigES = window.EventSource;
          if (OrigES) {
            window.EventSource = function(url, init) {
              const safeUrl = String(url).split('?')[0].slice(0, 120);
              push('ES_NEW ' + safeUrl);
              const es = new OrigES(url, init);
              es.addEventListener('error', () => push('ES_ERR ' + safeUrl + ' state=' + es.readyState));
              return es;
            };
            window.EventSource.prototype = OrigES.prototype;
          }
        })();
        "#,
        UserContentInjectedFrames::AllFrames,
        UserScriptInjectionTime::Start,
        &[],
        &[],
    ));

    let wv = WebView::builder()
        .web_context(&ctx)
        .user_content_manager(&ucm)
        .build();

    if let Some(s) = WebViewExt::settings(&wv) {
        s.set_enable_javascript(true);
        s.set_javascript_can_access_clipboard(true);
        s.set_enable_webgl(true);
        s.set_enable_media(false);
        s.set_enable_media_capabilities(false);
        s.set_enable_media_stream(false);
        s.set_enable_mediasource(false);
        s.set_enable_webaudio(false);
    }

    wv.connect_permission_request(|_wv, req| {
        eprintln!("[SIGNAL permission-request] {:?}", req);
        false
    });

    wv.connect_script_dialog(|_wv, dlg| {
        eprintln!("[SIGNAL script-dialog] {:?}", dlg);
        false
    });

    wv.connect_create(|_wv, _action| {
        eprintln!("[SIGNAL create/new-window]");
        None
    });

    wv.connect_decide_policy(|_wv, dec, kind| {
        if kind == PolicyDecisionType::NavigationAction {
            if let Some(nav_dec) = dec.downcast_ref::<webkit2gtk::NavigationPolicyDecision>() {
                #[allow(deprecated)]
                if let Some(req) = nav_dec.request() {
                    if let Some(uri) = req.uri() {
                        let s = uri.as_str();
                        if !s.contains("muse.ai") && !s.starts_with("about:") && !s.starts_with("blob:") && !s.starts_with("data:") {
                            eprintln!("[NAV_OTHER] {}", s.split('?').next().unwrap_or(s));
                        }
                    }
                }
            }
        }
        false
    });

    let win = gtk::Window::new(gtk::WindowType::Toplevel);
    win.set_default_size(1280, 800);
    win.add(&wv);
    win.show_all();

    let wv_clone = wv.clone();
    let inspected = std::rc::Rc::new(std::cell::Cell::new(false));
    wv.connect_load_changed(move |web, evt| {
        if evt == LoadEvent::Finished && !inspected.get() {
            let uri = web.uri().map(|u| u.to_string()).unwrap_or_default();
            if uri.starts_with("https://muse.ai") {
                inspected.set(true);
                let wv2 = wv_clone.clone();
                let ticks = std::rc::Rc::new(std::cell::Cell::new(0u32));
                glib::timeout_add_local(Duration::from_secs(4), move || {
                    let n = ticks.get() + 1;
                    ticks.set(n);
                    let wv3 = wv2.clone();
                    let js = r#"
                    (function() {
                      const txt = document.body ? document.body.innerText : '';
                      const hasNeedsApproval = txt.includes('Needs approval');
                      const hasAllowOnce = txt.includes('Allow once');
                      const hasAlwaysAllow = txt.includes('Always allow');
                      const hasAzure = txt.includes('azure') || txt.includes('135.235');
                      const iframes = Array.from(document.querySelectorAll('iframe')).map(f => f.src);
                      const jsResources = !window.__jsLogged ? (window.__jsLogged = true, performance.getEntriesByType('resource').map(r => r.name).filter(u => u.includes('.js'))) : undefined;
                      const diag = window.__diag ? window.__diag.splice(0, window.__diag.length) : [];
                      return JSON.stringify({
                        href: location.href,
                        title: document.title,
                        hasNeedsApproval,
                        hasAllowOnce,
                        hasAlwaysAllow,
                        hasAzure,
                        iframes,
                        jsResources,
                        tailText: txt.slice(-2000),
                        diag
                      });
                    })()
                    "#;
                    wv3.evaluate_javascript(js, None, None, None::<&webkit2gtk::gio::Cancellable>, move |res| {
                        if let Ok(val) = res {
                            eprintln!("[TICK {}] {}", n, val);
                        }
                        if n >= 6 {
                            gtk::main_quit();
                        }
                    });
                    if n >= 6 {
                        glib::ControlFlow::Break
                    } else {
                        glib::ControlFlow::Continue
                    }
                });
            }
        }
    });

    glib::timeout_add_local(Duration::from_secs(32), || {
        eprintln!("[TIMEOUT]");
        gtk::main_quit();
        glib::ControlFlow::Break
    });

    wv.load_uri("https://muse.ai/");
    gtk::main();
}
