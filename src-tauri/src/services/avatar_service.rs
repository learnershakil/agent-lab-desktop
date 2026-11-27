use std::fs;
use std::path::Path;

use base64::Engine;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::repositories::{agent_repository, db::Database, settings_repository};
use crate::utils::paths::AppPaths;

/// Maximum permitted avatar / app icon file size (5 MiB).
const MAX_IMAGE_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
enum ImageFormat {
    Png,
    Jpeg,
    WebP,
}

impl ImageFormat {
    fn extension(self) -> &'static str {
        match self {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
            ImageFormat::WebP => "webp",
        }
    }

    fn mime_type(self) -> &'static str {
        match self {
            ImageFormat::Png => "image/png",
            ImageFormat::Jpeg => "image/jpeg",
            ImageFormat::WebP => "image/webp",
        }
    }
}

fn detect_image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.len() >= 8 && bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(ImageFormat::Png);
    }
    if bytes.len() >= 3 && bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(ImageFormat::Jpeg);
    }
    if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        return Some(ImageFormat::WebP);
    }
    None
}

/// Validates a user-selected image file (PNG, JPEG, WebP, <= 5 MiB) and copies it
/// into `AppPaths::avatars_dir`, returning its managed relative path (`avatars/<file>`).
pub fn import_image(paths: &AppPaths, source_path: &str, prefix: &str) -> AppResult<String> {
    let trimmed = source_path.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Image path cannot be empty".into()));
    }

    let src = Path::new(trimmed);
    let metadata = fs::metadata(src).map_err(|_| {
        AppError::Validation("Selected image file does not exist or cannot be read".into())
    })?;
    if !metadata.is_file() {
        return Err(AppError::Validation(
            "Selected path is not a regular file".into(),
        ));
    }
    if metadata.len() == 0 {
        return Err(AppError::Validation("Selected image file is empty".into()));
    }
    if metadata.len() > MAX_IMAGE_BYTES {
        return Err(AppError::Validation(
            "Image exceeds the 5 MB maximum size limit".into(),
        ));
    }

    let bytes = fs::read(src)?;
    let format = detect_image_format(&bytes).ok_or_else(|| {
        AppError::Validation(
            "Unsupported image format. Please choose a PNG, JPEG, or WebP file".into(),
        )
    })?;

    let safe_prefix: String = prefix
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    let file_name = format!(
        "{}_{}.{}",
        if safe_prefix.is_empty() {
            "img"
        } else {
            &safe_prefix
        },
        Uuid::new_v4().simple(),
        format.extension()
    );
    let dest = paths.avatars_dir.join(&file_name);
    fs::write(&dest, &bytes)?;

    Ok(format!("avatars/{file_name}"))
}

/// Loads a managed image as a `data:<mime>;base64,...` URI for safe rendering in
/// trusted local WebViews without external path exposure. Returns `None` gracefully
/// if the managed file was removed externally.
pub fn load_image_data_url(paths: &AppPaths, relative_path: Option<&str>) -> Option<String> {
    let rel = relative_path?.trim();
    if rel.is_empty() {
        return None;
    }
    let resolved = match paths.resolve_managed_avatar(rel) {
        Ok(p) => p,
        Err(err) => {
            tracing::warn!("Invalid managed avatar path '{rel}': {err}");
            return None;
        }
    };
    let bytes = match fs::read(&resolved) {
        Ok(b) => b,
        Err(err) => {
            tracing::warn!(
                "Managed avatar file missing at '{}': {err}",
                resolved.display()
            );
            return None;
        }
    };
    let format = detect_image_format(&bytes)?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Some(format!("data:{};base64,{encoded}", format.mime_type()))
}

/// Deletes a managed avatar file from disk only if no agents and no global setting reference it.
pub fn cleanup_unreferenced_image(db: &Database, paths: &AppPaths, relative_path: &str) {
    let Ok(resolved) = paths.resolve_managed_avatar(relative_path) else {
        return;
    };
    let is_referenced = db
        .with_conn(|conn| {
            let agent_refs = agent_repository::count_avatar_references(conn, relative_path)?;
            let settings = settings_repository::get_all(conn)?;
            let app_icon_refs = settings
                .get("app_icon_path")
                .is_some_and(|p| p == relative_path);
            Ok(agent_refs > 0 || app_icon_refs)
        })
        .unwrap_or(true);

    if !is_referenced && resolved.exists() {
        if let Err(err) = fs::remove_file(&resolved) {
            tracing::warn!(
                "Failed to remove unreferenced image '{}': {err}",
                resolved.display()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    const MINIMAL_PNG: &[u8] = &[
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, b'I', b'H', b'D',
        b'R',
    ];

    #[test]
    fn imports_valid_png_and_rejects_invalid_files() {
        let tmp = TempDir::new().unwrap();
        let paths = AppPaths::initialize(tmp.path().join("app")).unwrap();

        let src_png = tmp.path().join("avatar.png");
        fs::write(&src_png, MINIMAL_PNG).unwrap();

        let rel = import_image(&paths, src_png.to_str().unwrap(), "avatar").unwrap();
        assert!(rel.starts_with("avatars/avatar_"));
        assert!(rel.ends_with(".png"));

        let data_url = load_image_data_url(&paths, Some(&rel)).unwrap();
        assert!(data_url.starts_with("data:image/png;base64,"));

        // Invalid magic bytes rejected
        let fake_png = tmp.path().join("fake.png");
        fs::write(&fake_png, b"not actually a png").unwrap();
        assert!(import_image(&paths, fake_png.to_str().unwrap(), "avatar").is_err());

        // Missing file handled gracefully during load
        let managed = paths.resolve_managed_avatar(&rel).unwrap();
        fs::remove_file(managed).unwrap();
        assert!(load_image_data_url(&paths, Some(&rel)).is_none());
    }
}
