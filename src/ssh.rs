//! One cancellable worker, SSH connection and one-shot login per tab.
//! The network task can never open a credential prompt of its own.
use crate::{
    config::*,
    host::{Digest as Fingerprint, Host, Key, Result, valid_secret},
    vault::{self, Secret, Vault},
};
use eframe::egui;
use russh::{
    Channel, ChannelMsg, client,
    keys::{
        self, Algorithm, HashAlg, PrivateKeyWithHashAlg, PublicKeyBase64, PublicKeyOrCertificate,
    },
};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    collections::VecDeque,
    io::Read,
    net::IpAddr,
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};
use tokio::{
    net::{TcpStream, lookup_host},
    sync::{Notify, oneshot, watch},
    time::{sleep, timeout},
};
use zeroize::Zeroizing;

const LOST: &str = "SSH connection lost. Reconnect to start a new shell.";
const AUTH: &str =
    "Authentication failed. Check the login, authentication method and server policy.";
const KEY_FILE: &str = "Cannot read the selected private key file.";
const HANDSHAKE: &str = "SSH handshake failed. Check the server and supported algorithms.";
const HANDSHAKE_TIMEOUT: &str = "The SSH handshake timed out or the connection closed.";
const EXPIRED: &str = "The sign-in request expired. Reconnect to continue.";
const OPEN: &str = "The server could not open an interactive PTY and shell.";
const RESIZE: &str = "Could not resize the remote terminal.";
const UNREACHABLE: &str = "Could not reach this host. Check the address, port and network.";
const DNS: &str = "Could not resolve this hostname. Check the name and DNS settings.";
const INACTIVE: &str = "This SSH handshake is no longer active.";
const QUEUE_FULL: &str = "Input queue full. Wait for the connection to catch up.";
const IO_WAIT: Duration = Duration::from_secs(CHANNEL_OPERATION_DEADLINE);
pub type Grid = (u16, u16);

pub struct Login {
    pub digest: Fingerprint,
    pub secret: Secret,
    pub use_saved: bool,
    pub remember: bool,
}
impl Login {
    pub fn validate(&self, host: &Host) -> Result<()> {
        if self.use_saved {
            if !host.saved || host.key_path.is_some() || self.remember || !self.secret.is_empty() {
                return Err("There is no saved password for this login.");
            }
        } else if (self.remember && host.key_path.is_some())
            || !valid_secret(&self.secret, host.key_path.is_some())
        {
            return Err("Enter a valid password or passphrase of up to 4096 bytes.");
        }
        Ok(())
    }
}

#[derive(Debug)]
pub enum Update {
    Connecting,
    Presented(Key),
    Authenticated {
        stored: bool,
        warning: Option<&'static str>,
    },
    Ready,
    Ended(Result<()>),
}

#[derive(Default)]
struct Pipe {
    input: Mutex<VecDeque<u8>>,
    output: Mutex<VecDeque<u8>>,
    wake_input: Notify,
    room: Notify,
}
impl Pipe {
    fn send(&self, bytes: &[u8]) -> Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        let mut q = self.input.lock().unwrap();
        if bytes.len() > INPUT_LIMIT - q.len() {
            return Err(QUEUE_FULL);
        }
        q.extend(bytes);
        drop(q);
        self.wake_input.notify_one();
        Ok(())
    }
    fn take_input(&self) -> Vec<u8> {
        let mut q = self.input.lock().unwrap();
        let n = WRITE_BATCH.min(q.len());
        let next = q.drain(..n).collect();
        if !q.is_empty() {
            self.wake_input.notify_one();
        }
        next
    }
    fn drain(&self) -> (Vec<u8>, bool) {
        let mut q = self.output.lock().unwrap();
        let n = OUTPUT_PER_TURN.min(q.len());
        let bytes = q.drain(..n).collect();
        if n > 0 {
            self.room.notify_one()
        }
        (bytes, !q.is_empty())
    }
    async fn receive(&self, bytes: &[u8], ctx: &egui::Context) {
        for part in bytes.chunks(READ_BATCH) {
            loop {
                {
                    let mut q = self.output.lock().unwrap();
                    if q.len() + part.len() <= OUTPUT_LIMIT {
                        let notify = q.is_empty();
                        q.extend(part);
                        if notify {
                            ctx.request_repaint();
                        }
                        break;
                    }
                }
                self.room.notified().await;
            }
        }
    }
}

