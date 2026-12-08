//! Known email providers for the quick setup: their SMTP server, and where to make the app
//! password they require (opened in the default browser). Picked from the address's domain.

use crate::entities::SmtpSecurity;

#[derive(Debug, Clone, PartialEq)]
pub struct EmailPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub domains: &'static [&'static str],
    pub host: &'static str,
    pub port: u16,
    pub security: SmtpSecurity,
    /// Where to make an app password (or the account's security page that leads to it).
    pub password_page: &'static str,
    /// What to do on that page, in order.
    pub steps: &'static [&'static str],
    /// A caveat shown with the preset.
    pub note: Option<&'static str>,
    /// Said when the server rejects the login.
    pub login_hint: &'static str,
}

const PRESETS: &[EmailPreset] = &[
    EmailPreset {
        id: "gmail",
        name: "Gmail",
        domains: &["gmail.com", "googlemail.com"],
        host: "smtp.gmail.com",
        port: 587,
        security: SmtpSecurity::StartTls,
        password_page: "https://myaccount.google.com/apppasswords",
        steps: &[
            "Sign in to Google if asked. App passwords need 2-Step Verification: if the page says they aren't available, turn it on first (Security → 2-Step Verification).",
            "Type a name such as \"investment-app\" and click Create.",
            "Copy the 16-letter password Google shows (spaces don't matter) and paste it below.",
        ],
        note: None,
        login_hint: "Gmail refused the login: use an app password, not your Google password, and check 2-Step Verification is on.",
    },
    EmailPreset {
        id: "icloud",
        name: "iCloud Mail",
        domains: &["icloud.com", "me.com", "mac.com"],
        host: "smtp.mail.me.com",
        port: 587,
        security: SmtpSecurity::StartTls,
        password_page: "https://account.apple.com/account/manage",
        steps: &[
            "Sign in with your Apple Account.",
            "Open Sign-In and Security → App-Specific Passwords, and create one named \"investment-app\".",
            "Copy it and paste it below.",
        ],
        note: None,
        login_hint: "iCloud refused the login: use an app-specific password, not your Apple Account password.",
    },
    EmailPreset {
        id: "yahoo",
        name: "Yahoo Mail",
        domains: &["yahoo.com", "yahoo.co.uk", "ymail.com", "rocketmail.com"],
        host: "smtp.mail.yahoo.com",
        port: 465,
        security: SmtpSecurity::Tls,
        password_page: "https://login.yahoo.com/account/security",
        steps: &[
            "Sign in to Yahoo if asked.",
            "Under \"How you sign in\", choose Generate app password, name it \"investment-app\".",
            "Copy the password and paste it below.",
        ],
        note: None,
        login_hint: "Yahoo refused the login: use an app password, not your Yahoo password.",
    },
    EmailPreset {
        id: "fastmail",
        name: "Fastmail",
        domains: &["fastmail.com", "fastmail.fm"],
        host: "smtp.fastmail.com",
        port: 465,
        security: SmtpSecurity::Tls,
        password_page: "https://app.fastmail.com/settings/security/apps",
        steps: &[
            "Sign in to Fastmail if asked.",
            "Create a new app password with access to SMTP, named \"investment-app\".",
            "Copy it and paste it below.",
        ],
        note: None,
        login_hint: "Fastmail refused the login: use an app password that allows SMTP.",
    },
    EmailPreset {
        id: "outlook",
        name: "Outlook.com / Hotmail",
        domains: &["outlook.com", "hotmail.com", "hotmail.co.uk", "live.com", "live.co.uk", "msn.com"],
        host: "smtp-mail.outlook.com",
        port: 587,
        security: SmtpSecurity::StartTls,
        password_page: "https://account.live.com/proofs/AppPassword",
        steps: &[
            "Sign in to Microsoft if asked (app passwords need two-step verification on).",
            "Create a new app password.",
            "Copy it and paste it below.",
        ],
        note: Some("Microsoft is phasing out password logins for SMTP on Outlook.com: this may be refused. Gmail is the safest choice."),
        login_hint: "Outlook.com refused the login: Microsoft may no longer accept app passwords for SMTP on this account. Try a Gmail address instead.",
    },
];

pub fn presets() -> &'static [EmailPreset] {
    PRESETS
}

pub fn by_id(id: &str) -> Option<&'static EmailPreset> {
    PRESETS.iter().find(|p| p.id == id)
}

/// The preset for an address's domain (case-insensitive), if it's a known provider.
pub fn detect(address: &str) -> Option<&'static EmailPreset> {
    let domain = address.trim().rsplit_once('@')?.1.to_lowercase();
    PRESETS.iter().find(|p| p.domains.contains(&domain.as_str()))
}

/// A plausible single address: one `@`, something before it, a dot in the domain, no spaces.
pub fn looks_like_address(address: &str) -> bool {
    let a = address.trim();
    match a.split_once('@') {
        Some((user, domain)) => {
            !user.is_empty() && !domain.contains('@') && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.') && !a.chars().any(char::is_whitespace)
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_the_provider_from_the_domain() {
        assert_eq!(detect("Me@GMail.com").map(|p| p.id), Some("gmail"));
        assert_eq!(detect(" someone@icloud.com ").map(|p| p.host), Some("smtp.mail.me.com"));
        assert_eq!(detect("x@yahoo.co.uk").map(|p| (p.port, p.security)), Some((465, SmtpSecurity::Tls)));
        assert!(detect("me@example.org").is_none() && detect("no-at-sign").is_none());
    }

    #[test]
    fn presets_are_consistent() {
        for p in presets() {
            assert!(p.password_page.starts_with("https://"), "{}", p.id);
            assert_eq!(p.port == 465, p.security == SmtpSecurity::Tls, "{}", p.id);
            assert!(!p.steps.is_empty() && by_id(p.id) == Some(p));
        }
    }

    #[test]
    fn addresses() {
        assert!(looks_like_address("me@gmail.com"));
        for bad in ["", "me", "@gmail.com", "me@gmail", "me@@gmail.com", "me @gmail.com", "me@.com"] {
            assert!(!looks_like_address(bad), "{bad}");
        }
    }
}
