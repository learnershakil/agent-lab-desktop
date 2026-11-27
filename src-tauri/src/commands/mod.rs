pub mod agent_commands;
pub mod browser_commands;
pub mod category_commands;
pub mod settings_commands;

use tauri::{Runtime, Webview};

use crate::error::{AppError, AppResult};

/// Defense-in-depth IPC guard ensuring only trusted local webviews (`main` and
/// `agent-chrome-*`) can invoke backend Rust commands.
pub fn ensure_trusted_webview<R: Runtime>(webview: &Webview<R>) -> AppResult<()> {
    let label = webview.label();
    if label == "main" || label.starts_with("agent-chrome-") {
        Ok(())
    } else {
        tracing::error!(webview_label = %label, "Rejected IPC call from untrusted webview");
        Err(AppError::Security(
            "Untrusted webview is not permitted to invoke application commands".into(),
        ))
    }
}