pub struct Worker {
    events: mpsc::Receiver<Update>,
    login: Option<oneshot::Sender<Login>>,
    cancel: Option<oneshot::Sender<()>>,
    grid: watch::Sender<Grid>,
    pipe: Arc<Pipe>,
}
impl Worker {
    pub fn start(host: Host, vault: Arc<dyn Vault>, ctx: egui::Context) -> Result<Self> {
        let (events, rx) = mpsc::channel();
        let (login, login_rx) = oneshot::channel();
        let (cancel, stop) = oneshot::channel();
        let (grid, sizes) = watch::channel((INITIAL_COLUMNS as u16, INITIAL_ROWS as u16));
        let pipe = Arc::new(Pipe::default());
        let mut task = Task {
            host,
            ctx,
            vault,
            events,
            pipe: pipe.clone(),
            sizes,
        };
        std::thread::Builder::new()
            .name("TuxShell SSH".into())
            .stack_size(4 * 1024 * 1024)
            .spawn(move || {
                let end = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Err(_) => Err("Cannot start the SSH worker."),
                    Ok(rt) => {
                        let result = rt.block_on(async {
                            tokio::select! {
                                biased;
                                _=stop=>Ok(()),
                                result=task.serve(login_rx)=>result,
                            }
                        });
                        rt.shutdown_background();
                        result
                    }
                };
                task.emit(Update::Ended(end));
            })
            .map_err(|_| "Cannot start the SSH worker.")?;
        Ok(Self {
            events: rx,
            login: Some(login),
            cancel: Some(cancel),
            grid,
            pipe,
        })
    }
    pub fn submit(&mut self, login: Login) -> Result<()> {
        self.login
            .take()
            .ok_or(INACTIVE)?
            .send(login)
            .map_err(|_| INACTIVE)
    }
    pub fn poll(&self) -> Option<Update> {
        match self.events.try_recv() {
            Ok(event) => Some(event),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Update::Ended(Err(LOST))),
        }
    }
    pub fn drain(&self) -> (Vec<u8>, bool) {
        self.pipe.drain()
    }
    pub fn resize(&self, size: Grid) {
        self.grid.send_replace(size);
    }
    pub fn send(&self, data: &[u8]) -> Result<()> {
        self.pipe.send(data)
    }
    pub fn stop(&mut self) {
        if let Some(tx) = self.cancel.take() {
            let _ = tx.send(());
        }
        self.login = None;
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop();
    }
}

type Offer = (Key, oneshot::Sender<Fingerprint>);
struct Verify {
    offer: Option<oneshot::Sender<Offer>>,
    approved: Option<Fingerprint>,
}
impl client::Handler for Verify {
    type Error = russh::Error;
    async fn check_server_key(
        &mut self,
        public: &PublicKeyOrCertificate,
    ) -> std::result::Result<bool, russh::Error> {
        let PublicKeyOrCertificate::PublicKey { key, hash_alg } = public else {
            return Ok(false);
        };
        let bytes = key.public_key_bytes();
        if bytes.is_empty() {
            return Ok(false);
        }
        let digest: Fingerprint = Sha256::digest(&bytes).into();
        if let Some(known) = self.approved {
            return Ok(known == digest);
        }
        let algorithm = if key.algorithm().is_rsa() {
            Algorithm::Rsa { hash: *hash_alg }
        } else {
            key.algorithm()
        };
        let key = Key {
            digest,
            algorithm: algorithm.as_str().to_string(),
        };
        if !key.valid() {
            return Ok(false);
        }
        let (tx, rx) = oneshot::channel();
        let Some(offer) = self.offer.take() else {
            return Ok(false);
        };
        if offer.send((key, tx)).is_err() || rx.await.ok() != Some(digest) {
            return Ok(false);
        }
        self.approved = Some(digest);
        Ok(true)
    }
}

