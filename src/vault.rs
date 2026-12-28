//! Credentials are keyed to a single login AND a single verified server key.
use crate::host::{Host, Key, Result, valid_secret};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

pub type Secret = Zeroizing<String>;
pub const UNAVAILABLE: &str = "System credential storage is unavailable or locked.";

pub fn account(host: &Host, key: &Key) -> String {
    let mut sha = Sha256::new();
    for field in [host.id.as_str(), &host.endpoint(), &host.user] {
        sha.update(field.as_bytes());
        sha.update([0]);
    }
    sha.update(key.digest);
    format!("TuxShell Rust/{:x}", sha.finalize())
}
pub trait Vault: Send + Sync {
    fn load(&self, id: &str) -> Result<Secret>;
    fn save(&self, id: &str, value: &str) -> Result<()>;
    fn erase(&self, id: &str) -> Result<()>;
}

pub struct Native;
#[cfg(windows)]
mod windows {
    use super::*;
    use windows_sys::Win32::{
        Foundation::{
            ERROR_ACCESS_DENIED, ERROR_NO_SUCH_LOGON_SESSION, ERROR_NOT_FOUND, GetLastError,
        },
        Security::Credentials::*,
    };
    use zeroize::Zeroize;
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }
    fn error(code: u32) -> &'static str {
        match code {
            ERROR_ACCESS_DENIED => "Windows denied access to Credential Manager.",
            ERROR_NO_SUCH_LOGON_SESSION => {
                "Credential Manager is unavailable in this Windows logon session."
            }
            ERROR_NOT_FOUND => "The saved password was removed from Credential Manager.",
            _ => UNAVAILABLE,
        }
    }
    impl Vault for Native {
        fn load(&self, id: &str) -> Result<Secret> {
            let target = wide(id);
            let mut item = std::ptr::null_mut();
            // The OS owns this allocation until CredFree. Copy only the requested
            // blob and clear it before release, including on invalid UTF-8.
            unsafe {
                if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut item) == 0 {
                    return Err(error(GetLastError()));
                }
                if item.is_null() {
                    return Err(UNAVAILABLE);
                }
                let len = (*item).CredentialBlobSize as usize;
                let blob = (*item).CredentialBlob;
                let value = if blob.is_null() || len == 0 {
                    Err(UNAVAILABLE)
                } else {
                    let bytes = std::slice::from_raw_parts_mut(blob, len);
                    let res = std::str::from_utf8(bytes)
                        .ok()
                        .filter(|v| valid_secret(v, false))
                        .map(|s| Secret::new(s.to_owned()))
                        .ok_or(UNAVAILABLE);
                    bytes.zeroize();
                    res
                };
                CredFree(item.cast());
                value
            }
        }
        fn save(&self, id: &str, value: &str) -> Result<()> {
            if !valid_secret(value, false) || value.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize {
                return Err(UNAVAILABLE);
            }
            let mut target = wide(id);
            let mut user = wide("TuxShell");
            let mut secret = Zeroizing::new(value.as_bytes().to_vec());
            let item = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: target.as_mut_ptr(),
                UserName: user.as_mut_ptr(),
                CredentialBlobSize: secret.len() as u32,
                CredentialBlob: secret.as_mut_ptr(),
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                ..Default::default()
            };
            // All pointers refer to owned buffers that live through this synchronous call.
            unsafe {
                if CredWriteW(&item, 0) == 0 {
                    return Err(error(GetLastError()));
                }
            }
            Ok(())
        }
        fn erase(&self, id: &str) -> Result<()> {
            let target = wide(id);
            // Deleting an already removed entry also clears the stale local flag.
            unsafe {
                if CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) == 0 {
                    let code = GetLastError();
                    if code != ERROR_NOT_FOUND {
                        return Err(error(code));
                    }
                }
            }
            Ok(())
        }
    }
}
#[cfg(target_os = "linux")]
mod linux;
#[cfg(not(any(windows, target_os = "linux")))]
impl Vault for Native {
    fn load(&self, _: &str) -> Result<Secret> {
        Err(UNAVAILABLE)
    }
    fn save(&self, _: &str, _: &str) -> Result<()> {
        Err(UNAVAILABLE)
    }
    fn erase(&self, _: &str) -> Result<()> {
        Err(UNAVAILABLE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vault_keys_are_bound_to_approved_login() {
        let mut h = Host {
            id: "aa".into(),
            address: "127.0.0.1".into(),
            user: "casey".into(),
            ..Host::new()
        };
        let mut k = Key {
            digest: [0; 32],
            algorithm: "ssh-ed25519".into(),
        };
        let id = account(&h, &k);
        assert!(!id.contains("casey"));
        assert!(!id.contains("127.0.0.1"));
        h.name = "Renamed".into();
        assert_eq!(id, account(&h, &k));
        k.digest[0] = 1;
        assert_ne!(id, account(&h, &k));
        k.digest[0] = 0;
        h.user.push('a');
        assert_ne!(id, account(&h, &k));
        h.user.pop();
        h.port += 1;
        assert_ne!(id, account(&h, &k));
        h.port -= 1;
        h.id.push('b');
        assert_ne!(id, account(&h, &k));
    }
}
