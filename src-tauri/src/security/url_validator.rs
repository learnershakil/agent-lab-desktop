use url::Url;

use crate::error::{AppError, AppResult};

/// Validated and normalized website URL along with its canonical lowercase hostname.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedWebsiteUrl {
    pub url: String,
    pub host: String,
}

/// Normalizes and validates a category homepage URL.
///
/// Rules enforced:
/// - Rejects empty/whitespace strings.
/// - Prepends `https://` only when no explicit URI scheme is present so schemes like
///   `ftp://` or `javascript:` are caught and rejected rather than wrapped.
/// - Permits only `http` and `https`.
/// - Rejects embedded credentials (`user:pass@host`) to prevent deceptive URL spoofing.
/// - Requires a valid non-empty host.
/// - Strips a trailing slash when the path is `/` for canonical storage.
pub fn normalize_website_url(raw: &str) -> AppResult<NormalizedWebsiteUrl> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Website URL cannot be empty".into()));
    }

    let with_scheme = if has_explicit_scheme(trimmed) {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };

    let parsed = Url::parse(&with_scheme)
        .map_err(|e| AppError::Validation(format!("Invalid website URL '{trimmed}': {e}")))?;

    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return Err(AppError::Validation(format!(
            "Unsupported URL scheme '{}': only HTTP and HTTPS are allowed",
            parsed.scheme()
        )));
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::Validation(
            "Website URLs must not contain embedded username or password credentials".into(),
        ));
    }

    let host = parsed
        .host_str()
        .ok_or_else(|| AppError::Validation("Website URL must include a valid hostname".into()))?
        .trim_end_matches('.')
        .to_ascii_lowercase();

    if host.is_empty() {
        return Err(AppError::Validation(
            "Website URL hostname cannot be empty".into(),
        ));
    }

    let mut canonical = parsed.to_string();
    if parsed.path() == "/" && parsed.query().is_none() && parsed.fragment().is_none() {
        canonical = canonical.trim_end_matches('/').to_string();
    }

    Ok(NormalizedWebsiteUrl {
        url: canonical,
        host,
    })
}

/// Normalizes a trusted domain entry (accepts either `accounts.google.com` or `https://accounts.google.com/...`).
pub fn normalize_domain_entry(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Domain entry cannot be empty".into()));
    }

    let candidate = if trimmed.contains("://") {
        let parsed = Url::parse(trimmed)
            .map_err(|e| AppError::Validation(format!("Invalid domain '{trimmed}': {e}")))?;
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return Err(AppError::Validation(
                "Trusted domain must use HTTP/HTTPS or a bare hostname".into(),
            ));
        }
        if !parsed.username().is_empty() || parsed.password().is_some() {
            return Err(AppError::Validation(
                "Trusted domain cannot contain embedded credentials".into(),
            ));
        }
        parsed
            .host_str()
            .ok_or_else(|| AppError::Validation("Missing hostname in domain entry".into()))?
            .to_string()
    } else {
        if has_explicit_scheme(trimmed) {
            return Err(AppError::Validation(format!(
                "Invalid scheme in trusted domain '{trimmed}'"
            )));
        }
        // Strip accidental port or trailing path
        let without_path = trimmed.split('/').next().unwrap_or("");
        let without_port = without_path.split(':').next().unwrap_or("");
        without_port.to_string()
    };

    let host = candidate.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty()
        || host.contains(char::is_whitespace)
        || host.starts_with('*')
        || host.contains("..")
        || host.starts_with('.')
    {
        return Err(AppError::Validation(format!(
            "Invalid domain hostname: '{trimmed}'"
        )));
    }

    // Validate host parses cleanly through `url::Url`
    let probe = format!("https://{host}");
    let parsed = Url::parse(&probe)
        .map_err(|_| AppError::Validation(format!("Invalid domain hostname: '{trimmed}'")))?;
    let verified_host = parsed
        .host_str()
        .ok_or_else(|| AppError::Validation(format!("Invalid domain hostname: '{trimmed}'")))?
        .to_ascii_lowercase();

    Ok(verified_host)
}

/// Checks whether a string begins with an RFC-3986 URI scheme (`scheme:`).
fn has_explicit_scheme(input: &str) -> bool {
    let Some(colon_idx) = input.find(':') else {
        return false;
    };
    if colon_idx == 0 {
        return false;
    }
    let prefix = &input[..colon_idx];
    let mut chars = prefix.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    // Distinguish `localhost:3000` (port) from `ftp://` or `javascript:`
    let after_colon = &input[colon_idx + 1..];
    if !after_colon.starts_with("//")
        && after_colon
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .count()
            > 0
        && after_colon
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit())
    {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_valid_urls_and_prepends_https() {
        let res = normalize_website_url("chatgpt.com").unwrap();
        assert_eq!(res.url, "https://chatgpt.com");
        assert_eq!(res.host, "chatgpt.com");

        let res2 = normalize_website_url("  https://GEMINI.Google.com/  ").unwrap();
        assert_eq!(res2.url, "https://gemini.google.com");
        assert_eq!(res2.host, "gemini.google.com");

        let res3 = normalize_website_url("http://localhost:3000/app").unwrap();
        assert_eq!(res3.url, "http://localhost:3000/app");
        assert_eq!(res3.host, "localhost");

        let res4 = normalize_website_url("localhost:5173").unwrap();
        assert_eq!(res4.url, "https://localhost:5173");
        assert_eq!(res4.host, "localhost");
    }

    #[test]
    fn rejects_empty_malformed_dangerous_schemes_and_credentials() {
        assert!(normalize_website_url("").is_err());
        assert!(normalize_website_url("   ").is_err());
        assert!(normalize_website_url("ftp://example.com").is_err());
        assert!(normalize_website_url("file:///etc/passwd").is_err());
        assert!(normalize_website_url("javascript:alert(1)").is_err());
        assert!(normalize_website_url("data:text/html,hi").is_err());
        assert!(normalize_website_url("https://user:pass@chatgpt.com").is_err());
        assert!(normalize_website_url("https://user@chatgpt.com").is_err());
        assert!(normalize_website_url("not a valid url !!!").is_err());
    }

    #[test]
    fn normalizes_trusted_domain_entries() {
        assert_eq!(
            normalize_domain_entry("  https://Accounts.Google.com/signin  ").unwrap(),
            "accounts.google.com"
        );
        assert_eq!(
            normalize_domain_entry("auth.openai.com").unwrap(),
            "auth.openai.com"
        );
        assert!(normalize_domain_entry("*.google.com").is_err());
        assert!(normalize_domain_entry("javascript:alert(1)").is_err());
        assert!(normalize_domain_entry("").is_err());
    }
}