fn configuration() -> client::Config {
    // Limit negotiation to the original sets, with protocol extension markers
    // for server signature discovery and strict key exchange.
    let mut kex: Vec<_> = KEY_EXCHANGE
        .split(',')
        .filter_map(|s| russh::kex::Name::try_from(s).ok())
        .collect();
    kex.extend([
        russh::kex::EXTENSION_SUPPORT_AS_CLIENT,
        russh::kex::EXTENSION_OPENSSH_STRICT_KEX_AS_CLIENT,
    ]);
    let preferred = russh::Preferred {
        kex: Cow::Owned(kex),
        key: Cow::Owned(
            SERVER_KEY_ALGORITHMS
                .split(',')
                .filter_map(|s| Algorithm::new(s).ok())
                .collect(),
        ),
        cipher: Cow::Owned(
            CIPHERS
                .split(',')
                .filter_map(|s| russh::cipher::Name::try_from(s).ok())
                .collect(),
        ),
        mac: Cow::Owned(
            MESSAGE_AUTHENTICATION
                .split(',')
                .filter_map(|s| russh::mac::Name::try_from(s).ok())
                .collect(),
        ),
        ..Default::default()
    };
    client::Config {
        preferred,
        window_size: SSH_CHANNEL_WINDOW as u32,
        maximum_packet_size: SSH_MAXIMUM_PACKET as u32,
        channel_buffer_size: OUTPUT_LIMIT / READ_BATCH,
        keepalive_interval: Some(Duration::from_secs(KEEPALIVE_INTERVAL)),
        ..Default::default()
    }
}

struct Task {
    host: Host,
    ctx: egui::Context,
    vault: Arc<dyn Vault>,
    events: mpsc::Sender<Update>,
    pipe: Arc<Pipe>,
    sizes: watch::Receiver<Grid>,
}
impl Task {
    fn emit(&self, event: Update) {
        let _ = self.events.send(event);
        self.ctx.request_repaint();
    }
    async fn serve(&mut self, login_rx: oneshot::Receiver<Login>) -> Result<()> {
        let host = &self.host;
        let addresses = if let Ok(ip) = host.address.parse::<IpAddr>() {
            vec![(ip, host.port).into()]
        } else {
            timeout(
                Duration::from_secs(DNS_DEADLINE),
                lookup_host((host.address.as_str(), host.port)),
            )
            .await
            .map_err(|_| "Hostname lookup timed out.")?
            .map_err(|_| DNS)?
            .collect::<Vec<_>>()
        };
        if addresses.is_empty() {
            return Err(DNS);
        }
        self.emit(Update::Connecting);
        let socket = timeout(
            Duration::from_secs(TCP_CONNECT_DEADLINE),
            TcpStream::connect(&addresses[..]),
        )
        .await
        .map_err(|_| UNREACHABLE)?
        .map_err(|_| UNREACHABLE)?;
        let (offer_tx, offer_rx) = oneshot::channel();
        let handler = Verify {
            offer: Some(offer_tx),
            approved: None,
        };
        let connecting = client::connect_stream(Arc::new(configuration()), socket, handler);
        tokio::pin!(connecting);
        let handshake = Duration::from_secs(HANDSHAKE_DEADLINE);
        // Keep polling the actual connection until the signed key arrives.
        // No authentication is possible while check_server_key is pending.
        let (key, allow) = tokio::select! {
            _=sleep(handshake)=>return Err(HANDSHAKE_TIMEOUT),
            _=&mut connecting=>return Err(HANDSHAKE),
            offer=offer_rx=>offer.map_err(|_|HANDSHAKE)?,
        };
        self.emit(Update::Presented(key.clone()));
        let mut login = timeout(Duration::from_millis(SIGN_IN_DEADLINE), login_rx)
            .await
            .map_err(|_| EXPIRED)?
            .map_err(|_| INACTIVE)?;
        login.validate(host)?;
        if login.digest != key.digest {
            return Err(INACTIVE);
        }
        allow.send(login.digest).map_err(|_| INACTIVE)?;
        let mut session = timeout(handshake, &mut connecting)
            .await
            .map_err(|_| HANDSHAKE_TIMEOUT)?
            .map_err(|_| HANDSHAKE)?;
        let account = vault::account(host, &key);
        if login.use_saved {
            login.secret = self.vault.load(&account).map_err(
                |_| "Saved password unavailable. Unlock the system store or enter a password.",
            )?;
        }
        if !valid_secret(&login.secret, host.key_path.is_some()) {
            return Err(AUTH);
        }
        let signed_in = if let Some(file) = &host.key_path {
            let private = read_private_key(file, &login.secret)?;
            let hash = if private.algorithm().is_rsa() {
                Some(
                    timeout(IO_WAIT, session.best_supported_rsa_hash())
                        .await
                        .map_err(|_| AUTH)?
                        .map_err(|_| AUTH)?
                        .flatten()
                        .unwrap_or(HashAlg::Sha512),
                )
            } else {
                None
            };
            let identity = PrivateKeyWithHashAlg::new(Arc::new(private), hash);
            timeout(
                IO_WAIT,
                session.authenticate_publickey(&host.user, identity),
            )
            .await
        } else {
            timeout(
                IO_WAIT,
                session.authenticate_password(&host.user, login.secret.as_str()),
            )
            .await
        }
        .map_err(|_| AUTH)?
        .map_err(|_| AUTH)?
        .success();
        if !signed_in {
            return Err(AUTH);
        }
        let stored = login.remember && self.vault.save(&account, &login.secret).is_ok();
        let warning = (login.remember && !stored)
            .then_some("Signed in, but the system credential store did not save your password.");
        drop(login);
        self.emit(Update::Authenticated { stored, warning });
        let mut channel = timeout(IO_WAIT, session.channel_open_session())
            .await
            .map_err(|_| OPEN)?
            .map_err(|_| OPEN)?;
        let (cols, rows) = *self.sizes.borrow_and_update();
        let mut early = Vec::new();
        timeout(IO_WAIT, async {
            channel
                .request_pty(true, PTY_TYPE, cols.into(), rows.into(), 0, 0, &[])
                .await
                .map_err(|_| OPEN)?;
            wait_ack(&mut channel, &mut early).await
        })
        .await
        .map_err(|_| OPEN)??;
        timeout(IO_WAIT, async {
            channel.request_shell(true).await.map_err(|_| OPEN)?;
            wait_ack(&mut channel, &mut early).await
        })
        .await
        .map_err(|_| OPEN)??;
        self.emit(Update::Ready);
        self.pipe.receive(&early, &self.ctx).await;
        let (mut reader, writer) = channel.split();
        loop {
            tokio::select! {
                changed=self.sizes.changed()=>{
                    if changed.is_err(){break}
                    let (w,h)=*self.sizes.borrow_and_update();
                    timeout(IO_WAIT,writer.window_change(w.into(),h.into(),0,0)).await.map_err(|_|RESIZE)?.map_err(|_|RESIZE)?;
                },
                _=self.pipe.wake_input.notified()=>{
                    let batch=Zeroizing::new(self.pipe.take_input());
                    if !batch.is_empty(){
                        timeout(Duration::from_secs(WRITE_DEADLINE),writer.data(&batch[..])).await.map_err(|_|LOST)?.map_err(|_|LOST)?;
                    }
                },
                msg=reader.wait()=>match msg {
                    Some(ChannelMsg::Data{data}|ChannelMsg::ExtendedData{data,..})=>self.pipe.receive(&data,&self.ctx).await,
                    Some(ChannelMsg::Close|ChannelMsg::Eof)=>break,
                    None|Some(ChannelMsg::Failure)=>return Err(LOST),
                    _=>{}
                }
            }
        }
        Ok(())
    }
}

