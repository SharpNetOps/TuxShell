//! Values shared by the local profile, connection worker and UI.
use crate::config::*;
use base64::{Engine as _, engine::general_purpose::STANDARD_NO_PAD};
use std::net::IpAddr;
use unicode_general_category::{GeneralCategory, get_general_category};
use uuid::Uuid;

pub type Result<T> = std::result::Result<T, &'static str>;
pub type Digest = [u8; DIGEST_LENGTH];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Host {
    pub id: String,
    pub name: String,
    pub address: String,
    pub port: u16,
    pub user: String,
    pub key_path: Option<String>,
    pub favorite: bool,
    pub last: Option<String>,
    pub saved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub digest: Digest,
    pub algorithm: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pin {
    pub address: String,
    pub port: u16,
    pub key: Key,
    pub verified: String,
}

pub fn safe(c: char) -> bool {
    !matches!(
        get_general_category(c),
        GeneralCategory::Control
            | GeneralCategory::Format
            | GeneralCategory::LineSeparator
            | GeneralCategory::ParagraphSeparator
    )
}
fn field(value: &str, limit: usize) -> bool {
    !value.is_empty() && value.encode_utf16().count() <= limit && value.chars().all(safe)
}
pub fn valid_secret(value: &str, passphrase: bool) -> bool {
    (passphrase || !value.is_empty()) && value.len() <= CREDENTIAL_LIMIT && !value.contains('\0')
}
pub const BAD_PORT: &str = "Enter a port from 1 to 65535.";
const BAD_ADDRESS: &str = "Enter a hostname, IPv4 address or IPv6 address without a port.";

pub fn canonical(raw: &str) -> Result<String> {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() || lower.len() > ADDRESS_INPUT_LIMIT || lower.contains('%') {
        return Err(BAD_ADDRESS);
    }
    let unwrapped = lower.strip_prefix('[').and_then(|s| s.strip_suffix(']'));
    let input = unwrapped.unwrap_or(&lower);
    if let Ok(ip) = input.parse::<IpAddr>() {
        if ip.is_multicast()
            || ip.is_unspecified()
            || (ip.is_ipv4() && (unwrapped.is_some() || input != ip.to_string()))
        {
            return Err(BAD_ADDRESS);
        }
        return Ok(ip.to_string());
    }
    let hostname = if let Some(name) = input.strip_suffix('.') {
        name
    } else {
        input
    };
    if unwrapped.is_some()
        || hostname.len() > DNS_MAXIMUM_LENGTH
        || hostname.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    {
        return Err(BAD_ADDRESS);
    }
    for label in hostname.split('.') {
        if label.is_empty()
            || label.len() > DNS_LABEL_MAXIMUM
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(BAD_ADDRESS);
        }
    }
    // A numeric address in a legacy hex form can otherwise alias a different endpoint on Windows.
    if hostname.split('.').all(|part| {
        part.bytes().all(|b| b.is_ascii_digit())
            || part
                .strip_prefix("0x")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit()))
    }) {
        return Err(BAD_ADDRESS);
    }
    Ok(hostname.to_owned())
}

