//! Exercise the real egui widgets, using a fresh temporary profile on each run.
use super::*;
use crate::{host::Key as HostKey, ssh::tests::loopback};
use std::sync::atomic::Ordering;
use std::time::Instant;

// Icon buttons have a hint instead of a text shape.
type Icons = Vec<(String, Rect)>;
pub(super) fn record_icon(ctx: &Context, hint: &str, rect: Rect) {
    ctx.data_mut(|data| {
        data.get_temp_mut_or_default::<Icons>(Id::NULL)
            .push((hint.to_owned(), rect));
    });
}

struct Driver {
    app: TuxShell,
    _profile: tempfile::TempDir,
    ctx: Context,
    size: Vec2,
    t: f64,
    labels: Vec<(String, Rect)>,
}
fn text_rects(s: &Shape, clip: Rect, items: &mut Vec<(String, Rect)>) {
    match s {
        Shape::Vec(group) => {
            for shape in group {
                text_rects(shape, clip, items)
            }
        }
        Shape::Text(line) => {
            let rect = Rect::from_min_size(line.pos, line.galley.size());
            if rect.intersects(clip) {
                items.push((line.galley.text().to_owned(), rect));
            }
        }
        _ => {}
    }
}
impl Driver {
    fn new() -> Self {
        let ctx = Context::default();
        let profile = tempfile::tempdir().unwrap();
        let store = Store::at(profile.path()).unwrap();
        let mut app = TuxShell::new(&ctx, store).unwrap();
        app.motion = false;
        app.intro = false;
        let mut d = Driver {
            ctx,
            app,
            _profile: profile,
            t: 2.,
            size: vec2(STARTING_WIDTH, STARTING_HEIGHT),
            labels: vec![],
        };
        d.settle();
        d
    }
    fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.t += 1. / 60.;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.t),
            modifiers,
            events,
            focused: true,
            ..Default::default()
        };
        let output = self.ctx.run(input, |ctx| self.app.draw(ctx, self.t as f32));
        self.labels = self
            .ctx
            .data_mut(|data| data.remove_temp::<Icons>(Id::NULL))
            .unwrap_or_default();
        // label() searches backwards, so prefer the first visible host card.
        self.labels.reverse();
        for shape in output.shapes {
            text_rects(&shape.shape, shape.clip_rect, &mut self.labels)
        }
    }
    fn idle(&mut self) {
        self.frame(vec![], Modifiers::NONE)
    }
    fn settle(&mut self) {
        for _ in 0..4 {
            self.idle()
        }
    }
    fn click(&mut self, x: f32, y: f32) {
        let pos = pos2(x, y);
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        for pressed in [true, false] {
            self.frame(
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                Modifiers::NONE,
            );
        }
        self.settle();
    }
    fn has(&self, s: &str) -> bool {
        self.labels.iter().any(|(label, _)| label == s)
    }
    fn label(&self, s: &str) -> Rect {
        self.labels
            .iter()
            .rev()
            .find(|(label, _)| label == s)
            .unwrap_or_else(|| {
                panic!(
                    "Missing {s} on page {:?}, visible labels: {:?}",
                    self.app.page, self.labels
                )
            })
            .1
    }
    fn press(&mut self, s: &str) {
        let p = self.label(s).center();
        self.click(p.x, p.y)
    }
    fn type_text(&mut self, s: &str) {
        self.frame(vec![Event::Text(s.into())], Modifiers::NONE);
        self.idle()
    }
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame(
                vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers,
                }],
                modifiers,
            )
        }
        self.settle();
    }
    fn wait(&mut self, condition: impl Fn(&TuxShell) -> bool) {
        let start = Instant::now();
        while !condition(&self.app) {
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "timeout, stages {:?}, notice {:?}",
                self.app
                    .tabs
                    .iter()
                    .map(|t| (t.stage, t.detail))
                    .collect::<Vec<_>>(),
                self.app.notice
            );
            std::thread::sleep(Duration::from_millis(8));
            self.idle();
        }
        self.settle();
    }
    fn add(&mut self, name: &str, addr: &str, user: &str) {
        self.key(Key::N, control(false));
        assert!(self.has("Display name"));
        self.type_text(name);
        self.press("Hostname or IP address");
        self.type_text(addr);
        self.press("SSH username");
        self.type_text(user);
        self.press("Save host");
        assert!(
            self.app.dialog.is_none(),
            "could not save host: {:?}",
            self.labels
        );
    }
    fn seed(&mut self, h: Host) -> Host {
        let h = self.app.store.save(h).unwrap();
        self.app.refresh();
        self.settle();
        h
    }
}
fn control(shift: bool) -> Modifiers {
    Modifiers {
        command: true,
        ctrl: true,
        shift,
        ..Modifiers::NONE
    }
}
fn sample() -> Host {
    Host {
        name: "Studio".into(),
        address: "studio.example".into(),
        user: "casey".into(),
        ..Host::new()
    }
}