async fn wait_ack(channel: &mut Channel<client::Msg>, early: &mut Vec<u8>) -> Result<()> {
    while let Some(msg) = channel.wait().await {
        match msg {
            ChannelMsg::Success => return Ok(()),
            ChannelMsg::Data { data } | ChannelMsg::ExtendedData { data, .. }
                if early.len() + data.len() <= OUTPUT_LIMIT =>
            {
                early.extend_from_slice(&data)
            }
            ChannelMsg::WindowAdjusted { .. } => {}
            _ => return Err(OPEN),
        }
    }
    Err(OPEN)
}

fn read_private_key(path: &str, passphrase: &str) -> Result<keys::PrivateKey> {
    let file = std::fs::File::open(path).map_err(|_| KEY_FILE)?;
    let meta = file.metadata().map_err(|_| KEY_FILE)?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > KEY_FILE_LIMIT as u64 {
        return Err(KEY_FILE);
    }
    let mut bytes = Zeroizing::new(Vec::with_capacity(meta.len() as usize));
    file.take(KEY_FILE_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| KEY_FILE)?;
    if bytes.is_empty() || bytes.len() > KEY_FILE_LIMIT {
        return Err(KEY_FILE);
    }
    let encoded = std::str::from_utf8(&bytes).map_err(|_| KEY_FILE)?;
    keys::decode_secret_key(encoded, (!passphrase.is_empty()).then_some(passphrase))
        .map_err(|_| AUTH)
}

#[cfg(test)]
pub(crate) mod tests;
