use super::*;
use crate::{
    host::{self, valid_secret},
    ssh::Login,
};

pub(super) enum Menu {
    Host(Pos2, Host),
    Terminal(Pos2, u64),
}
pub(super) enum Confirm {
    Remove(Host),
    ForgetPassword(Host),
    ForgetKey(Pin),
    Disconnect(u64, String),
    Quit(usize),
    Paste(u64, String, ZeroPaste),
}
pub(super) type ZeroPaste = zeroize::Zeroizing<String>;

pub(super) enum Dialog {
    Editor(Editor),
    Confirm(Confirm),
    Trust {
        id: u64,
        endpoint: String,
        algorithm: String,
        displayed: String,
        checked: bool,
    },
    Login {
        id: u64,
        host: Host,
        digest: host::Digest,
        displayed: String,
        secret: Secret,
        saved: bool,
        remember: bool,
        initial: bool,
    },
}
pub(super) struct Editor {
    host: Host,
    port: String,
    path: String,
    key: bool,
    duplicate: bool,
    initial: bool,
    error: Option<&'static str>,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum ResponseKind {
    Keep,
    Cancel,
    Accept,
    Connect,
}
use ResponseKind::*;

impl Confirm {
    fn words(&self) -> (&'static str, String, &'static str) {
        match self {
            Confirm::Remove(h) => (
                "Remove saved host?",
                format!(
                    "Remove {} and its saved password, if any. The verified server key stays in Known hosts.",
                    h.endpoint()
                ),
                "Remove host",
            ),
            Confirm::ForgetPassword(h) => (
                "Forget saved password?",
                format!(
                    "Remove the password for {} from the system credential store.",
                    h.endpoint()
                ),
                "Forget password",
            ),
            Confirm::ForgetKey(pin) => (
                "Forget this server key?",
                format!(
                    "Remove the trusted key for {}?\n\n{}\n\nVerify the next fingerprint independently before signing in.",
                    pin.endpoint(),
                    pin.key.display()
                ),
                "Forget key",
            ),
            Confirm::Disconnect(_, endpoint) => (
                "Disconnect session?",
                format!("Close the SSH session to {endpoint}? Running work may be interrupted."),
                "Disconnect",
            ),
            Confirm::Quit(n) => (
                "Quit TuxShell?",
                format!(
                    "This will close {n} active connection(s). Running work may be interrupted."
                ),
                "Disconnect and quit",
            ),
            Confirm::Paste(_, endpoint, text) => (
                "Paste multiple lines?",
                format!(
                    "Paste {} lines into {endpoint}? Newlines may run commands immediately. Only continue if you reviewed the clipboard.",
                    text.matches('\n').count() + 1
                ),
                "Paste lines",
            ),
        }
    }
}

