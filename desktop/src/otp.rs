//! Time-based one-time passwords (RFC 6238), from `otpauth://` URIs as
//! pass-otp stores them.

use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, Mac};

macro_rules! hmac {
    ($digest:ty, $key:expr, $msg:expr) => {{
        let mut mac =
            <Hmac<$digest> as Mac>::new_from_slice($key).expect("HMAC accepts any key length");
        mac.update($msg);
        mac.finalize().into_bytes().to_vec()
    }};
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    Sha1,
    Sha256,
    Sha512,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Totp {
    secret: Vec<u8>,
    pub digits: u32,
    pub period: u64,
    pub algorithm: Algorithm,
    pub issuer: Option<String>,
    pub account: Option<String>,
}

impl Totp {
    /// `otpauth://totp/Issuer:account?secret=…&issuer=…&digits=6&period=30`
    pub fn from_uri(uri: &str) -> Option<Self> {
        let rest = uri.trim().strip_prefix("otpauth://")?;
        let (kind, rest) = rest.split_once('/')?;
        if !kind.eq_ignore_ascii_case("totp") {
            return None;
        }
        let (label, query) = rest.split_once('?').unwrap_or((rest, ""));
        let label = percent_decode(label);

        let mut secret = None;
        let mut digits = 6;
        let mut period = 30;
        let mut algorithm = Algorithm::Sha1;
        let mut issuer = None;
        for pair in query.split('&') {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            let v = percent_decode(v);
            match k.to_ascii_lowercase().as_str() {
                "secret" => secret = base32_decode(&v),
                "digits" => digits = v.parse().ok().filter(|d| (6..=10).contains(d))?,
                "period" => period = v.parse().ok().filter(|p| *p > 0)?,
                "algorithm" => {
                    algorithm = match v.to_ascii_uppercase().as_str() {
                        "SHA1" => Algorithm::Sha1,
                        "SHA256" => Algorithm::Sha256,
                        "SHA512" => Algorithm::Sha512,
                        _ => return None,
                    }
                }
                "issuer" if !v.is_empty() => issuer = Some(v),
                _ => {}
            }
        }

        let (label_issuer, account) = match label.split_once(':') {
            Some((i, a)) => (Some(i.trim().to_string()), Some(a.trim().to_string())),
            None if !label.is_empty() => (None, Some(label.trim().to_string())),
            None => (None, None),
        };

        Some(Self {
            secret: secret?,
            digits,
            period,
            algorithm,
            issuer: issuer.or(label_issuer).filter(|s| !s.is_empty()),
            account: account.filter(|s| !s.is_empty()),
        })
    }

    /// A bare base32 secret with the usual defaults.
    pub fn from_secret(secret: &str) -> Option<Self> {
        Some(Self {
            secret: base32_decode(secret)?,
            digits: 6,
            period: 30,
            algorithm: Algorithm::Sha1,
            issuer: None,
            account: None,
        })
    }

    pub fn code_at(&self, unix_secs: u64) -> String {
        let counter = (unix_secs / self.period).to_be_bytes();
        let digest = match self.algorithm {
            Algorithm::Sha1 => hmac!(sha1::Sha1, &self.secret, &counter),
            Algorithm::Sha256 => hmac!(sha2::Sha256, &self.secret, &counter),
            Algorithm::Sha512 => hmac!(sha2::Sha512, &self.secret, &counter),
        };
        let offset = (digest[digest.len() - 1] & 0x0f) as usize;
        let bin = u32::from_be_bytes([
            digest[offset] & 0x7f,
            digest[offset + 1],
            digest[offset + 2],
            digest[offset + 3],
        ]);
        let modulus = 10u64.pow(self.digits);
        format!(
            "{:0width$}",
            bin as u64 % modulus,
            width = self.digits as usize
        )
    }

    /// The current code and how far through its period we are (0..1).
    pub fn now(&self) -> (String, f32, u64) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let secs = now.as_secs();
        let into = (secs % self.period) as f32 + now.subsec_millis() as f32 / 1000.0;
        let remaining = self.period - secs % self.period;
        (self.code_at(secs), into / self.period as f32, remaining)
    }
}

/// "123456" → "123 456", "12345678" → "1234 5678".
pub fn group_code(code: &str) -> String {
    let mid = code.len() / 2;
    format!("{} {}", &code[..mid], &code[mid..])
}

fn base32_decode(input: &str) -> Option<Vec<u8>> {
    let mut bits: u64 = 0;
    let mut nbits = 0u32;
    let mut out = Vec::new();
    for c in input.chars() {
        if c == '=' || c == ' ' || c == '-' {
            continue;
        }
        let v = match c.to_ascii_uppercase() {
            c @ 'A'..='Z' => c as u64 - 'A' as u64,
            c @ '2'..='7' => c as u64 - '2' as u64 + 26,
            _ => return None,
        };
        bits = (bits << 5) | v;
        nbits += 5;
        if nbits >= 8 {
            nbits -= 8;
            out.push((bits >> nbits) as u8);
            bits &= (1 << nbits) - 1;
        }
    }
    (!out.is_empty()).then_some(out)
}

fn percent_decode(s: &str) -> String {
    percent_encoding::percent_decode_str(&s.replace('+', " "))
        .decode_utf8_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    // RFC 6238 appendix B test vectors.
    #[test]
    fn rfc6238_vectors() {
        let sha1 = Totp {
            secret: b"12345678901234567890".to_vec(),
            digits: 8,
            period: 30,
            algorithm: Algorithm::Sha1,
            issuer: None,
            account: None,
        };
        assert_eq!(sha1.code_at(59), "94287082");
        assert_eq!(sha1.code_at(1111111109), "07081804");
        assert_eq!(sha1.code_at(20000000000), "65353130");

        let sha256 = Totp {
            secret: b"12345678901234567890123456789012".to_vec(),
            algorithm: Algorithm::Sha256,
            ..sha1.clone()
        };
        assert_eq!(sha256.code_at(59), "46119246");

        let sha512 = Totp {
            secret: b"1234567890123456789012345678901234567890123456789012345678901234".to_vec(),
            algorithm: Algorithm::Sha512,
            ..sha1
        };
        assert_eq!(sha512.code_at(59), "90693936");
    }

    #[test]
    fn parses_uri() {
        let t = Totp::from_uri(
            "otpauth://totp/ACME%20Co:john@example.com?secret=JBSWY3DPEHPK3PXP&issuer=ACME%20Co&period=60",
        )
        .unwrap();
        assert_eq!(t.issuer.as_deref(), Some("ACME Co"));
        assert_eq!(t.account.as_deref(), Some("john@example.com"));
        assert_eq!(t.period, 60);
        assert_eq!(t.digits, 6);
        assert_eq!(t.secret, b"Hello!\xde\xad\xbe\xef");
    }

    #[test]
    fn rejects_hotp_and_garbage() {
        assert!(Totp::from_uri("otpauth://hotp/x?secret=JBSWY3DP&counter=1").is_none());
        assert!(Totp::from_uri("otpauth://totp/x?secret=not*base32").is_none());
        assert!(Totp::from_secret("").is_none());
    }

    #[test]
    fn groups() {
        assert_eq!(group_code("123456"), "123 456");
        assert_eq!(group_code("12345678"), "1234 5678");
    }
}
