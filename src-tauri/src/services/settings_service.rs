use crate::error::AppResult;
use crate::models::settings::{AppSettings, UpdateSettingsInput};
use crate::repositories::{db::Database, settings_repository};
use crate::services::avatar_service;
use crate::utils::paths::AppPaths;

const KEY_STRICT_SANDBOX: &str = "strict_sandbox";
const KEY_APP_ICON_PATH: &str = "app_icon_path";

pub fn get_settings(db: &Database, paths: &AppPaths) -> AppResult<AppSettings> {
    let map = db.with_conn(|conn| settings_repository::get_all(conn))?;
    let strict_sandbox = map
        .get(KEY_STRICT_SANDBOX)
        .map(|v| v != "false")
        .unwrap_or(true);
    let app_icon_path = map
        .get(KEY_APP_ICON_PATH)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    let app_icon_url = avatar_service::load_image_data_url(paths, app_icon_path.as_deref());

    Ok(AppSettings {
        strict_sandbox,
        app_icon_path,
        app_icon_url,
    })
}

pub fn update_settings(
    db: &Database,
    paths: &AppPaths,
    input: UpdateSettingsInput,
) -> AppResult<AppSettings> {
    let existing = get_settings(db, paths)?;

    let mut imported_icon: Option<String> = None;
    let new_icon_path = match input.app_icon_source_path {
        Some(ref src) if src.trim().is_empty() => Some(None),
        Some(ref src) => {
            let imported = avatar_service::import_image(paths, src, "app_icon")?;
            imported_icon = Some(imported.clone());
            Some(Some(imported))
        }
        None => None,
    };

    let res = db.with_conn(|conn| {
        if let Some(strict) = input.strict_sandbox {
            settings_repository::set(
                conn,
                KEY_STRICT_SANDBOX,
                if strict { "true" } else { "false" },
            )?;
        }
        if let Some(ref icon_opt) = new_icon_path {
            match icon_opt {
                Some(path) => settings_repository::set(conn, KEY_APP_ICON_PATH, path)?,
                None => settings_repository::delete(conn, KEY_APP_ICON_PATH)?,
            }
        }
        Ok(())
    });

    match res {
        Ok(()) => {
            if let Some(Some(_)) | Some(None) = new_icon_path {
                if let Some(old) = existing.app_icon_path.as_deref() {
                    if new_icon_path.as_ref().and_then(|o| o.as_deref()) != Some(old) {
                        avatar_service::cleanup_unreferenced_image(db, paths, old);
                    }
                }
            }
            get_settings(db, paths)
        }
        Err(err) => {
            if let Some(rel) = imported_icon.as_deref() {
                avatar_service::cleanup_unreferenced_image(db, paths, rel);
            }
            Err(err)
        }
    }
}