fn endpoint(address: &str, port: u16) -> String {
    if address.contains(':') {
        format!("[{address}]:{port}")
    } else {
        format!("{address}:{port}")
    }
}
impl Host {
    pub fn new() -> Self {
        Self {
            port: DEFAULT_PORT as u16,
            ..Self::default()
        }
    }
    pub fn endpoint(&self) -> String {
        endpoint(&self.address, self.port)
    }
    pub fn login(&self) -> String {
        format!("{}@{}", self.user, self.endpoint())
    }
    pub fn same_login(&self, rhs: &Self) -> bool {
        self.address == rhs.address
            && self.port == rhs.port
            && self.user == rhs.user
            && self.key_path == rhs.key_path
    }
    pub fn matches(&self, filter: &str, favorites: bool) -> bool {
        if favorites && !self.favorite {
            return false;
        }
        let q = filter.trim().to_lowercase();
        q.is_empty()
            || self.name.to_lowercase().contains(&q)
            || self.endpoint().to_lowercase().contains(&q)
            || self.user.to_lowercase().contains(&q)
    }
    pub fn duplicate(&self) -> Self {
        Self {
            id: String::new(),
            name: format!("{}{DUPLICATE_SUFFIX}", self.name),
            last: None,
            saved: false,
            ..self.clone()
        }
    }
    pub fn normalize(mut self) -> Result<Self> {
        if !self.id.is_empty()
            && !Uuid::parse_str(&self.id).is_ok_and(|v| !v.is_nil() && v.to_string() == self.id)
        {
            return Err("Invalid host identifier.");
        }
        self.address = canonical(&self.address)?;
        self.name = self.name.trim().to_owned();
        if self.name.is_empty() {
            self.name = self.address.clone();
        }
        if !field(&self.name, DISPLAY_NAME_LIMIT) {
            return Err("Use a display name of up to 253 printable characters.");
        }
        if !(LOWEST_PORT..=HIGHEST_PORT).contains(&(self.port as usize)) {
            return Err(BAD_PORT);
        }
        self.user = self.user.trim().to_owned();
        if !field(&self.user, USERNAME_LIMIT) || self.user.contains(' ') {
            return Err("Enter an SSH username without spaces or control characters.");
        }
        if let Some(path) = &mut self.key_path {
            #[cfg(windows)]
            {
                *path = path.trim().replace('\\', "/");
            }
            let absolute = std::path::Path::new(path).is_absolute();
            if !absolute
                || path.starts_with("//")
                || path.starts_with(':')
                || !field(path, PRIVATE_KEY_PATH_LIMIT)
            {
                return Err("Select an absolute local path to your private key.");
            }
            self.saved = false;
        }
        Ok(self)
    }
}
impl Pin {
    pub fn endpoint(&self) -> String {
        endpoint(&self.address, self.port)
    }
}
impl Key {
    pub fn valid(&self) -> bool {
        !self.algorithm.is_empty()
            && self.algorithm.len() <= ALGORITHM_LABEL_MAXIMUM
            && self
                .algorithm
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._@+-".contains(&b))
    }
    pub fn display(&self) -> String {
        format!("SHA256:{}", STANDARD_NO_PAD.encode(self.digest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoints() {
        for v in [
            "example.org:2222",
            "me@orange",
            "-a",
            "127.1",
            "010.0.0.1",
            "1.2.3.456",
            "239.1.1.1",
            "[abc]",
            "0.0.0.0",
            "::",
            "ff02::1",
            "1::1%5",
            "a..b",
            "ab\ncd",
            "[1.2.3.4]",
            "a-",
            "0x7f000001",
        ] {
            assert!(canonical(v).is_err(), "{v}");
        }
        assert_eq!(canonical("  MY.HOST. ").unwrap(), "my.host");
        assert_eq!(canonical("[2001:0db8::00a]").unwrap(), "2001:db8::a");
        assert_eq!(canonical("::1").unwrap(), "::1");
        assert_eq!(endpoint("::1", 22), "[::1]:22");
        assert!(canonical(&"a".repeat(64)).is_err());
    }
    #[test]
    fn field_limits() {
        let mut h = Host {
            user: "alice".into(),
            address: "Test.Server".into(),
            ..Host::new()
        };
        assert_eq!(h.clone().normalize().unwrap().name, "test.server");
        for bad in ["x\u{202e}y", "x\u{e0001}y", "x\0y", "x\u{2028}y"] {
            h.name = bad.into();
            assert!(h.clone().normalize().is_err());
        }
        h.name = "🐧".repeat(126);
        assert!(h.clone().normalize().is_ok());
        h.name.push('🐧');
        assert!(h.clone().normalize().is_err());
        h.name.clear();
        h.user = "other user".into();
        assert!(h.normalize().is_err());
        assert!(valid_secret(&"é".repeat(2048), false));
        assert!(!valid_secret(&"é".repeat(2049), false));
        assert!(!valid_secret("", false));
        assert!(valid_secret("", true));
        assert!(!valid_secret("\0", true));
    }
    #[test]
    fn fingerprint_format() {
        let key = Key {
            algorithm: "ssh-ed25519".into(),
            digest: [0; 32],
        };
        assert!(key.valid());
        assert_eq!(key.display(), format!("SHA256:{}", "A".repeat(43)));
    }
}
