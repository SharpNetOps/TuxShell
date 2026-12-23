//! Test-only single-connection echo fixture. Never invokes a shell or connects
//! to an address from the user's saved data.
use super::*;
use russh::{
    ChannelId, Pty,
    keys::PrivateKey,
    server::{self, Auth, Session},
};
use std::{
    sync::atomic::{AtomicUsize, Ordering},
    time::Instant,
};
use tokio::net::TcpListener;
type Reply<T> = std::result::Result<T, russh::Error>;

#[derive(Default)]
struct Memory(Mutex<Option<(String, Secret)>>);
impl Vault for Memory {
    fn load(&self, id: &str) -> Result<Secret> {
        self.0
            .lock()
            .unwrap()
            .as_ref()
            .filter(|(k, _)| k == id)
            .map(|(_, v)| v.clone())
            .ok_or("missing")
    }
    fn save(&self, id: &str, value: &str) -> Result<()> {
        *self.0.lock().unwrap() = Some((id.into(), Secret::new(value.into())));
        Ok(())
    }
    fn erase(&self, _: &str) -> Result<()> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

struct Fixture {
    secret: Secret,
    public: Option<keys::PublicKey>,
    attempts: Arc<AtomicUsize>,
}
impl server::Handler for Fixture {
    type Error = russh::Error;
    async fn auth_password(&mut self, user: &str, value: &str) -> Reply<Auth> {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        Ok(
            if self.public.is_none() && user == "fixture" && value == self.secret.as_str() {
                Auth::Accept
            } else {
                Auth::reject()
            },
        )
    }
    async fn auth_publickey(
        &mut self,
        user: &str,
        key: server::VerifiedPublicKey<'_>,
    ) -> Reply<Auth> {
        self.attempts.fetch_add(1, Ordering::SeqCst);
        Ok(
            if user == "fixture"
                && self
                    .public
                    .as_ref()
                    .is_some_and(|k| k.key_data() == key.public_key.key_data())
            {
                Auth::Accept
            } else {
                Auth::reject()
            },
        )
    }
    async fn channel_open_session(
        &mut self,
        _: Channel<server::Msg>,
        reply: server::ChannelOpenHandle,
        _: &mut Session,
    ) -> Reply<()> {
        reply.accept().await;
        Ok(())
    }
    async fn pty_request(
        &mut self,
        id: ChannelId,
        term: &str,
        w: u32,
        h: u32,
        _: u32,
        _: u32,
        _: &[(Pty, u32)],
        s: &mut Session,
    ) -> Reply<()> {
        if term == "xterm-256color" && (w, h) == (80, 24) {
            s.channel_success(id)
        } else {
            s.channel_failure(id)
        }
    }
    async fn shell_request(&mut self, id: ChannelId, s: &mut Session) -> Reply<()> {
        s.channel_success(id)?;
        s.data(id, b"\x1b[32mready\x1b[0m\r\n".to_vec())
    }
    async fn window_change_request(
        &mut self,
        id: ChannelId,
        w: u32,
        h: u32,
        _: u32,
        _: u32,
        s: &mut Session,
    ) -> Reply<()> {
        s.data(id, format!("{w}x{h}").into_bytes())
    }
    async fn data(&mut self, id: ChannelId, data: &[u8], s: &mut Session) -> Reply<()> {
        s.data(id, data.to_vec())
    }
}
fn private() -> PrivateKey {
    PrivateKey::random(&mut keys::key::safe_rng(), Algorithm::Ed25519).unwrap()
}

fn fixture(server: Fixture) -> (Host, Fingerprint) {
    let identity = private();
    let digest = Sha256::digest(identity.public_key().public_key_bytes()).into();
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("loopback bind");
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let _ = timeout(Duration::from_secs(30), async {
                let listener = TcpListener::from_std(listener).unwrap();
                let (stream, _) = listener.accept().await.unwrap();
                drop(listener);
                let config = server::Config {
                    keys: vec![identity],
                    auth_rejection_time: Duration::ZERO,
                    auth_rejection_time_initial: Some(Duration::ZERO),
                    ..Default::default()
                };
                if let Ok(session) = server::run_stream(Arc::new(config), stream, server).await {
                    let _ = session.await;
                }
            })
            .await;
        });
    });
    let host = Host {
        id: uuid::Uuid::new_v4().to_string(),
        user: "fixture".into(),
        address: "127.0.0.1".into(),
        name: "Test".into(),
        port,
        ..Host::new()
    };
    (host, digest)
}
fn next(w: &Worker) -> Update {
    w.events
        .recv_timeout(Duration::from_secs(18))
        .expect("worker progress")
}
fn receive(w: &Worker, needle: &[u8]) {
    let start = Instant::now();
    let mut bytes = Vec::new();
    while start.elapsed() < Duration::from_secs(4) {
        bytes.extend(w.drain().0);
        if bytes.windows(needle.len()).any(|x| x == needle) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("expected terminal output did not arrive");
}

#[derive(Copy, Clone, PartialEq)]
enum Case {
    Password,
    Key,
    Refuse,
    Wrong,
    Cancel,
    Saved,
}
fn interactive(case: Case) {
    let secret = Secret::new(uuid::Uuid::new_v4().to_string());
    let attempts = Arc::new(AtomicUsize::new(0));
    let identity = (case == Case::Key).then(private);
    let server = Fixture {
        secret: secret.clone(),
        attempts: attempts.clone(),
        public: identity.as_ref().map(|k| k.public_key().clone()),
    };
    let (mut h, digest) = fixture(server);
    let dir = tempfile::tempdir().unwrap();
    if let Some(key) = identity {
        let encrypted = key
            .encrypt(&mut keys::key::safe_rng(), secret.as_bytes())
            .unwrap();
        let data = encrypted.to_openssh(keys::ssh_key::LineEnding::LF).unwrap();
        let file = dir.path().join("temporary.key");
        std::fs::write(&file, data.as_bytes()).unwrap();
        h.key_path = Some(file.to_string_lossy().to_string());
    }
    let vault = Arc::new(Memory::default());
    let k = Key {
        digest,
        algorithm: "ssh-ed25519".into(),
    };
    let id = vault::account(&h, &k);
    if case == Case::Saved {
        h.saved = true;
        vault.save(&id, &secret).unwrap();
    }
    let mut w = Worker::start(h, vault.clone(), egui::Context::default()).unwrap();
    assert!(matches!(next(&w), Update::Connecting));
    let offered = match next(&w) {
        Update::Presented(k) => k,
        v => panic!("expected a key, got {v:?}"),
    };
    assert_eq!(offered, k);
    assert_eq!(attempts.load(Ordering::SeqCst), 0);
    if case == Case::Cancel {
        w.stop();
        assert!(matches!(next(&w), Update::Ended(_)));
        assert_eq!(attempts.load(Ordering::SeqCst), 0);
        return;
    }
    let mut login = Login {
        digest,
        secret: secret.clone(),
        remember: matches!(case, Case::Password | Case::Wrong),
        use_saved: case == Case::Saved,
    };
    if case == Case::Refuse {
        login.digest[0] ^= 1;
    }
    if case == Case::Saved {
        login.secret.clear();
    }
    if case == Case::Wrong {
        login.secret.push('!');
    }
    w.submit(login).unwrap();
    if matches!(case, Case::Refuse | Case::Wrong) {
        assert!(matches!(next(&w), Update::Ended(Err(_))));
        assert_eq!(
            attempts.load(Ordering::SeqCst),
            usize::from(case == Case::Wrong)
        );
        assert!(vault.load(&id).is_err());
        return;
    }
    match next(&w) {
        Update::Authenticated { stored, warning } => {
            assert_eq!(stored, case == Case::Password);
            assert!(warning.is_none());
        }
        event => panic!("sign-in failed {event:?}"),
    }
    assert_eq!(attempts.load(Ordering::SeqCst), 1);
    assert_eq!(
        vault.load(&id).is_ok(),
        matches!(case, Case::Password | Case::Saved)
    );
    assert!(matches!(next(&w), Update::Ready));
    receive(&w, b"ready");
    w.resize((122, 36));
    receive(&w, b"122x36");
    w.send("ping 🐧".as_bytes()).unwrap();
    receive(&w, "ping 🐧".as_bytes());
    w.stop();
    assert!(matches!(next(&w), Update::Ended(Ok(()))));
}

#[test]
fn password_and_pty() {
    interactive(Case::Password)
}
#[test]
fn encrypted_key_and_pty() {
    interactive(Case::Key)
}
#[test]
fn wrong_key_blocks_credentials() {
    interactive(Case::Refuse)
}
#[test]
fn cancel_before_login() {
    interactive(Case::Cancel)
}
#[test]
fn failed_auth_does_not_save() {
    interactive(Case::Wrong)
}
#[test]
fn saved_opt_in() {
    interactive(Case::Saved)
}
#[test]
fn strict_preferences() {
    let p = configuration().preferred;
    assert_eq!(
        p.cipher
            .iter()
            .map(AsRef::<str>::as_ref)
            .collect::<Vec<_>>()
            .join(","),
        CIPHERS
    );
    assert_eq!(
        p.mac
            .iter()
            .map(AsRef::<str>::as_ref)
            .collect::<Vec<_>>()
            .join(","),
        MESSAGE_AUTHENTICATION
    );
    assert_eq!(
        p.key
            .iter()
            .map(|k| k.as_str())
            .collect::<Vec<_>>()
            .join(","),
        SERVER_KEY_ALGORITHMS
    );
    assert_eq!(
        p.kex
            .iter()
            .take(8)
            .map(AsRef::<str>::as_ref)
            .collect::<Vec<_>>()
            .join(","),
        KEY_EXCHANGE
    );
}
#[test]
fn queues_stay_bounded() {
    let p = Pipe::default();
    p.send(&vec![1; INPUT_LIMIT]).unwrap();
    assert!(p.send(&[1]).is_err());
    assert_eq!(p.take_input().len(), WRITE_BATCH);
    p.output.lock().unwrap().extend(vec![3; OUTPUT_LIMIT]);
    let (data, more) = p.drain();
    assert_eq!(data.len(), OUTPUT_PER_TURN);
    assert!(more);
}

pub(crate) struct LocalSession {
    pub host: Host,
    pub key: Key,
    pub secret: Secret,
    pub attempts: Arc<AtomicUsize>,
    pub vault: Arc<dyn Vault>,
}
pub(crate) fn loopback() -> LocalSession {
    let secret = Secret::new(uuid::Uuid::new_v4().to_string());
    let attempts = Arc::new(AtomicUsize::new(0));
    let (mut host, digest) = fixture(Fixture {
        secret: secret.clone(),
        attempts: attempts.clone(),
        public: None,
    });
    host.id.clear();
    LocalSession {
        host,
        key: Key {
            digest,
            algorithm: "ssh-ed25519".into(),
        },
        secret,
        attempts,
        vault: Arc::new(Memory::default()),
    }
}