impl Dialog {
    pub(super) fn add() -> Self {
        Self::edit(Host::new(), false)
    }
    pub(super) fn edit(host: Host, duplicate: bool) -> Self {
        let host = if duplicate { host.duplicate() } else { host };
        let path = host.key_path.clone().unwrap_or_default();
        Self::Editor(Editor {
            port: host.port.to_string(),
            key: host.key_path.is_some(),
            host,
            path,
            duplicate,
            initial: true,
            error: None,
        })
    }
    pub(super) fn prompt(t: &Tab) -> Option<Self> {
        let key = t.key.as_ref()?;
        match t.stage {
            Stage::Trust => Some(Self::Trust {
                id: t.id,
                endpoint: t.host.endpoint(),
                algorithm: key.algorithm.clone(),
                displayed: key.display(),
                checked: false,
            }),
            Stage::Login => Some(Self::Login {
                id: t.id,
                host: t.host.clone(),
                digest: key.digest,
                displayed: key.display(),
                secret: Secret::default(),
                saved: t.host.saved && t.host.key_path.is_none(),
                remember: false,
                initial: true,
            }),
            _ => None,
        }
    }
    pub(super) fn still_valid(&self, app: &TuxShell) -> bool {
        let tab = app.tabs.get(app.selected);
        let same = |id: u64, stage: Stage| {
            app.page == Page::Terminal && tab.is_some_and(|t| t.id == id && t.stage == stage)
        };
        match self {
            Self::Trust { id, .. } => same(*id, Stage::Trust),
            Self::Login { id, .. } => same(*id, Stage::Login),
            Self::Confirm(Confirm::Paste(id, ..)) => same(*id, Stage::Live),
            _ => true,
        }
    }
    fn lines_height(ctx: &Context, text: &str, font: FontId, minimum: f32) -> f32 {
        ctx.fonts_mut(|f| {
            f.layout(text.to_owned(), font, FOREGROUND, 454.)
                .size()
                .y
                .ceil()
        })
        .max(minimum)
    }
    fn geometry(&self, ctx: &Context) -> (&'static str, f32) {
        let height = |s: &str, font: FontId, min: f32| Self::lines_height(ctx, s, font, min);
        match self {
            Self::Editor(e) => (
                "editor",
                502. + if e.key { 51. } else { 0. } + if e.error.is_some() { 46. } else { 0. },
            ),
            Self::Trust {
                endpoint,
                displayed,
                ..
            } => {
                let endpoint_h = height(endpoint, bold_font(16.), 24.);
                let fingerprint_h = height(displayed, bold_font(14.), 23.);
                ("trust", 309. + endpoint_h - 24. + fingerprint_h - 23.)
            }
            Self::Login {
                host,
                displayed,
                secret,
                ..
            } => {
                let login_h = height(&host.login(), FontId::proportional(14.), 19.);
                let verified_h = height(
                    &format!("Verified  ·  {displayed}"),
                    FontId::proportional(12.),
                    21.,
                );
                let saved = if host.saved { 33. } else { 0. };
                let remember = if host.key_path.is_some() { 0. } else { 33. };
                let invalid =
                    if !secret.is_empty() && !valid_secret(secret, host.key_path.is_some()) {
                        23.
                    } else {
                        0.
                    };
                (
                    "login",
                    258. + saved + remember + login_h - 19. + verified_h - 21. + invalid,
                )
            }
            Self::Confirm(c) => (
                "confirm",
                (height(&c.words().1, FontId::proportional(14.), 0.) + 159.).max(
                    if matches!(c, Confirm::ForgetKey(_)) {
                        254.
                    } else {
                        200.
                    },
                ),
            ),
        }
    }
    fn render(&mut self, ui: &mut Ui, r: Rect) -> ResponseKind {
        let enter = ui.input(|i| i.key_pressed(Key::Enter)) && !Popup::is_any_open(ui.ctx());
        match self {
            Self::Editor(e) => e.render(ui, r, enter),
            Self::Trust {
                endpoint,
                algorithm,
                displayed,
                checked,
                ..
            } => {
                let x = r.left() + 26.;
                let y = r.top();
                title(ui, r, "Verify this server");
                wrap(
                    ui.painter(),
                    rect(x, y + 68., 454., 44.),
                    "This is the first connection to this address. Compare the full fingerprint with one provided by your administrator over a trusted channel.",
                    14.,
                    color(0xc0bcba),
                    false,
                );
                let extra = Self::lines_height(ui.ctx(), endpoint, bold_font(16.), 24.) - 24.;
                selectable(
                    ui,
                    rect(x, y + 117., 454., 24. + extra),
                    endpoint,
                    color(0xf2f0ef),
                    bold_font(16.),
                );
                let y = y + extra;
                left(
                    ui.painter(),
                    x,
                    y + 161.,
                    algorithm,
                    13.,
                    false,
                    color(0xc0bcba),
                );
                selectable(
                    ui,
                    rect(x, y + 179., 454., 23. + r.height() - 309. - extra),
                    displayed,
                    ACCENT,
                    bold_font(14.),
                );
                checkbox(
                    ui,
                    "independent",
                    pos2(x, r.bottom() - 99.),
                    "I verified this fingerprint independently",
                    checked,
                    true,
                );
                let result = footer(
                    ui,
                    r,
                    "Trust and continue",
                    if *checked {
                        Kind::Accept
                    } else {
                        Kind::Disabled
                    },
                    false,
                );
                if enter && result == Keep {
                    Cancel
                } else {
                    result
                }
            }
            Self::Login {
                host,
                displayed,
                secret,
                saved,
                remember,
                initial,
                ..
            } => {
                title(ui, r, "Sign in");
                let x = r.left() + 26.;
                let top = r.top();
                let mut y = top + 68.;
                let login = host.login();
                y += wrap(
                    ui.painter(),
                    rect(x, y, 454., 62.),
                    &login,
                    14.,
                    color(0xc0bcba),
                    false,
                ) + 20.;
                let verified = format!("Verified  ·  {displayed}");
                let verified_h =
                    Self::lines_height(ui.ctx(), &verified, FontId::proportional(12.), 21.);
                selectable(
                    ui,
                    rect(x, y, 454., verified_h),
                    &verified,
                    color(0x7ddfc0),
                    FontId::proportional(12.),
                );
                y += verified_h + 12.;
                let key = host.key_path.is_some();
                let prev = *saved;
                if host.saved && !key {
                    checkbox(ui, "saved", pos2(x, y), "Use saved password", saved, true);
                    y += 33.;
                }
                let id = ui.id().with("secret");
                if prev != *saved {
                    *initial = true;
                }
                if *saved {
                    zeroize::Zeroize::zeroize(&mut **secret);
                    *remember = false;
                    *initial = false;
                } else if *initial {
                    if !ready_for_focus(ui) {
                        ui.ctx().request_repaint();
                    } else {
                        focus(ui.ctx(), id, secret);
                        *initial = false;
                    }
                }
                field(
                    ui,
                    id,
                    rect(x, y, 454., 39.),
                    secret,
                    if key {
                        "Key passphrase, if required"
                    } else {
                        "Password"
                    },
                    true,
                    !*saved,
                );
                y += 51.;
                if !key {
                    checkbox(
                        ui,
                        "remember",
                        pos2(x, y),
                        "Save password in the system credential store",
                        remember,
                        !*saved,
                    );
                }
                let valid = *saved || valid_secret(secret, key);
                if !valid && !secret.is_empty() {
                    left(
                        ui.painter(),
                        x,
                        r.bottom() - 72.,
                        "Enter valid text without null characters, up to 4096 UTF-8 bytes.",
                        12.,
                        false,
                        WARNING,
                    );
                }
                let action = footer(
                    ui,
                    r,
                    "Sign in",
                    if valid { Kind::Accept } else { Kind::Disabled },
                    false,
                );
                if action == Keep && enter && valid {
                    Accept
                } else {
                    action
                }
            }
            Self::Confirm(c) => {
                let (heading, detail, button) = c.words();
                title(ui, r, heading);
                wrap(
                    ui.painter(),
                    rect(r.left() + 26., r.top() + 68., 454., r.height() - 144.),
                    &detail,
                    14.,
                    color(0xc0bcba),
                    false,
                );
                let decision = footer(
                    ui,
                    r,
                    button,
                    if matches!(c, Confirm::Paste(..)) {
                        Kind::Accept
                    } else {
                        Kind::Danger
                    },
                    false,
                );
                if decision == Keep && enter {
                    Cancel
                } else {
                    decision
                }
            }
        }
    }
}

