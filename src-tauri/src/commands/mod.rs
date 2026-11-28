pub mod agent_commands;
pub mod browser_commands;
pub mod category_commands;
pub mod settings_commands;

use tauri::{Runtime, Webview};

use crate::error::{AppError, AppResult};

pub fn is_trusted_webview_label(label: &str) -> bool {
    label == "main"
}

/// Defense-in-depth IPC guard ensuring only the trusted local `main` webview
/// can invoke backend Rust commands. Remote agent webviews (`agent-view-*`) are rejected.
pub fn ensure_trusted_webview<R: Runtime>(webview: &Webview<R>) -> AppResult<()> {
    if is_trusted_webview_label(webview.label()) {
        Ok(())
    } else {
        tracing::error!(
            webview_label = %webview.label(),
            "Rejected IPC call from untrusted webview"
        );
        Err(AppError::Security(
            "Untrusted webview is not permitted to invoke application commands".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::is_trusted_webview_label;

    #[test]
    fn trusted_label_contract_allows_only_main() {
        assert!(is_trusted_webview_label("main"));
        assert!(!is_trusted_webview_label("agent-view-123"));
        assert!(!is_trusted_webview_label("agent-chrome-123"));
        assert!(!is_trusted_webview_label(""));
    }
}
