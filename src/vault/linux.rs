use super::*;
use std::ffi::{CStr, CString, c_char, c_int};

unsafe extern "C" {
    fn tuxshell_lookup(id: *const c_char) -> *mut c_char;
    fn tuxshell_store(id: *const c_char, password: *const c_char) -> c_int;
    fn tuxshell_erase(id: *const c_char) -> c_int;
    fn secret_password_free(password: *mut c_char);
}

fn identifier(id: &str) -> Result<CString> {
    CString::new(id).map_err(|_| UNAVAILABLE)
}

impl Vault for Native {
    fn load(&self, id: &str) -> Result<Secret> {
        let id = identifier(id)?;
        // libsecret returns NULL or an owned NUL-terminated password.
        unsafe {
            let ptr = tuxshell_lookup(id.as_ptr());
            if ptr.is_null() {
                return Err(UNAVAILABLE);
            }
            let value = CStr::from_ptr(ptr)
                .to_str()
                .ok()
                .filter(|s| valid_secret(s, false))
                .map(|s| Secret::new(s.to_owned()));
            secret_password_free(ptr);
            value.ok_or(UNAVAILABLE)
        }
    }

    fn save(&self, id: &str, value: &str) -> Result<()> {
        if !valid_secret(value, false) {
            return Err(UNAVAILABLE);
        }
        let id = identifier(id)?;
        let mut bytes = Zeroizing::new(Vec::with_capacity(value.len() + 1));
        bytes.extend_from_slice(value.as_bytes());
        bytes.push(0);
        // Both strings are NUL-terminated and live through the synchronous call.
        let ok = unsafe { tuxshell_store(id.as_ptr(), bytes.as_ptr().cast()) };
        (ok != 0).then_some(()).ok_or(UNAVAILABLE)
    }

    fn erase(&self, id: &str) -> Result<()> {
        let id = identifier(id)?;
        // The helper borrows the identifier only for this call.
        let ok = unsafe { tuxshell_erase(id.as_ptr()) };
        (ok != 0).then_some(()).ok_or(UNAVAILABLE)
    }
}

#[test]
#[ignore = "requires an unreachable session bus"]
fn missing_service() {
    let id = format!("TuxShell Rust/test-{}", uuid::Uuid::new_v4());
    assert!(Native.save(&id, "not stored").is_err());
    assert!(Native.load(&id).is_err());
    assert!(Native.erase(&id).is_err());
}

#[test]
#[ignore = "requires an isolated unlocked Secret Service"]
fn secret_service_round_trip() {
    let id = format!("TuxShell Rust/test-{}", uuid::Uuid::new_v4());
    assert!(Native.save(&id, "").is_err());
    assert!(Native.save(&id, "a\0b").is_err());
    Native.save(&id, " Æøå🔒\n ").unwrap();
    assert_eq!(Native.load(&id).unwrap().as_str(), " Æøå🔒\n ");
    assert!(Native.load(&format!("{id}-other")).is_err());
    Native.save(&id, "replacement").unwrap();
    assert_eq!(Native.load(&id).unwrap().as_str(), "replacement");
    Native.erase(&id).unwrap();
    assert!(Native.load(&id).is_err());
    Native.erase(&id).unwrap();

    // Only lock the throwaway keyring created by packaging/test-keyring.sh.
    if std::env::var_os("TUXSHELL_DISPOSABLE_KEYRING").is_some() {
        Native.save(&id, "locked entry").unwrap();
        let output = std::process::Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.freedesktop.secrets",
                "--object-path",
                "/org/freedesktop/secrets",
                "--method",
                "org.freedesktop.Secret.Service.Lock",
                "['/org/freedesktop/secrets/collection/login']",
            ])
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(Native.erase(&id).is_err());
    }
}
