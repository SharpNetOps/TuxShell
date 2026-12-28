//! Only the UI thread uses this connection. The lock outlives the database.
use crate::{
    config::*,
    host::{Host, Key, Pin, Result, canonical},
};
use jiff::{Timestamp, tz::TimeZone};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::{
    fs::{self, File, OpenOptions},
    io,
    path::{Path, PathBuf},
    time::Duration,
};

const DB: &str = "Cannot access the local host database. Check permissions and free space.";
const INVALID: &str = "Invalid saved host. Check the local database.";
const CORRUPT: &str = "The saved host key is corrupt. Connection blocked.";
const EXPIRED: &str = "Verification has expired. Reconnect and verify the host again.";
const PROFILE: &str = "Cannot create the local TuxShell profile.";
const UNSAFE: &str = "The profile contains an unsafe database path.";
const COLUMNS: &str =
    "SELECT id,name,address,port,username,auth,key_path,favorite,last_connected,saved FROM hosts";
const PIN_COLUMNS: &str = "SELECT address,port,sha256,algorithm,verified FROM pins";

pub struct Store {
    db: Connection,
    _lock: File,
}

fn now() -> String {
    Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ").to_string()
}
pub fn local_date(value: &str) -> String {
    value
        .parse::<Timestamp>()
        .map(|d| {
            d.to_zoned_datetime(TimeZone::system())
                .strftime("%d-%m-%Y %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}
fn check_path(path: &Path, is_dir: bool) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Err(UNSAFE);
                }
            }
            if meta.is_symlink()
                || (if is_dir {
                    !meta.is_dir()
                } else {
                    !meta.is_file()
                })
            {
                return Err(UNSAFE);
            }
            Ok(())
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        _ => Err(UNSAFE),
    }
}
fn read_host(row: &rusqlite::Row<'_>) -> rusqlite::Result<Host> {
    let auth: i64 = row.get(5)?;
    let path: String = row.get(6)?;
    let h = Host {
        id: row.get(0)?,
        name: row.get(1)?,
        address: row.get(2)?,
        port: row.get(3)?,
        user: row.get(4)?,
        key_path: match auth {
            0 if path.is_empty() => None,
            1 => Some(path),
            _ => return Err(rusqlite::Error::InvalidQuery),
        },
        favorite: row.get(7)?,
        last: row.get(8)?,
        saved: row.get(9)?,
    };
    let checked = h
        .clone()
        .normalize()
        .map_err(|_| rusqlite::Error::InvalidQuery)?;
    if h.id.is_empty() || !h.same_login(&checked) || h.saved != checked.saved {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(checked)
}
fn read_pin(row: &rusqlite::Row<'_>) -> rusqlite::Result<Pin> {
    let pin = Pin {
        address: row.get(0)?,
        port: row.get(1)?,
        key: Key {
            digest: row.get(2)?,
            algorithm: row.get(3)?,
        },
        verified: row.get(4)?,
    };
    if !pin.key.valid() || pin.port == 0 || canonical(&pin.address).as_ref() != Ok(&pin.address) {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(pin)
}
fn changed(n: rusqlite::Result<usize>) -> Result<()> {
    if matches!(n, Ok(1)) { Ok(()) } else { Err(DB) }
}

impl Store {
    pub fn open() -> Result<Self> {
        #[cfg(windows)]
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or(PROFILE)?;
        #[cfg(not(windows))]
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
            .filter(|p| p.is_absolute())
            .ok_or(PROFILE)?;
        Self::at(&base.join("TuxShell Rust"))
    }

    pub(crate) fn at(root: &Path) -> Result<Self> {
        check_path(root, true)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(root)
                .map_err(|_| PROFILE)?;
            check_path(root, true)?;
            fs::set_permissions(root, fs::Permissions::from_mode(0o700)).map_err(|_| PROFILE)?;
        }
        #[cfg(not(unix))]
        fs::create_dir_all(root).map_err(|_| PROFILE)?;
        let lock = root.join(SINGLE_INSTANCE_LOCK);
        check_path(&lock, false)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(lock)
            .map_err(|_| PROFILE)?;
        lock.try_lock().map_err(|_|"This profile is in use or inaccessible. Close other TuxShell windows and try again.")?;
        for ext in ["", "-journal", "-shm", "-wal"] {
            check_path(&root.join(format!("{PROFILE_DATABASE}{ext}")), false)?;
        }
        let mut db = Connection::open_with_flags(
            root.join(PROFILE_DATABASE),
            OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .map_err(|_| DB)?;
        db.busy_timeout(Duration::from_millis(BUSY_TIMEOUT))
            .map_err(|_| DB)?;
        db.pragma_update(None, "trusted_schema", TRUSTED_SCHEMA)
            .map_err(|_| DB)?;
        let version: usize = db
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|_| DB)?;
        if version != 0 && version != SQLITE_SCHEMA {
            return Err("Unsupported database version. Use a compatible version of TuxShell.");
        }
        let tx = db.transaction().map_err(|_| DB)?;
        if version == 0 {
            tx.execute_batch(
                "CREATE TABLE hosts (
                id TEXT NOT NULL PRIMARY KEY, name TEXT NOT NULL, address TEXT NOT NULL,
                port INTEGER NOT NULL CHECK(port >= 1 AND port <= 65535),
                username TEXT NOT NULL, auth INTEGER NOT NULL CHECK(auth IN (0,1)),
                key_path TEXT NOT NULL, favorite INTEGER NOT NULL CHECK(favorite IN (0,1)),
                last_connected TEXT, saved INTEGER NOT NULL DEFAULT 0 CHECK(saved IN (0,1))
            );
            CREATE TABLE pins (
                address TEXT NOT NULL, port INTEGER NOT NULL,
                sha256 BLOB NOT NULL CHECK(length(sha256)=32), algorithm TEXT NOT NULL,
                verified TEXT NOT NULL, PRIMARY KEY(address,port)
            );",
            )
            .map_err(|_| DB)?;
            tx.pragma_update(None, "user_version", SQLITE_SCHEMA)
                .map_err(|_| DB)?;
        }
        tx.execute_batch("CREATE TABLE IF NOT EXISTS preferences (id INTEGER PRIMARY KEY CHECK(id=1),motion INTEGER NOT NULL CHECK(motion IN (0,1)));").map_err(|_|DB)?;
        for sql in [COLUMNS, PIN_COLUMNS] {
            tx.prepare(&format!("{sql} LIMIT 0")).map_err(|_| DB)?;
        }
        tx.commit().map_err(|_| DB)?;
        Ok(Self { db, _lock: lock })
    }
    pub fn hosts(&self) -> Result<Vec<Host>> {
        let mut st = self
            .db
            .prepare(&format!(
                "{COLUMNS} ORDER BY favorite DESC,name COLLATE NOCASE,id"
            ))
            .map_err(|_| DB)?;
        st.query_map([], read_host)
            .map_err(|_| DB)?
            .collect::<rusqlite::Result<_>>()
            .map_err(|_| INVALID)
    }
    pub fn host(&self, id: &str) -> Result<Host> {
        self.db
            .query_row(&format!("{COLUMNS} WHERE id=?"), [id], read_host)
            .map_err(|_| INVALID)
    }
    pub fn save(&self, h: Host) -> Result<Host> {
        let mut h = h.normalize()?;
        let key = h.key_path.as_deref().unwrap_or_default();
        if h.id.is_empty() {
            h.id = uuid::Uuid::new_v4().to_string();
            changed(self.db.execute("INSERT INTO hosts(id,name,address,port,username,auth,key_path,favorite) VALUES(?,?,?,?,?,?,?,?)",
                params![h.id,h.name,h.address,h.port,h.user,h.key_path.is_some(),key,h.favorite]))?;
        } else {
            let old = self.host(&h.id)?;
            let same = old.same_login(&h);
            if old.saved && !same {
                return Err("Forget the saved password before changing this login.");
            }
            changed(self.db.execute("UPDATE hosts SET name=?,address=?,port=?,username=?,auth=?,key_path=?,favorite=?,last_connected=? WHERE id=? AND saved=?",
                params![h.name,h.address,h.port,h.user,h.key_path.is_some(),key,h.favorite,if same{old.last}else{None},h.id,old.saved]))?;
        }
        self.host(&h.id)
    }
    pub fn favorite(&self, id: &str, on: bool) -> Result<()> {
        changed(
            self.db
                .execute("UPDATE hosts SET favorite=? WHERE id=?", params![on, id]),
        )
    }
    pub fn remove(&self, id: &str) -> Result<()> {
        changed(
            self.db
                .execute("DELETE FROM hosts WHERE id=? AND saved=0", [id]),
        )
    }
    pub fn mark_saved(&self, h: &Host, on: bool) -> Result<()> {
        changed(self.db.execute("UPDATE hosts SET saved=? WHERE id=? AND auth=0 AND address=? AND port=? AND username=?",params![on,h.id,h.address,h.port,h.user]))
    }
    pub fn record_login(&self, id: &str) -> Result<()> {
        changed(self.db.execute(
            "UPDATE hosts SET last_connected=? WHERE id=?",
            params![now(), id],
        ))
    }
    pub fn motion(&self) -> Result<bool> {
        self.db
            .query_row("SELECT motion FROM preferences WHERE id=1", [], |row| {
                row.get(0)
            })
            .optional()
            .map(|m| m.unwrap_or(INITIAL_MOTION))
            .map_err(|_| DB)
    }
    pub fn set_motion(&self, on: bool) -> Result<()> {
        changed(self.db.execute("INSERT INTO preferences(id,motion) VALUES(1,?) ON CONFLICT(id) DO UPDATE SET motion=excluded.motion",[on]))
    }
    pub fn pins(&self) -> Result<Vec<Pin>> {
        let mut st = self
            .db
            .prepare(&format!("{PIN_COLUMNS} ORDER BY address,port"))
            .map_err(|_| DB)?;
        st.query_map([], read_pin)
            .map_err(|_| DB)?
            .collect::<rusqlite::Result<_>>()
            .map_err(|_| CORRUPT)
    }
    pub fn pin(&self, h: &Host) -> Result<Option<Pin>> {
        self.db
            .query_row(
                &format!("{PIN_COLUMNS} WHERE address=? AND port=?"),
                params![h.address, h.port],
                read_pin,
            )
            .optional()
            .map_err(|_| CORRUPT)
    }
    pub fn approve(&self, h: &Host, key: &Key) -> Result<()> {
        if !key.valid() {
            return Err(CORRUPT);
        }
        self.db.execute("INSERT INTO pins(address,port,sha256,algorithm,verified) VALUES(?,?,?,?,?) ON CONFLICT(address,port) DO NOTHING",
            params![h.address,h.port,key.digest.as_slice(),key.algorithm,now()]).map_err(|_|DB)?;
        self.verify(h, key)
            .map_err(|_| "Host key changed during verification. Connection blocked.")
    }
    pub fn verify(&self, h: &Host, key: &Key) -> Result<()> {
        if self.pin(h)?.is_some_and(|pin| pin.key.digest == key.digest) {
            Ok(())
        } else {
            Err(EXPIRED)
        }
    }
    pub fn forget_key(&self, pin: &Pin) -> Result<()> {
        changed(self.db.execute("DELETE FROM pins WHERE address=?1 AND port=?2 AND sha256=?3 AND NOT EXISTS (SELECT 1 FROM hosts WHERE address=?1 AND port=?2 AND saved=1)",
            params![pin.address,pin.port,pin.key.digest.as_slice()])).map_err(|_|"Could not forget the key. Remove saved passwords for this endpoint first.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(name: &str, addr: &str) -> Host {
        Host {
            name: name.into(),
            address: addr.into(),
            user: "casey".into(),
            ..Host::new()
        }
    }
    fn key(n: u8) -> Key {
        Key {
            digest: [n; 32],
            algorithm: "ssh-ed25519".into(),
        }
    }
    #[test]
    #[cfg(unix)]
    fn private_profile_and_literal_key_path() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("profile");
        let db = Store::at(&root).unwrap();
        assert_eq!(
            fs::metadata(root).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let mut h = sample("Linux", "localhost");
        let path = "/home/test/.ssh/a\\b ";
        h.key_path = Some(path.into());
        let saved = db.save(h).unwrap();
        assert_eq!(db.host(&saved.id).unwrap().key_path.as_deref(), Some(path));
    }

    #[test]
    fn persistent_profile_and_lock() {
        let root = tempfile::tempdir().unwrap();
        let db = Store::at(root.path()).unwrap();
        assert!(Store::at(root.path()).is_err());
        assert!(db.motion().unwrap());
        db.set_motion(false).unwrap();
        let h = db.save(sample("Zed", "lab.example.")).unwrap();
        let b = db.save(sample("beta", "::1")).unwrap();
        db.save(sample("Alpha", "localhost")).unwrap();
        db.favorite(&h.id, true).unwrap();
        db.record_login(&b.id).unwrap();
        drop(db);
        let db = Store::at(root.path()).unwrap();
        assert!(!db.motion().unwrap());
        let hosts = db.hosts().unwrap();
        assert_eq!(
            hosts.iter().map(|h| h.name.as_str()).collect::<Vec<_>>(),
            ["Zed", "Alpha", "beta"]
        );
        assert!(hosts[0].matches(" ZED ", true));
        assert!(hosts[2].matches("]:22", false));
        assert!(!hosts[2].matches("CASEY", true));
        assert!(hosts[2].matches("CASEY", false));
        let mut b = hosts[2].clone();
        b.name = "Test".into();
        assert!(db.save(b.clone()).unwrap().last.is_some());
        b.user = "jay".into();
        assert!(db.save(b.clone()).unwrap().last.is_none());
        let d = db.save(b.duplicate()).unwrap();
        assert_ne!(d.id, b.id);
        assert_eq!(d.name, "Test copy");
        assert!(!d.saved);
    }
    #[test]
    fn approval_race_and_vault_guards() {
        let root = tempfile::tempdir().unwrap();
        let db = Store::at(root.path()).unwrap();
        let h = db.save(sample("", "LAB.EXAMPLE.")).unwrap();
        let k = key(1);
        assert!(db.verify(&h, &k).is_err());
        db.approve(&h, &k).unwrap();
        let mut second = h.duplicate();
        second.user = "owner".into();
        let other = db.save(second).unwrap();
        assert!(db.verify(&other, &k).is_ok());
        assert!(db.approve(&other, &key(8)).is_err());
        let pin = db.pin(&h).unwrap().unwrap();
        db.mark_saved(&h, true).unwrap();
        assert!(db.forget_key(&pin).is_err());
        assert!(db.remove(&h.id).is_err());
        let mut edited = h.clone();
        edited.port = 2222;
        assert!(db.save(edited).is_err());
        db.mark_saved(&h, false).unwrap();
        db.remove(&h.id).unwrap();
        assert_eq!(db.pins().unwrap().len(), 1);
        db.forget_key(&pin).unwrap();
        assert!(db.verify(&other, &k).is_err());
        db.approve(&other, &key(2)).unwrap();
        assert!(db.forget_key(&pin).is_err());
    }
    #[test]
    fn reject_malformed_pin_and_unknown_schema() {
        let root = tempfile::tempdir().unwrap();
        let db = Store::at(root.path()).unwrap();
        let h = db.save(sample("local", "127.0.0.1")).unwrap();
        db.approve(&h, &key(1)).unwrap();
        db.db
            .execute("UPDATE pins SET algorithm='bad key'", [])
            .unwrap();
        assert!(db.pin(&h).is_err());
        assert!(db.pins().is_err());
        db.db.pragma_update(None, "user_version", 999).unwrap();
        drop(db);
        assert!(Store::at(root.path()).is_err());
    }
}
