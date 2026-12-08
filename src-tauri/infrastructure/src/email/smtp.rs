//! The `Notifier` over SMTP (`lettre`, rustls with the webpki roots). STARTTLS on 587 or TLS on
//! 465; the password comes from the secret store for each send and never appears in errors.

use std::time::Duration;

use invest_core::entities::{EmailSettings, SmtpSecurity};
use invest_core::ports::{Email, Notifier, PortError};
use lettre::message::{Mailbox, header::ContentType};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};

pub struct SmtpNotifier;

fn err(e: impl std::fmt::Display) -> PortError {
    PortError::Email(e.to_string())
}

fn mailbox(what: &str, s: &str) -> Result<Mailbox, PortError> {
    s.trim().parse().map_err(|_| PortError::Email(format!("{what} \"{s}\" is not an email address")))
}

/// The message as it will be sent (also for tests).
pub(crate) fn message(settings: &EmailSettings, email: &Email) -> Result<Message, PortError> {
    Message::builder()
        .from(mailbox("from", &settings.from)?)
        .to(mailbox("to", &settings.to)?)
        .subject(&email.subject)
        .header(ContentType::TEXT_PLAIN)
        .body(email.body.clone())
        .map_err(err)
}

impl Notifier for SmtpNotifier {
    fn send(&self, settings: &EmailSettings, password: Option<&str>, email: &Email) -> Result<(), PortError> {
        if !settings.is_set() {
            return Err(PortError::Email("set the SMTP server, from and to in Notifications first".into()));
        }
        let msg = message(settings, email)?;
        let host = settings.smtp_host.trim();
        let builder = match settings.security {
            SmtpSecurity::StartTls => SmtpTransport::starttls_relay(host),
            SmtpSecurity::Tls => SmtpTransport::relay(host),
        }
        .map_err(err)?;
        let default_port = match settings.security {
            SmtpSecurity::StartTls => 587,
            SmtpSecurity::Tls => 465,
        };
        let mut builder = builder.port(if settings.smtp_port == 0 { default_port } else { settings.smtp_port }).timeout(Some(Duration::from_secs(30)));
        if let Some(p) = password.filter(|p| !p.is_empty()) {
            let user = if settings.username.trim().is_empty() { settings.from.trim() } else { settings.username.trim() };
            builder = builder.credentials(Credentials::new(user.into(), p.into()));
        }
        let redact = |e: lettre::transport::smtp::Error| {
            let m = e.to_string();
            PortError::Email(match password {
                Some(p) if !p.is_empty() => m.replace(p, "<password>"),
                _ => m,
            })
        };
        builder.build().send(&msg).map(|_| ()).map_err(redact)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_plain_text_message_and_checks_addresses() {
        let s = EmailSettings { smtp_host: "smtp.example.org".into(), smtp_port: 587, security: SmtpSecurity::StartTls, username: String::new(), from: "Invest <me@example.org>".into(), to: "me@example.org".into() };
        let m = message(&s, &Email { subject: "Time to rebalance".into(), body: "US equity: +6 points".into() }).unwrap();
        let raw = String::from_utf8(m.formatted()).unwrap();
        assert!(raw.contains("Subject: Time to rebalance") && raw.contains("To: me@example.org") && raw.contains("US equity: +6 points"));
        assert!(message(&EmailSettings { to: "not an address".into(), ..s.clone() }, &Email { subject: "x".into(), body: "y".into() }).is_err());
        assert!(SmtpNotifier.send(&EmailSettings::default(), None, &Email { subject: "x".into(), body: "y".into() }).is_err());
    }
}