#[test]
fn editor_search_favorites_and_actions() {
    let mut d = Driver::new();
    assert!(d.has("Add your first host"));
    d.press("Add host");
    d.press("Save host");
    assert!(d.app.hosts.is_empty());
    assert!(d.has("Enter a hostname, IPv4 address or IPv6 address without a port."));
    d.key(Key::Escape, Modifiers::NONE);
    d.add("Studio", "STUDIO.example.", "casey");
    assert_eq!(d.app.hosts.len(), 1);
    assert_eq!(d.app.hosts[0].name, "Studio");
    assert_eq!(d.app.hosts[0].login(), "casey@studio.example:22");
    d.press("Add to favorites");
    assert!(d.app.hosts[0].favorite);
    d.press("Favorites");
    assert_eq!(d.app.page, Page::Favorites);
    d.key(Key::K, control(false));
    d.type_text("missing");
    assert_eq!(d.app.query, "missing");
    assert!(d.has("No matching hosts"));
    d.press("Clear search");
    assert!(d.has("Studio"));
    d.key(Key::H, control(true));
    assert_eq!(d.app.page, Page::Hosts);
    d.type_text("CASEY");
    assert!(d.has("Studio"));
    d.press("Host actions");
    d.press("Duplicate host");
    d.press("Save host");
    assert!(d.app.query.is_empty());
    assert_eq!(d.app.hosts.len(), 2);
    assert!(d.has("Studio copy"));
    d.press("Host actions");
    d.press("Edit host");
    d.type_text("Home");
    d.press("Save changes");
    assert!(
        d.has("Home"),
        "after edit: {:?}",
        d.app
            .hosts
            .iter()
            .map(|h| h.name.as_str())
            .collect::<Vec<_>>()
    );
    d.press("Host actions");
    d.press("Remove host");
    d.press("Cancel");
    assert_eq!(d.app.hosts.len(), 2);
    d.press("Host actions");
    d.press("Remove host");
    d.press("Remove host");
    assert_eq!(d.app.hosts.len(), 1);
}
#[test]
fn responsive_pages_and_keyboard_navigation() {
    let mut d = Driver::new();
    d.seed(sample());
    assert!(d.has("Never connected"));
    d.size = vec2(820., 540.);
    d.settle();
    assert!(!d.has("Never connected"));
    assert!(d.has("Connect"));
    d.press("Known hosts");
    assert!(d.has("No verified servers"));
    d.press("Terminal");
    assert!(d.has("No terminal tabs"));
    d.key(Key::N, control(false));
    assert!(d.app.dialog.is_none());
    d.press("View hosts");
    assert_eq!(d.app.page, Page::Hosts);
    d.press("Collapse sidebar");
    assert!(d.app.compact);
    assert!(d.has("Never connected"));
    d.press("Expand sidebar");
    assert!(!d.app.compact);
    d.press("Enable animations");
    assert!(d.app.motion && d.app.store.motion().unwrap());
    d.press("Pause animations");
    assert!(!d.app.motion && !d.app.store.motion().unwrap());
}
#[test]
fn failed_password_removal_keeps_host_and_flag() {
    struct Locked;
    impl Vault for Locked {
        fn save(&self, _: &str, _: &str) -> Result<()> {
            unreachable!()
        }
        fn load(&self, _: &str) -> Result<Secret> {
            unreachable!()
        }
        fn erase(&self, _: &str) -> Result<()> {
            Err(vault::UNAVAILABLE)
        }
    }
    let mut d = Driver::new();
    d.app.vault = Arc::new(Locked);
    let host = d.seed(sample());
    d.app
        .store
        .approve(
            &host,
            &HostKey {
                digest: [11; 32],
                algorithm: "ssh-ed25519".into(),
            },
        )
        .unwrap();
    d.app.store.mark_saved(&host, true).unwrap();
    d.app.refresh();
    d.press("Host actions");
    d.press("Remove host");
    d.press("Remove host");
    d.wait(|a| a.removal.is_none());
    assert!(d.app.store.host(&host.id).unwrap().saved);
    assert!(d.has(vault::UNAVAILABLE));
}