fn ready_for_focus(ui: &Ui) -> bool {
    !ui.is_sizing_pass()
        && !ui.input(|i| i.pointer.any_click())
        && ui.memory(|m| m.top_modal_layer().is_none_or(|id| id == ui.layer_id()))
}
fn title(ui: &Ui, r: Rect, s: &str) {
    left(
        ui.painter(),
        r.left() + 26.,
        r.top() + 39.,
        s,
        22.,
        true,
        color(0xf7f5f4),
    );
}
fn footer(ui: &Ui, r: Rect, name: &str, kind: Kind, connect: bool) -> ResponseKind {
    let y = r.bottom() - 61.;
    let mut x = r.right() - 26.;
    let mut result = Keep;
    let mut draw = |label: &str, kind: Kind, action: ResponseKind| {
        let b = Button::new(label, kind);
        let w = b.width(ui.painter());
        x -= w;
        if b.show(ui, label, rect(x, y, w, 37.)).clicked() && kind != Kind::Disabled {
            result = action;
        }
        x -= 10.;
    };
    draw(name, kind, Accept);
    if connect {
        draw("Save and connect", Kind::Dialog, Connect);
    }
    draw("Cancel", Kind::Cancel, Cancel);
    result
}

impl Editor {
    fn render(&mut self, ui: &mut Ui, r: Rect, enter: bool) -> ResponseKind {
        let creating = self.host.id.is_empty();
        let name = if self.duplicate {
            "Duplicate host"
        } else if creating {
            "Add host"
        } else {
            "Edit host"
        };
        title(ui, r, name);
        let x = r.left() + 26.;
        let y = r.top();
        left(
            ui.painter(),
            x,
            y + 81.,
            "Save SSH connection details on this device.",
            14.,
            false,
            color(0xc0bcba),
        );
        let fx = x + 100.;
        let first = ui.id().with("Display name");
        if self.initial {
            if !ready_for_focus(ui) {
                ui.ctx().request_repaint();
            } else {
                focus(ui.ctx(), first, &self.host.name);
                self.initial = false;
            }
        }
        for (i, (label, value, hint)) in [
            ("Display name", &mut self.host.name, "Use the hostname"),
            ("Host", &mut self.host.address, "Hostname or IP address"),
            ("Port", &mut self.port, "22"),
            ("Username", &mut self.host.user, "SSH username"),
        ]
        .into_iter()
        .enumerate()
        {
            let top = y + 110. + i as f32 * (39. + FIELD_SPACING);
            left(
                ui.painter(),
                x,
                top + 18.,
                label,
                14.,
                false,
                color(0xf2f0ee),
            );
            let bounds = rect(fx, top, if i == 2 { PORT_FIELD_WIDTH } else { 354. }, 39.);
            let id = ui.id().with(label);
            if field(ui, id, bounds, value, hint, false, true).changed() {
                self.error = None;
            }
        }
        let auth = rect(fx, y + 314., 354., 39.);
        left(
            ui.painter(),
            x,
            y + 332.,
            "Sign in with",
            14.,
            false,
            color(0xf2f0ee),
        );
        let auth_btn = hit(ui, "auth-type", auth, "Sign in with");
        panel(
            ui.painter(),
            auth,
            7,
            CANVAS,
            if auth_btn.has_focus() {
                FOCUS
            } else {
                color(0x434348)
            },
        );
        left(
            ui.painter(),
            fx + 12.,
            auth.center().y,
            if self.key {
                "Private key file"
            } else {
                "Password"
            },
            14.,
            false,
            color(0xf2f0ee),
        );
        glyph(
            ui.painter(),
            Glyph::Down,
            auth.right_center() - vec2(12., 0.),
            14.,
            SECONDARY,
        );
        let was_key = self.key;
        Popup::menu(&auth_btn)
            .width(auth.width())
            .frame(Frame::popup(ui.style()).fill(color(0x27282b)))
            .show(|ui| {
                ui.set_min_width(auth.width() - 16.);
                for (method, label) in [(false, "Password"), (true, "Private key file")] {
                    if ui.selectable_label(self.key == method, label).clicked() {
                        self.key = method;
                        ui.close();
                    }
                }
            });
        if self.key != was_key {
            self.error = None;
            ui.ctx().request_repaint();
        }
        let mut cy = y + 364.;
        if self.key {
            left(
                ui.painter(),
                x,
                cy + 18.,
                "Private key",
                14.,
                false,
                color(0xf2f0ee),
            );
            let id = ui.id().with("file");
            if field(
                ui,
                id,
                rect(fx, cy, 254., 39.),
                &mut self.path,
                "Path to a local key",
                false,
                true,
            )
            .changed()
            {
                self.error = None;
            }
            if Button::new("Browse", Kind::Dialog)
                .show(ui, "browse", rect(fx + 264., cy + 1., 90., 37.))
                .clicked()
                && let Some(file) = rfd::FileDialog::new()
                    .set_title("Select private key")
                    .pick_file()
            {
                if let Some(path) = file.to_str() {
                    self.path = path.to_owned();
                    self.error = None;
                } else {
                    self.path.clear();
                    self.error = Some("Select a key with a UTF-8 file path.");
                }
            }
            cy += 51.;
        }
        checkbox(
            ui,
            "starred",
            pos2(fx, cy),
            "Add to favorites",
            &mut self.host.favorite,
            true,
        );
        left(
            ui.painter(),
            x,
            cy + 47.,
            "Credentials are requested only after the server key is verified.",
            13.,
            false,
            color(0xc0bcba),
        );
        if let Some(message) = self.error {
            wrap(
                ui.painter(),
                rect(x, cy + 66., 454., 44.),
                message,
                13.,
                color(0xff98aa),
                false,
            );
        }
        let result = footer(
            ui,
            r,
            if creating {
                "Save host"
            } else {
                "Save changes"
            },
            Kind::Accept,
            true,
        );
        if result == Keep && enter {
            Accept
        } else {
            result
        }
    }
    fn save(&self, app: &TuxShell) -> Result<Host> {
        let mut h = self.host.clone();
        if !h.id.is_empty() && app.busy(&h.id) {
            return Err(IN_USE);
        }
        h.port = self.port.trim().parse().map_err(|_| host::BAD_PORT)?;
        h.key_path = self.key.then(|| self.path.clone());
        app.store.save(h)
    }
}

