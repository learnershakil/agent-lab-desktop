use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::error::{AppError, AppResult};

/// Resolved private storage directories for Agents Lab Desktop.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root_dir: PathBuf,
    pub db_path: PathBuf,
    pub avatars_dir: PathBuf,
    pub browser_profiles_dir: PathBuf,
}

impl AppPaths {
    /// Initializes and ensures all required application directories exist under `root_dir`.
    pub fn initialize(root_dir: PathBuf) -> AppResult<Self> {
        fs::create_dir_all(&root_dir)?;
        let avatars_dir = root_dir.join("avatars");
        let browser_profiles_dir = root_dir.join("browser_profiles");
        fs::create_dir_all(&avatars_dir)?;
        fs::create_dir_all(&browser_profiles_dir)?;

        Ok(Self {
            db_path: root_dir.join("agents_lab.db"),
            root_dir,
            avatars_dir,
            browser_profiles_dir,
        })
    }

    /// Validates a storage key and resolves its dedicated browser profile directory.
    ///
    /// Invariant: The returned path is always a direct child of `browser_profiles_dir`
    /// and never resolves to `browser_profiles_dir`, `root_dir`, or any external path.
    pub fn resolve_profile_dir(&self, storage_key: &str) -> AppResult<PathBuf> {
        validate_storage_key(storage_key)?;
        let candidate = self.browser_profiles_dir.join(storage_key);
        verify_direct_child(&self.browser_profiles_dir, &candidate)?;
        Ok(candidate)
    }

    /// Ensures the profile directory exists on disk before WebView creation.
    pub fn ensure_profile_dir(&self, storage_key: &str) -> AppResult<PathBuf> {
        let dir = self.resolve_profile_dir(storage_key)?;
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    /// Resolves a managed avatar relative path (e.g., `avatars/foo.png`) safely.
    pub fn resolve_managed_avatar(&self, relative_path: &str) -> AppResult<PathBuf> {
        let rel = Path::new(relative_path);
        let mut comps = rel.components();
        match (comps.next(), comps.next(), comps.next()) {
            (Some(Component::Normal(dir)), Some(Component::Normal(file)), None)
                if dir == "avatars" =>
            {
                let candidate = self.avatars_dir.join(file);
                verify_direct_child(&self.avatars_dir, &candidate)?;
                Ok(candidate)
            }
            _ => Err(AppError::Security(format!(
                "Invalid managed avatar path: {relative_path}"
            ))),
        }
    }
}

/// Validates that `storage_key` follows `agent_profile_<alnum_underscore>` with no path separators.
pub fn validate_storage_key(storage_key: &str) -> AppResult<()> {
    if !storage_key.starts_with("agent_profile_") || storage_key.len() <= "agent_profile_".len() {
        return Err(AppError::Security(format!(
            "Invalid browser storage key prefix: {storage_key}"
        )));
    }
    if !storage_key
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(AppError::Security(format!(
            "Browser storage key contains disallowed characters: {storage_key}"
        )));
    }
    Ok(())
}

/// Generates an immutable ASCII-safe storage key from an immutable agent UUID.
pub fn storage_key_from_uuid(agent_id: &str) -> String {
    let sanitized: String = agent_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("agent_profile_{sanitized}")
}

/// Clears all files and subdirectories inside `profile_dir` while preserving `profile_dir` itself.
pub fn safe_clear_profile_contents(profiles_root: &Path, profile_dir: &Path) -> AppResult<()> {
    verify_direct_child(profiles_root, profile_dir)?;
    if !profile_dir.exists() {
        fs::create_dir_all(profile_dir)?;
        return Ok(());
    }

    for entry in fs::read_dir(profile_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

/// Removes `profile_dir` completely after verifying it is a direct child of `profiles_root`.
pub fn safe_remove_profile_dir(profiles_root: &Path, profile_dir: &Path) -> AppResult<()> {
    verify_direct_child(profiles_root, profile_dir)?;
    if profile_dir.exists() {
        fs::remove_dir_all(profile_dir)?;
    }
    Ok(())
}

fn verify_direct_child(parent: &Path, child: &Path) -> AppResult<()> {
    let Some(child_parent) = child.parent() else {
        return Err(AppError::Security(
            "Target path has no parent directory".into(),
        ));
    };
    if child_parent != parent {
        return Err(AppError::Security(
            "Target path escapes managed storage root".into(),
        ));
    }
    if let Some(name) = child.file_name() {
        if name.is_empty() || name == "." || name == ".." {
            return Err(AppError::Security("Invalid child directory name".into()));
        }
    } else {
        return Err(AppError::Security("Missing child directory name".into()));
    }
    if parent.exists() && child.exists() {
        let canon_parent = fs::canonicalize(parent)?;
        let canon_child = fs::canonicalize(child)?;
        if canon_child == canon_parent || canon_child.parent() != Some(canon_parent.as_path()) {
            return Err(AppError::Security(
                "Canonicalized path check failed for managed storage directory".into(),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn resolves_valid_profile_directory_and_rejects_traversal() {
        let tmp = TempDir::new().unwrap();
        let paths = AppPaths::initialize(tmp.path().to_path_buf()).unwrap();

        let key = storage_key_from_uuid("aabbcc11-2233-4455-8899-aabbccddeeff");
        assert_eq!(key, "agent_profile_aabbcc11_2233_4455_8899_aabbccddeeff");

        let dir = paths.ensure_profile_dir(&key).unwrap();
        assert_eq!(dir.parent().unwrap(), paths.browser_profiles_dir);
        assert!(dir.exists());

        assert!(paths.resolve_profile_dir("../etc").is_err());
        assert!(paths
            .resolve_profile_dir("agent_profile_../../foo")
            .is_err());
        assert!(paths.resolve_profile_dir("invalid_prefix").is_err());
        assert!(paths.resolve_profile_dir("agent_profile_").is_err());
    }

    #[test]
    fn safe_clear_and_remove_never_touch_sibling_or_root() {
        let tmp = TempDir::new().unwrap();
        let paths = AppPaths::initialize(tmp.path().to_path_buf()).unwrap();

        let dir_a = paths.ensure_profile_dir("agent_profile_aaa").unwrap();
        let dir_b = paths.ensure_profile_dir("agent_profile_bbb").unwrap();
        fs::write(dir_a.join("cookies"), b"session=A").unwrap();
        fs::create_dir_all(dir_a.join("localstorage")).unwrap();
        fs::write(dir_a.join("localstorage/data"), b"123").unwrap();
        fs::write(dir_b.join("cookies"), b"session=B").unwrap();

        safe_clear_profile_contents(&paths.browser_profiles_dir, &dir_a).unwrap();
        assert!(dir_a.exists());
        assert!(!dir_a.join("cookies").exists());
        assert!(!dir_a.join("localstorage").exists());
        assert_eq!(fs::read(dir_b.join("cookies")).unwrap(), b"session=B");

        safe_remove_profile_dir(&paths.browser_profiles_dir, &dir_a).unwrap();
        assert!(!dir_a.exists());
        assert!(dir_b.exists());
        assert!(paths.browser_profiles_dir.exists());

        // Attempting to remove root itself must fail
        assert!(
            safe_remove_profile_dir(&paths.browser_profiles_dir, &paths.browser_profiles_dir)
                .is_err()
        );
        assert!(safe_remove_profile_dir(&paths.browser_profiles_dir, &paths.root_dir).is_err());
    }
}
