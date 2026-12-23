//! User-visible session state. The tab id is unique across reconnects, so
//! old prompts and queued paste decisions cannot target a replacement shell.
use crate::{
    host::{Host, Key, Result},
    ssh::{Login, Update, Worker},
    store::Store,
    terminal::Terminal,
    vault::Vault,
};
use eframe::egui;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Resolving,
    Connecting,
    Trust,
    Login,
    Authenticating,
    Opening,
    Live,
    Closed,
    Failed,
    Mismatch,
}
impl Stage {
    pub fn active(self) -> bool {
        !matches!(self, Self::Closed | Self::Failed | Self::Mismatch)
    }
    pub fn pending(self) -> bool {
        matches!(
            self,
            Self::Resolving | Self::Connecting | Self::Authenticating | Self::Opening
        )
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Resolving => "Resolving hostname…",
            Self::Connecting => "Connecting…",
            Self::Trust => "Verify server key",
            Self::Login => "Sign in to continue",
            Self::Authenticating => "Authenticating…",
            Self::Opening => "Opening shell…",
            Self::Live => "Connected",
            Self::Closed => "Disconnected",
            Self::Failed => "Connection failed",
            Self::Mismatch => "Host key changed",
        }
    }
}

pub struct Tab {
    pub id: u64,
    pub host: Host,
    pub stage: Stage,
    pub detail: &'static str,
    pub key: Option<Key>,
    pub old_key: Option<Key>,
    pub shell: bool,
    pub term: Terminal,
    pub worker: Option<Worker>,
    ended: bool,
}
#[derive(Default)]
pub struct Changes {
    pub refresh: bool,
    pub notice: Option<&'static str>,
}

impl Tab {
    pub fn start(id: u64, host: Host, vault: Arc<dyn Vault>, ctx: &egui::Context) -> Result<Self> {
        let worker = Worker::start(host.clone(), vault, ctx.clone())?;
        Ok(Self {
            id,
            host,
            stage: Stage::Resolving,
            detail: "",
            key: None,
            old_key: None,
            shell: false,
            term: Terminal::default(),
            worker: Some(worker),
            ended: false,
        })
    }
    pub fn busy(&self) -> bool {
        self.worker.is_some() || self.stage.active()
    }
    pub fn stop(&mut self) {
        if let Some(worker) = &mut self.worker {
            worker.stop()
        }
        self.stage = Stage::Closed;
        self.detail = "Session closed.";
    }
    fn fail(&mut self, message: &'static str) {
        self.stop();
        self.stage = Stage::Failed;
        self.detail = message;
    }
    fn present(&mut self, db: &Store, key: Key) {
        if self.stage != Stage::Connecting || self.key.is_some() || !key.valid() {
            self.fail("Invalid or repeated server key. Connection blocked.");
            return;
        }
        match db.pin(&self.host) {
            Err(message) => {
                self.fail(message);
                return;
            }
            Ok(None) => self.stage = Stage::Trust,
            Ok(Some(pin)) if pin.key.digest == key.digest => self.stage = Stage::Login,
            Ok(Some(pin)) => {
                self.stop();
                self.old_key = Some(pin.key);
                self.stage = Stage::Mismatch;
                self.detail = "The server presented a different key. Authentication was blocked. Verify the change with the administrator.";
            }
        }
        self.key = Some(key);
    }
    pub fn approve(&mut self, store: &Store, displayed: &str) {
        if self.stage != Stage::Trust {
            return;
        }
        let Some(key) = self.key.as_ref().filter(|k| k.display() == displayed) else {
            self.fail("This key cannot be approved. Connection blocked.");
            return;
        };
        match store.approve(&self.host, key) {
            Err(e) => self.fail(e),
            Ok(()) => self.stage = Stage::Login,
        }
    }
    pub fn login(&mut self, store: &Store, login: Login) {
        if self.stage != Stage::Login {
            return;
        }
        let check = || -> Result<()> {
            let key = self
                .key
                .as_ref()
                .ok_or("The server key must be verified before authentication.")?;
            if key.digest != login.digest {
                return Err("Verification has expired. Reconnect and verify the host again.");
            }
            let current = store.host(&self.host.id)?;
            if !self.host.same_login(&current) {
                return Err("This login changed or was removed. Connect from Hosts.");
            }
            login.validate(&current)?;
            store.verify(&self.host, key)
        };
        if let Err(message) = check() {
            self.fail(message);
            return;
        }
        if let Err(message) = self
            .worker
            .as_mut()
            .ok_or("This SSH handshake is no longer active.")
            .and_then(|w| w.submit(login))
        {
            self.fail(message)
        } else {
            self.stage = Stage::Authenticating;
        }
    }
    pub fn send(&self, data: &[u8]) -> Result<()> {
        if self.stage != Stage::Live {
            return Err("Session closed.");
        }
        self.worker.as_ref().ok_or("Session closed.")?.send(data)
    }
    pub fn tick(&mut self, db: &Store, ctx: &egui::Context, changes: &mut Changes) {
        while !self.ended {
            let Some(update) = self.worker.as_ref().and_then(Worker::poll) else {
                break;
            };
            match update {
                Update::Authenticated { stored, warning } => {
                    if stored {
                        if db.mark_saved(&self.host, true).is_err() {
                            changes.notice = Some(
                                "Password stored, but its local reference could not be saved.",
                            );
                        }
                        changes.refresh = true;
                    }
                    if warning.is_some() {
                        changes.notice = warning
                    }
                    if self.stage.active() {
                        self.stage = Stage::Opening;
                    }
                }
                Update::Ended(result) => {
                    self.ended = true;
                    if self.stage.active() {
                        match result {
                            Ok(()) => self.stop(),
                            Err(e) => self.fail(e),
                        }
                    }
                }
                _ if !self.stage.active() => {}
                Update::Connecting => self.stage = Stage::Connecting,
                Update::Presented(key) => self.present(db, key),
                Update::Ready => {
                    self.shell = true;
                    self.stage = Stage::Live;
                    if let Err(e) = db.record_login(&self.host.id) {
                        changes.notice = Some(e)
                    }
                    changes.refresh = true;
                }
            }
        }
        if let Some(worker) = &self.worker {
            let (bytes, more) = worker.drain();
            if !bytes.is_empty() {
                let reply = self.term.feed(&bytes);
                if self.stage == Stage::Live
                    && !reply.is_empty()
                    && let Err(e) = worker.send(&reply)
                {
                    changes.notice = Some(e)
                }
            }
            if more {
                ctx.request_repaint()
            } else if self.ended {
                self.worker = None;
            }
        }
    }
}