impl TuxShell {
    pub(super) fn show_dialog(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        if !dialog.still_valid(self) {
            return;
        }
        let (kind, height) = dialog.geometry(ctx);
        let id = Id::new(("dialog", kind));
        let max_height = height.min(ctx.content_rect().height() - 28.);
        let frame = Frame::NONE
            .fill(color(0x1d1e21))
            .corner_radius(10)
            .stroke(Stroke::new(1.0_f32, color(0x434449)));
        let size = vec2(DIALOG_WIDTH, max_height) + Vec2::splat(2.);
        let area = Area::new(id)
            .kind(UiKind::Modal)
            .sense(Sense::hover())
            .order(Order::Foreground)
            .fixed_pos(ctx.content_rect().center() - size * 0.5)
            .default_size(size)
            .fade_in(false);
        let escape = ctx.input(|i| i.key_pressed(Key::Escape)) && !Popup::is_any_open(ctx);
        let shown = Modal::new(id).area(area).frame(frame).show(ctx, |ui| {
            ui.set_width(DIALOG_WIDTH);
            ui.set_height(max_height);
            ScrollArea::vertical()
                .max_height(max_height)
                .auto_shrink([false, true])
                .id_salt(kind)
                .scroll_bar_visibility(scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                .show(ui, |ui| {
                    let (_, r) = ui.allocate_space(vec2(DIALOG_WIDTH, height));
                    let mut child = ui.new_child(UiBuilder::new().id_salt(kind).max_rect(r));
                    child.set_clip_rect(r.intersect(ui.clip_rect()));
                    dialog.render(&mut child, r)
                })
                .inner
        });
        let result = if escape { Cancel } else { shown.inner };
        if result == Keep {
            self.dialog = Some(dialog);
            return;
        }
        ctx.request_repaint();
        if result == Cancel {
            if let Dialog::Trust { id, .. } | Dialog::Login { id, .. } = dialog
                && let Some(t) = self.tabs.iter_mut().find(|t| t.id == id)
            {
                t.stop()
            }
            return;
        }
        match dialog {
            Dialog::Editor(mut editor) => match editor.save(self) {
                Ok(h) => {
                    self.query.clear();
                    self.goto(Page::Hosts);
                    self.refresh();
                    if result == Connect {
                        self.connect(ctx, &h.id, None)
                    }
                }
                Err(e) => {
                    editor.error = Some(e);
                    self.dialog = Some(Dialog::Editor(editor));
                }
            },
            Dialog::Trust {
                id,
                displayed,
                checked: true,
                ..
            } => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    t.approve(&self.store, &displayed);
                    self.refresh();
                }
            }
            Dialog::Trust { .. } => {}
            Dialog::Login {
                id,
                digest,
                secret,
                saved,
                remember,
                ..
            } => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    t.login(
                        &self.store,
                        Login {
                            digest,
                            secret,
                            use_saved: saved,
                            remember,
                        },
                    );
                }
            }
            Dialog::Confirm(choice) => self.confirm(choice),
        }
    }

    fn remove_saved(&mut self, h: &Host, remove_host: bool) -> Result<()> {
        if self.busy(&h.id) {
            return Err(IN_USE);
        }
        let current = self.store.host(&h.id)?;
        if !current.same_login(h) {
            return Err("The login changed. Select the host again.");
        }
        if current.saved {
            let pin = self
                .store
                .pin(&current)?
                .ok_or("Could not verify the saved password reference.")?;
            if self.removal.is_some() {
                return Err("Wait for the previous password removal to finish.");
            }
            let account = vault::account(&current, &pin.key);
            let vault = self.vault.clone();
            let worker = std::thread::Builder::new()
                .spawn(move || vault.erase(&account))
                .map_err(|_| vault::UNAVAILABLE)?;
            self.removal = Some(super::PendingRemoval {
                host: current,
                remove_host,
                worker,
            });
            return Ok(());
        }
        if remove_host {
            self.store.remove(&current.id)?
        }
        Ok(())
    }

    fn confirm(&mut self, choice: Confirm) {
        let result = match choice {
            Confirm::Remove(h) => self.remove_saved(&h, true),
            Confirm::ForgetPassword(h) => self.remove_saved(&h, false),
            Confirm::ForgetKey(pin) => {
                if self.in_use(&pin.endpoint()) {
                    Err(IN_USE)
                } else {
                    self.store.forget_key(&pin)
                }
            }
            Confirm::Disconnect(id, _) => return self.close(id),
            Confirm::Quit(_) => {
                self.quitting = true;
                return;
            }
            Confirm::Paste(id, _, text) => {
                if self.page == Page::Terminal
                    && let Some(t) = self.tabs.get_mut(self.selected)
                    && t.id == id
                    && t.stage == Stage::Live
                {
                    let bytes = zeroize::Zeroizing::new(t.term.paste(&text));
                    if let Err(e) = t.send(&bytes) {
                        self.message(e)
                    }
                }
                return;
            }
        };
        self.update_list(result);
    }

    pub(super) fn show_menu(&mut self, ctx: &Context) {
        let Some(menu) = self.menu.take() else { return };
        if self.dialog.is_some() || ctx.input(|i| i.key_pressed(Key::Escape)) {
            return;
        }
        let mut rows = vec![];
        let (at, w, identity) = match &menu {
            Menu::Host(at, h) => {
                rows.push(("Edit host", "", true));
                rows.push(("Duplicate host", "", true));
                if h.saved {
                    rows.push(("Forget password", "", true));
                }
                rows.push(("Remove host", "", true));
                (*at, 193., "host")
            }
            Menu::Terminal(at, id) => {
                let Some(t) = self
                    .tabs
                    .get(self.selected)
                    .filter(|t| self.page == Page::Terminal && t.id == *id)
                else {
                    return;
                };
                rows.push(("Copy selection", "Ctrl+Shift+C", t.term.select.is_some()));
                rows.push(("Paste", "Ctrl+Shift+V", t.stage == Stage::Live));
                (*at, 260., "terminal")
            }
        };
        let size = vec2(w, 10. + 35. * rows.len() as f32);
        let bounds = ctx.content_rect().shrink(4.);
        let top_left = at.min(bounds.max - size).max(bounds.min);
        let panel_id = Id::new(("actions", identity));
        let mut action = None;
        Area::new(panel_id)
            .fixed_pos(top_left)
            .order(Order::Foreground)
            .fade_in(false)
            .default_size(size)
            .movable(false)
            .show(ctx, |ui| {
                let (_, r) = ui.allocate_space(size);
                panel(ui.painter(), r, 8, color(0x27282b), color(0x4c4c51));
                for (i, (label, hint, enabled)) in rows.into_iter().enumerate() {
                    let row = rect(r.left() + 5., r.top() + 5. + 35. * i as f32, w - 10., 35.);
                    if enabled {
                        let resp = hit(ui, label, row, label);
                        if resp.hovered() || resp.has_focus() {
                            ui.painter().rect_filled(row, 5, color(0x512a24));
                        }
                        if resp.clicked() {
                            action = Some(label);
                        }
                    }
                    let ink = if !enabled {
                        MUTED
                    } else if label == "Remove host" {
                        color(0xff97ab)
                    } else {
                        FOREGROUND
                    };
                    left(
                        ui.painter(),
                        row.left() + 11.,
                        row.center().y,
                        label,
                        14.,
                        false,
                        ink,
                    );
                    ui.painter().text(
                        row.right_center() - vec2(11., 0.),
                        Align2::RIGHT_CENTER,
                        hint,
                        FontId::proportional(13.),
                        MUTED,
                    );
                }
            });
        if let Some(action) = action {
            match menu {
                Menu::Host(_, host) => {
                    self.dialog = Some(match action {
                        "Edit host" => Dialog::edit(host, false),
                        "Duplicate host" => Dialog::edit(host, true),
                        "Forget password" => Dialog::Confirm(Confirm::ForgetPassword(host)),
                        _ => Dialog::Confirm(Confirm::Remove(host)),
                    });
                }
                Menu::Terminal(..) => {
                    if action == "Copy selection" {
                        self.copy_current(ctx)
                    } else {
                        self.paste_current()
                    }
                }
            }
            ctx.request_repaint();
        } else {
            let outside = ctx.input(|i| {
                i.pointer.any_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_none_or(|p| !Rect::from_min_size(top_left, size).contains(p))
            });
            if !outside {
                self.menu = Some(menu)
            } else {
                ctx.request_repaint()
            }
        }
    }
}
