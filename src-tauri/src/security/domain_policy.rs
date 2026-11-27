use std::collections::BTreeSet;

use crate::security::url_validator::normalize_domain_entry;

/// Extracts the normalized homepage host and, when prefixed with `www.`, its apex host.
pub fn extract_homepage_hosts(homepage_url: &str) -> Vec<String> {
    let Ok(parsed) = url::Url::parse(homepage_url) else {
        return Vec::new();
    };
    let Some(raw_host) = parsed.host_str() else {
        return Vec::new();
    };
    let host = raw_host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return Vec::new();
    }
    let mut hosts = vec![host.clone()];
    if let Some(apex) = host.strip_prefix("www.") {
        if !apex.is_empty() {
            hosts.push(apex.to_string());
        }
    }
    hosts
}

/// Builds the effective deduplicated list of allowed domains for a category.
pub fn build_effective_allowed_hosts(
    homepage_url: &str,
    trusted_auth_domains: &[String],
) -> Vec<String> {
    let mut set = BTreeSet::new();
    for host in extract_homepage_hosts(homepage_url) {
        set.insert(host);
    }
    for raw in trusted_auth_domains {
        if let Ok(domain) = normalize_domain_entry(raw) {
            set.insert(domain);
        }
    }
    set.into_iter().collect()
}

/// Validates a hostname against the allowlist using exact or dot-boundary subdomain matching.
///
/// Security invariant: Never performs substring matching; `chatgpt.com` allows `chatgpt.com`
/// and `auth.chatgpt.com`, while blocking `chatgpt.com.attacker.com`, `evil-chatgpt.com`,
/// and `attacker-chatgpt.com`.
pub fn is_host_allowed(target_host: &str, allowed_hosts: &[String]) -> bool {
    let host = target_host
        .trim()
        .trim_end_matches('.')
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();

    if host.is_empty() {
        return false;
    }

    allowed_hosts.iter().any(|allowed| {
        let domain = allowed.trim().trim_end_matches('.').to_ascii_lowercase();
        if domain.is_empty() {
            return false;
        }
        host == domain || host.ends_with(&format!(".{domain}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_exact_and_subdomain_matches_and_blocks_lookalikes() {
        let allowed = build_effective_allowed_hosts(
            "https://www.chatgpt.com",
            &["accounts.google.com".into(), "auth.openai.com".into()],
        );

        assert!(is_host_allowed("chatgpt.com", &allowed));
        assert!(is_host_allowed("www.chatgpt.com", &allowed));
        assert!(is_host_allowed("auth.chatgpt.com", &allowed));
        assert!(is_host_allowed("CHATGPT.COM", &allowed));
        assert!(is_host_allowed("accounts.google.com", &allowed));
        assert!(is_host_allowed("auth.openai.com", &allowed));

        assert!(!is_host_allowed("chatgpt.com.attacker.com", &allowed));
        assert!(!is_host_allowed("evil-chatgpt.com", &allowed));
        assert!(!is_host_allowed("attacker-chatgpt.com", &allowed));
        assert!(!is_host_allowed("google.com", &allowed));
        assert!(!is_host_allowed("", &allowed));
    }
}
