use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use crate::error::{AppError, AppResult};
use crate::utils::paths::{safe_clear_profile_contents, AppPaths};

static GST_AUTO_AUDIOSINK_OK: OnceLock<bool> = OnceLock::new();

/// Checks once per process whether GStreamer's `autoaudiosink` plugin (from
/// `gst-plugins-good`) is installed on Linux. On systems without it, WebKitGTK's
/// internal audio sink initialization fails with a NULL GObject pointer inside
/// `WebKitWebProcess` when sites with `<video>`/`<audio>` (such as `muse.ai`)
/// commit media elements, crashing the renderer into a blank gray view.
pub fn gstreamer_autoaudiosink_available() -> bool {
    *GST_AUTO_AUDIOSINK_OK.get_or_init(|| {
        #[cfg(target_os = "linux")]
        {
            match Command::new("gst-inspect-1.0").arg("autoaudiosink").output() {
                Ok(out) => {
                    let ok = out.status.success();
                    if !ok {
                        tracing::warn!(
                            "GStreamer element 'autoaudiosink' not found; disabling WebKitGTK HTML5 media elements cleanly to prevent WebKitWebProcess crashes (install 'gst-plugins-good' to enable media)."
                        );
                    }
                    ok
                }
                Err(_) => false,
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            true
        }
    })
}

#[cfg(target_os = "linux")]
mod linux_webkit {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::Path;

    use webkit2gtk::{
        gio::Cancellable, glib::TimeSpan, CookieManagerExt, CookiePersistentStorage, WebContextExt,
        WebViewExt, WebsiteDataManager, WebsiteDataManagerExt, WebsiteDataManagerExtManual,
        WebsiteDataTypes,
    };

    thread_local! {
        // WebKitGTK GObjects are bound to the GTK main thread; storing them in thread-local
        // storage avoids cross-thread Send/Sync issues while letting us clear in-memory
        // WebKitNetworkProcess caches/cookies for previously opened profiles.
        static DATA_MANAGERS: RefCell<HashMap<String, WebsiteDataManager>> = RefCell::new(HashMap::new());
    }

    pub fn verify_and_register(
        wk_wv: &webkit2gtk::WebView,
        storage_key: &str,
        expected_dir: &Path,
    ) -> Result<(), String> {
        let Some(context) = wk_wv.context() else {
            return Err("WebKitWebView has no WebKitWebContext".into());
        };
        if context.is_ephemeral() {
            return Err(
                "WebKitWebContext is unexpectedly ephemeral; refusing shared/volatile fallback"
                    .into(),
            );
        }
        let Some(manager) = context.website_data_manager() else {
            return Err("WebKitWebContext has no WebsiteDataManager".into());
        };
        let Some(actual_dir) = manager.base_data_directory() else {
            return Err(
                "WebsiteDataManager returned no base_data_directory (refusing shared fallback)"
                    .into(),
            );
        };

        let actual_path = Path::new(actual_dir.as_str());
        if actual_path != expected_dir {
            return Err(format!(
                "Isolation mismatch: expected '{}', got '{}'",
                expected_dir.display(),
                actual_path.display()
            ));
        }

        if let Some(cookie_mgr) = manager.cookie_manager() {
            let cookies_file = expected_dir.join("cookies");
            cookie_mgr.set_persistent_storage(
                &cookies_file.to_string_lossy(),
                CookiePersistentStorage::Text,
            );
        }

        DATA_MANAGERS.with(|map| {
            map.borrow_mut().insert(storage_key.to_string(), manager);
        });
        Ok(())
    }

    pub fn clear_registered_manager(
        storage_key: &str,
        tx: tokio::sync::oneshot::Sender<Result<(), String>>,
    ) {
        let manager_opt = DATA_MANAGERS.with(|map| map.borrow().get(storage_key).cloned());
        if let Some(manager) = manager_opt {
            manager.clear(
                WebsiteDataTypes::ALL,
                TimeSpan::from_seconds(0),
                None::<&Cancellable>,
                move |res| {
                    let mapped = res.map_err(|e| format!("WebKit data clear failed: {e}"));
                    let _ = tx.send(mapped);
                },
            );
        } else {
            let _ = tx.send(Ok(()));
        }
    }

    pub fn remove_registered_manager(storage_key: &str) {
        DATA_MANAGERS.with(|map| {
            map.borrow_mut().remove(storage_key);
        });
    }

    pub fn webkit_version_string() -> String {
        // SAFETY: `webkit_get_*_version()` are pure C integer getters returning
        // compile/runtime WebKitGTK version numbers with no pointer arguments or side effects.
        let (major, minor, micro) = unsafe {
            (
                webkit2gtk::ffi::webkit_get_major_version(),
                webkit2gtk::ffi::webkit_get_minor_version(),
                webkit2gtk::ffi::webkit_get_micro_version(),
            )
        };
        format!("WebKitGTK {major}.{minor}.{micro}")
    }
}

#[cfg(target_os = "linux")]
pub fn verify_and_register_linux_manager(
    wk_wv: &webkit2gtk::WebView,
    storage_key: &str,
    expected_dir: &Path,
) -> AppResult<()> {
    linux_webkit::verify_and_register(wk_wv, storage_key, expected_dir).map_err(AppError::Browser)
}

pub fn webkit_engine_version() -> String {
    #[cfg(target_os = "linux")]
    {
        linux_webkit::webkit_version_string()
    }
    #[cfg(not(target_os = "linux"))]
    {
        "Platform WebView".to_string()
    }
}

/// Clears a single agent's WebKit in-memory data (if opened in this process) and wipes
/// all persistent files inside its isolated `browser_profiles/<storage_key>` directory.
pub async fn clear_profile_storage<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    paths: &AppPaths,
    storage_key: &str,
) -> AppResult<()> {
    let profile_dir = paths.resolve_profile_dir(storage_key)?;

    #[cfg(target_os = "linux")]
    {
        let key = storage_key.to_string();
        let (tx, rx) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            linux_webkit::clear_registered_manager(&key, tx);
        })
        .map_err(|e| AppError::Browser(format!("Failed to dispatch clear on main thread: {e}")))?;

        if let Ok(Ok(Ok(()))) = tokio::time::timeout(std::time::Duration::from_secs(5), rx).await {
            tracing::info!(storage_key = %storage_key, "Cleared WebKitGTK WebsiteDataManager");
        } else {
            tracing::warn!(storage_key = %storage_key, "Timed out or failed waiting for WebKitGTK clear");
        }
    }

    #[cfg(not(target_os = "linux"))]
    let _ = app;

    safe_clear_profile_contents(&paths.browser_profiles_dir, &profile_dir)?;
    Ok(())
}

/// Releases any cached WebKitGTK manager reference for an exited or deleted agent.
pub fn unregister_profile_manager<R: tauri::Runtime>(app: &tauri::AppHandle<R>, storage_key: &str) {
    #[cfg(target_os = "linux")]
    {
        let key = storage_key.to_string();
        let _ = app.run_on_main_thread(move || {
            linux_webkit::remove_registered_manager(&key);
        });
    }
    #[cfg(not(target_os = "linux"))]
    let _ = app;
}

/// Computes basic storage footprint statistics for diagnostics (non-sensitive counts/bytes).
pub fn profile_disk_stats(profile_dir: &Path) -> (u64, usize) {
    fn walk(dir: &Path, bytes: &mut u64, files: &mut usize) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, bytes, files);
            } else if let Ok(meta) = entry.metadata() {
                *bytes = bytes.saturating_add(meta.len());
                *files = files.saturating_add(1);
            }
        }
    }

    let mut bytes = 0;
    let mut files = 0;
    if profile_dir.exists() {
        walk(profile_dir, &mut bytes, &mut files);
    }
    (bytes, files)
}