#[test]
fn known_hosts_and_pin_removal() {
    let mut d = Driver::new();
    let host = d.seed(sample());
    let key = HostKey {
        digest: [11; 32],
        algorithm: "ssh-ed25519".into(),
    };
    d.app.store.approve(&host, &key).unwrap();
    d.app.refresh();
    d.press("Known hosts");
    assert!(d.has(&key.display()));
    d.press("Forget key");
    d.key(Key::Enter, Modifiers::NONE);
    assert_eq!(d.app.pins.len(), 1);
    d.press("Forget key");
    d.press("Forget key");
    assert!(d.app.store.pin(&host).unwrap().is_none());
    assert!(d.has("No verified servers"));
}

fn visible_text(t: &Tab) -> String {
    let (width, height) = t.term.size;
    (0..height)
        .map(|row| {
            (0..width)
                .filter_map(|col| t.term.cell(row, col))
                .map(vt100::Cell::contents)
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn interactive_session_from_host_to_disconnect() {
    let mut d = Driver::new();
    let local = loopback();
    d.app.vault = local.vault.clone();
    let host = d.seed(local.host);
    d.press("Connect");
    d.wait(|a| matches!(a.dialog, Some(Dialog::Trust { .. })));
    assert!(d.has(&local.key.display()));
    d.press("Trust and continue");
    assert!(d.app.pins.is_empty());
    assert_eq!(local.attempts.load(Ordering::SeqCst), 0);
    d.press("I verified this fingerprint independently");
    d.press("Trust and continue");
    assert!(matches!(d.app.dialog, Some(Dialog::Login { .. })));
    assert_eq!(d.app.store.pin(&host).unwrap().unwrap().key, local.key);
    assert_eq!(local.attempts.load(Ordering::SeqCst), 0);
    d.type_text(&local.secret);
    assert!(
        matches!(&d.app.dialog,Some(Dialog::Login{secret,..}) if secret.as_str()==local.secret.as_str()),
        "sign-in input did not receive focus, focus is {:?}",
        d.ctx.memory(|m| m.focused())
    );
    assert!(
        !d.labels
            .iter()
            .any(|(s, _)| s.contains(local.secret.as_str()))
    );
    d.press("Save password in the system credential store");
    d.press("Sign in");
    assert!(
        !matches!(d.app.dialog, Some(Dialog::Login { .. })),
        "sign-in action still open, matching buttons: {:?}",
        d.labels
            .iter()
            .filter(|(s, _)| s == "Sign in")
            .collect::<Vec<_>>()
    );
    d.wait(|a| a.tabs[0].stage == Stage::Live && visible_text(&a.tabs[0]).contains("ready"));
    let saved = d.app.store.host(&host.id).unwrap();
    assert!(saved.saved && saved.last.is_some());
    let account = vault::account(&host, &local.key);
    assert_eq!(
        local.vault.load(&account).unwrap().as_str(),
        local.secret.as_str()
    );
    assert_eq!(local.attempts.load(Ordering::SeqCst), 1);
    d.size = vec2(1016., 630.);
    d.settle();
    let first_size = d.app.tabs[0].term.size;
    let (cols, rows) = first_size;
    let expected = format!("{cols}x{rows}");
    d.wait(|a| visible_text(&a.tabs[0]).contains(&expected));
    d.key(Key::Equals, control(false));
    assert_eq!(d.app.tabs[0].term.font, 16.);
    assert_ne!(d.app.tabs[0].term.size, first_size);
    d.key(Key::Num0, control(false));
    assert_eq!(d.app.tabs[0].term.font, 15.);
    d.type_text("typed");
    d.wait(|a| visible_text(&a.tabs[0]).contains("typed"));
    d.frame(
        vec![Event::Paste("must not be inserted".into())],
        control(false),
    );
    d.frame(vec![Event::Paste("A\r\nB".into())], control(true));
    d.settle();
    assert!(matches!(
        d.app.dialog,
        Some(Dialog::Confirm(Confirm::Paste(..)))
    ));
    d.press("Cancel");
    assert!(!visible_text(&d.app.tabs[0]).contains("must not be inserted"));
    d.frame(vec![Event::Paste("safe".into())], control(true));
    d.wait(|a| visible_text(&a.tabs[0]).contains("safe"));
    d.frame(vec![Event::Paste("one\ntwo".into())], control(true));
    d.settle();
    d.press("Paste lines");
    d.wait(|a| visible_text(&a.tabs[0]).contains("two"));
    d.size = vec2(STARTING_WIDTH, STARTING_HEIGHT);
    d.settle();
    d.press("Hosts");
    assert!(d.has("1 live session"));
    assert!(d.has("Connected"));
    d.press("Terminal");
    d.key(Key::W, control(true));
    assert!(d.has("Disconnect session?"));
    d.press("Cancel");
    d.press("Disconnect");
    d.press("Disconnect");
    d.wait(|a| a.retiring.is_empty());
    assert!(d.app.tabs.is_empty());
    assert_eq!(d.app.page, Page::Hosts);
    d.press("Host actions");
    d.press("Forget password");
    d.press("Forget password");
    d.wait(|a| a.removal.is_none());
    assert!(local.vault.load(&account).is_err());
    assert!(!d.app.store.host(&host.id).unwrap().saved);
}

#[test]
fn mismatched_server_never_receives_a_login() {
    let mut d = Driver::new();
    let local = loopback();
    d.app.vault = local.vault.clone();
    let host = d.seed(local.host);
    let old = HostKey {
        digest: [99; 32],
        algorithm: "ssh-ed25519".into(),
    };
    d.app.store.approve(&host, &old).unwrap();
    d.press("Connect");
    d.wait(|a| a.tabs[0].stage == Stage::Mismatch);
    assert!(d.has("Host key changed"));
    assert!(
        d.labels
            .iter()
            .any(|(s, _)| s.contains(&old.display()) && s.contains(&local.key.display()))
    );
    assert!(!d.has("Reconnect") && !d.has("Sign in"));
    assert_eq!(d.app.store.pin(&host).unwrap().unwrap().key, old);
    assert_eq!(local.attempts.load(Ordering::SeqCst), 0);
    d.press("Close tab");
    d.wait(|a| a.retiring.is_empty());
}

#[test]
fn switch_tabs_and_cancel_without_login() {
    let mut d = Driver::new();
    for index in 0..2 {
        let local = loopback();
        let host = d.seed(Host {
            name: format!("Server {index}"),
            ..local.host
        });
        d.app.store.approve(&host, &local.key).unwrap();
        d.app.connect(&d.ctx, &host.id, None);
        d.wait(|a| matches!(a.dialog, Some(Dialog::Login { .. })));
        d.key(Key::Escape, Modifiers::NONE);
        d.wait(|a| a.tabs[index].worker.is_none());
        assert_eq!(d.app.tabs[index].stage, Stage::Closed);
        assert_eq!(local.attempts.load(Ordering::SeqCst), 0);
    }
    assert_eq!(d.app.selected, 1);
    d.key(Key::Tab, control(false));
    assert_eq!(d.app.selected, 0);
    d.key(Key::Tab, control(true));
    assert_eq!(d.app.selected, 1);
    d.press("Server 0");
    assert_eq!(d.app.selected, 0);
    d.key(Key::W, control(true));
    assert_eq!(d.app.tabs.len(), 1);
    d.press("Close tab");
    assert_eq!(d.app.page, Page::Hosts);
}

#[test]
fn private_key_form_validates_then_saves_the_path() {
    let mut d = Driver::new();
    d.press("Add host");
    d.type_text("Key login");
    d.press("Hostname or IP address");
    d.type_text("studio.example");
    d.press("SSH username");
    d.type_text("casey");
    d.press("Password");
    d.press("Private key file");
    assert!(d.has("Path to a local key"));
    d.press("Save host");
    assert!(d.has("Select an absolute local path to your private key."));
    assert!(d.app.hosts.is_empty());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("example.key");
    d.press("Path to a local key");
    d.type_text(&path.to_string_lossy());
    d.press("Add to favorites");
    d.press("Save host");
    assert_eq!(d.app.hosts.len(), 1);
    let h = &d.app.hosts[0];
    assert!(h.favorite);
    assert!(!h.saved);
    assert_eq!(
        h.key_path.as_ref().unwrap(),
        &path.to_string_lossy().replace('\\', "/")
    );
    assert!(d.has("Private key"));
}

#[test]
fn quit_with_active_sessions_requests_consent() {
    let mut d = Driver::new();
    let local = loopback();
    let h = d.seed(local.host);
    d.app.connect(&d.ctx, &h.id, None);
    d.wait(|a| matches!(a.dialog, Some(Dialog::Trust { .. })));
    for confirm in [false, true] {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, d.size)),
            time: Some(d.t),
            ..Default::default()
        };
        raw.viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .events
            .push(ViewportEvent::Close);
        let output = d.ctx.run(raw, |ctx| d.app.draw(ctx, d.t as f32));
        assert!(
            output.viewport_output[&ViewportId::ROOT]
                .commands
                .iter()
                .any(|cmd| matches!(cmd, ViewportCommand::CancelClose))
        );
        d.settle();
        assert!(d.has("Quit TuxShell?"));
        if confirm {
            d.press("Disconnect and quit");
            d.wait(|a| a.tabs[0].worker.is_none());
            assert!(d.app.quitting);
        } else {
            d.press("Cancel");
            assert!(d.has("Verify this server"));
            assert!(!d.app.quitting);
        }
    }
    assert_eq!(local.attempts.load(Ordering::SeqCst), 0);
}
