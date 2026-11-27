use url::Url;

use crate::security::domain_policy::is_host_allowed;

/// Decision produced by evaluating a navigation attempt against the active agent's policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavigationVerdict {
    Allow,
    Block { host: String, reason: String },
}

/// Evaluates whether a navigation URI is permitted under the active agent's category sandbox.
///
/// Policy rules:
/// - Internal browser engine schemes (`about`, `data`, `blob`) are always permitted.
/// - Dangerous or unsupported schemes (`file`, `ftp`, `ssh`, `javascript` top-level, etc.)
///   are always blocked.
/// - Subframes/subresources (`!is_main_frame`) are permitted inside the isolated WebView
///   so legitimate OAuth frames, CDNs, and embeds continue working.
/// - When `strict_sandbox` is `false`, top-level HTTP/HTTPS navigation is unrestricted
///   (while browser storage isolation remains enforced).
/// - When `strict_sandbox` is `true`, top-level HTTP/HTTPS navigation must match the
///   category's homepage domain or configured trusted authentication domains.
pub fn evaluate_navigation(
    raw_url: &str,
    strict_sandbox: bool,
    allowed_hosts: &[String],
    is_main_frame: bool,
) -> NavigationVerdict {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return NavigationVerdict::Block {
            host: String::new(),
            reason: "Blocked empty navigation URL.".into(),
        };
    }

    let Ok(parsed) = Url::parse(trimmed) else {
        return NavigationVerdict::Block {
            host: String::new(),
            reason: "Blocked malformed navigation URL.".into(),
        };
    };

    let scheme = parsed.scheme().to_ascii_lowercase();
    if matches!(scheme.as_str(), "about" | "data" | "blob") {
        return NavigationVerdict::Allow;
    }

    if scheme != "http" && scheme != "https" {
        return NavigationVerdict::Block {
            host: scheme.clone(),
            reason: format!("Scheme '{scheme}:' is blocked by browser security policy."),
        };
    }

    if !is_main_frame {
        return NavigationVerdict::Allow;
    }

    if !strict_sandbox {
        return NavigationVerdict::Allow;
    }

    let Some(host) = parsed.host_str() else {
        return NavigationVerdict::Block {
            host: String::new(),
            reason: "Blocked navigation without a valid hostname.".into(),
        };
    };
    let host_lower = host.trim_end_matches('.').to_ascii_lowercase();

    if is_host_allowed(&host_lower, allowed_hosts) {
        NavigationVerdict::Allow
    } else {
        NavigationVerdict::Block {
            host: host_lower.clone(),
            reason: format!("Domain '{host_lower}' is not permitted under Strict Agent Sandbox."),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::security::domain_policy::build_effective_allowed_hosts;

    #[test]
    fn enforces_strict_sandbox_on_main_frame_and_allows_oauth_and_subframes() {
        let allowed = build_effective_allowed_hosts(
            "https://chatgpt.com",
            &[
                "auth.openai.com".into(),
                "accounts.google.com".into(),
                "appleid.apple.com".into(),
            ],
        );

        assert_eq!(
            evaluate_navigation("https://chatgpt.com/c/123", true, &allowed, true),
            NavigationVerdict::Allow
        );
        assert_eq!(
            evaluate_navigation("https://auth.openai.com/authorize", true, &allowed, true),
            NavigationVerdict::Allow
        );
        assert_eq!(
            evaluate_navigation(
                "https://accounts.google.com/o/oauth2/v2/auth",
                true,
                &allowed,
                true
            ),
            NavigationVerdict::Allow
        );

        // Lookalike and unapproved top-level hosts blocked
        assert!(matches!(
            evaluate_navigation(
                "https://chatgpt.com.attacker.com/login",
                true,
                &allowed,
                true
            ),
            NavigationVerdict::Block { .. }
        ));
        assert!(matches!(
            evaluate_navigation("https://evil-chatgpt.com", true, &allowed, true),
            NavigationVerdict::Block { .. }
        ));
        assert!(matches!(
            evaluate_navigation("https://twitter.com", true, &allowed, true),
            NavigationVerdict::Block { .. }
        ));

        // Subframes permitted even when third-party
        assert_eq!(
            evaluate_navigation(
                "https://challenges.cloudflare.com/turnstile",
                true,
                &allowed,
                false
            ),
            NavigationVerdict::Allow
        );

        // Internal safe schemes permitted; dangerous schemes always blocked
        assert_eq!(
            evaluate_navigation("about:blank", true, &allowed, true),
            NavigationVerdict::Allow
        );
        assert!(matches!(
            evaluate_navigation("file:///etc/passwd", false, &allowed, true),
            NavigationVerdict::Block { .. }
        ));
        assert!(matches!(
            evaluate_navigation("javascript:alert(1)", false, &allowed, true),
            NavigationVerdict::Block { .. }
        ));

        // Open sandbox allows unapproved HTTP/HTTPS hosts on main frame
        assert_eq!(
            evaluate_navigation("https://example.org", false, &allowed, true),
            NavigationVerdict::Allow
        );
    }
}
