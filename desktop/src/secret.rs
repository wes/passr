//! Splitting a decrypted entry into the parts the detail view shows.
//!
//! Follows the de-facto pass convention: line 1 is the password, `key: value`
//! lines are fields, an `otpauth://` line is a one-time password, and anything
//! else is free-form notes.

use crate::otp::Totp;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Username,
    Url,
    Secret,
    Text,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub key: String,
    pub value: String,
    pub kind: FieldKind,
}

impl Field {
    pub fn concealed(&self) -> bool {
        self.kind == FieldKind::Secret
    }
}

#[derive(Clone, Debug)]
pub struct Secret {
    pub password: String,
    /// The first username-like field, shown at the top.
    pub username: Option<Field>,
    /// The first URL-like field, shown at the top.
    pub website: Option<Field>,
    pub otp: Option<Totp>,
    /// Every other field, in file order.
    pub fields: Vec<Field>,
    pub notes: String,
    /// The decrypted text, without its trailing newlines.
    pub raw: String,
}

impl Secret {
    pub fn parse(raw: &str) -> Self {
        let raw = raw.trim_end_matches(['\n', '\r']).to_string();
        let mut lines = raw.lines();
        let password = lines.next().unwrap_or_default().to_string();

        let mut username = None;
        let mut website = None;
        let mut otp = None;
        let mut fields = Vec::new();
        let mut notes: Vec<&str> = Vec::new();

        for line in lines {
            let trimmed = line.trim();
            if otp.is_none()
                && trimmed.starts_with("otpauth://")
                && let Some(parsed) = Totp::from_uri(trimmed)
            {
                otp = Some(parsed);
                continue;
            }

            if let Some((key, value)) = split_field(line) {
                // `otp: otpauth://…` and `totp: JBSWY3DP…` are common too.
                if otp.is_none() && is_otp_key(&key) {
                    let parsed = if value.starts_with("otpauth://") {
                        Totp::from_uri(&value)
                    } else {
                        Totp::from_secret(&value)
                    };
                    if let Some(parsed) = parsed {
                        otp = Some(parsed);
                        continue;
                    }
                }

                let kind = classify(&key, &value);
                let field = Field { key, value, kind };
                match field.kind {
                    FieldKind::Username if username.is_none() => username = Some(field),
                    FieldKind::Url if website.is_none() => website = Some(field),
                    _ => fields.push(field),
                }
            } else if !trimmed.is_empty() || !notes.is_empty() {
                notes.push(line);
            }
        }

        let notes = notes.join("\n").trim_end().to_string();
        Self {
            password,
            username,
            website,
            otp,
            fields,
            notes,
            raw,
        }
    }
}

/// `key: value`, where the key is a short run of word characters. URLs on
/// their own line (`https://…`) are deliberately not fields.
fn split_field(line: &str) -> Option<(String, String)> {
    let colon = line.find(':')?;
    let key = &line[..colon];
    let value = &line[colon + 1..];
    if value.starts_with("//") {
        return None;
    }
    let key_trimmed = key.trim();
    if key_trimmed.is_empty()
        || key_trimmed.chars().count() > 32
        || !key_trimmed
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-' | '.'))
    {
        return None;
    }
    Some((key_trimmed.to_string(), value.trim().to_string()))
}

fn is_otp_key(key: &str) -> bool {
    matches!(
        key.to_lowercase().as_str(),
        "otp" | "totp" | "otpauth" | "2fa" | "mfa"
    )
}

fn classify(key: &str, value: &str) -> FieldKind {
    let k = key.to_lowercase();
    let k = k.as_str();
    if matches!(
        k,
        "user" | "username" | "login" | "email" | "e-mail" | "mail" | "account" | "user name"
    ) {
        return FieldKind::Username;
    }
    if matches!(
        k,
        "url" | "website" | "site" | "web" | "link" | "uri" | "homepage" | "host"
    ) || value.starts_with("https://")
        || value.starts_with("http://")
    {
        return FieldKind::Url;
    }
    const SECRET_PREFIXES: &[&str] = &[
        "otp",
        "secret",
        "token",
        "pin",
        "api_key",
        "api-key",
        "api key",
        "apikey",
        "private_key",
        "private-key",
        "private key",
        "passphrase",
        "password",
        "pass",
        "recovery",
        "cvv",
        "cvc",
        "security code",
    ];
    if SECRET_PREFIXES.iter().any(|p| k.starts_with(p)) {
        return FieldKind::Secret;
    }
    FieldKind::Text
}

/// Turn a URL field into something a browser can open.
pub fn openable_url(value: &str) -> Option<String> {
    let v = value.trim();
    if v.is_empty() || v.contains(char::is_whitespace) {
        return None;
    }
    if v.starts_with("https://") || v.starts_with("http://") {
        return Some(v.to_string());
    }
    if v.contains('.') && !v.contains("://") {
        return Some(format!("https://{v}"));
    }
    None
}

/// The host of a URL, for display: `https://github.com/login` → `github.com`.
pub fn display_host(value: &str) -> String {
    let v = value.trim();
    let without_scheme = v.split_once("://").map(|(_, rest)| rest).unwrap_or(v);
    without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(without_scheme)
        .trim_start_matches("www.")
        .to_string()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StrengthLevel {
    Empty,
    Weak,
    Fair,
    Strong,
    Excellent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strength {
    pub bits: u32,
    pub level: StrengthLevel,
    /// 0..=1, for the meter.
    pub ratio: f32,
}

impl StrengthLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Empty => "Empty",
            Self::Weak => "Weak",
            Self::Fair => "Fair",
            Self::Strong => "Strong",
            Self::Excellent => "Excellent",
        }
    }
}

/// Rough Shannon-style estimate: charset size ^ length, discounted for
/// repetition. Good enough to tell "hunter2" from a 32-char generated secret.
pub fn strength(pw: &str) -> Strength {
    if pw.is_empty() {
        return Strength {
            bits: 0,
            level: StrengthLevel::Empty,
            ratio: 0.0,
        };
    }
    let mut charset = 0u32;
    if pw.chars().any(|c| c.is_ascii_lowercase()) {
        charset += 26;
    }
    if pw.chars().any(|c| c.is_ascii_uppercase()) {
        charset += 26;
    }
    if pw.chars().any(|c| c.is_ascii_digit()) {
        charset += 10;
    }
    if pw.chars().any(|c| !c.is_ascii_alphanumeric()) {
        charset += 33;
    }
    let len = pw.chars().count() as f32;
    let unique = pw.chars().collect::<std::collections::HashSet<_>>().len() as f32;
    let effective = len * (unique / len * 1.4).min(1.0);
    let bits = (effective * (charset.max(2) as f32).log2()).round() as u32;
    let level = match bits {
        0..40 => StrengthLevel::Weak,
        40..60 => StrengthLevel::Fair,
        60..90 => StrengthLevel::Strong,
        _ => StrengthLevel::Excellent,
    };
    Strength {
        bits,
        level,
        ratio: (bits as f32 / 128.0).min(1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_usual_shape() {
        let s = Secret::parse(
            "hunter2\nusername: wes@example.com\nurl: https://example.com/login\n\
             otpauth://totp/Example:wes?secret=JBSWY3DPEHPK3PXP&issuer=Example\n\
             pin: 1234\nnote: hi\n\nAnything else\nis notes\n\n",
        );
        assert_eq!(s.password, "hunter2");
        assert_eq!(s.username.unwrap().value, "wes@example.com");
        assert_eq!(s.website.unwrap().value, "https://example.com/login");
        assert!(s.otp.is_some());
        assert_eq!(s.fields.len(), 2);
        assert!(s.fields[0].concealed());
        assert!(!s.fields[1].concealed());
        assert_eq!(s.notes, "Anything else\nis notes");
        assert!(!s.raw.ends_with('\n'));
    }

    #[test]
    fn bare_url_lines_are_notes_not_fields() {
        let s = Secret::parse("pw\nhttps://example.com\n");
        assert!(s.website.is_none());
        assert_eq!(s.notes, "https://example.com");
    }

    #[test]
    fn otp_field_with_bare_secret() {
        let s = Secret::parse("pw\ntotp: JBSWY3DPEHPK3PXP\n");
        assert!(s.otp.is_some());
        assert!(s.fields.is_empty());
    }

    #[test]
    fn second_username_stays_a_field() {
        let s = Secret::parse("pw\nuser: a\nemail: b\n");
        assert_eq!(s.username.unwrap().value, "a");
        assert_eq!(s.fields.len(), 1);
    }

    #[test]
    fn hosts() {
        assert_eq!(display_host("https://www.github.com/login"), "github.com");
        assert_eq!(display_host("example.org"), "example.org");
        assert_eq!(openable_url("example.org").unwrap(), "https://example.org");
        assert!(openable_url("not a url").is_none());
    }

    #[test]
    fn strength_orders_sensibly() {
        assert_eq!(strength("").level, StrengthLevel::Empty);
        assert_eq!(strength("hunter2").level, StrengthLevel::Weak);
        assert_eq!(strength("aaaaaaaaaaaaaaaaaaaa").level, StrengthLevel::Weak);
        assert!(strength("Xk9#mP2$vL7@qR4!nB8&").bits >= 90);
    }
}
