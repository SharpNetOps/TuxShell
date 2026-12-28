use crate::{
    art::{self, *},
    config::*,
    host::{Host, Pin, Result},
    session::{Changes, Stage, Tab},
    store::{Store, local_date},
    vault::{self, Secret, Vault},
};
use eframe::egui::*;
use std::{sync::Arc, time::Duration};
mod dialogs;
mod shell;
#[cfg(test)]
mod tests;
mod widgets;
mod workspace;
use dialogs::{Confirm, Dialog, Menu};
use widgets::{Button, *};

const IN_USE: &str =
    "Disconnect this host and wait for pending credential operations to finish first.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Hosts,
    Favorites,
    Terminal,
    Known,
}

struct PendingRemoval {
    host: Host,
    remove_host: bool,
    worker: std::thread::JoinHandle<Result<()>>,
}

pub struct TuxShell {
    removal: Option<PendingRemoval>,
    store: Store,
    vault: Arc<dyn Vault>,
    hosts: Vec<Host>,
    pins: Vec<Pin>,
    intro: bool,
    logo: TextureHandle,
    motion: bool,
    compact: bool,
    time: f32,
    phase: f32,
    entered: f32,
    page: Page,
    favorites: bool,
    query: String,
    focus_search: bool,
    tabs: Vec<Tab>,
    retiring: Vec<Tab>,
    selected: usize,
    next_id: u64,
    show_tab: bool,
    dialog: Option<Dialog>,
    menu: Option<Menu>,
    notice: Option<(String, f32)>,
    quitting: bool,
}
impl TuxShell {
    pub fn new(ctx: &Context, store: Store) -> Result<Self> {
        art::configure(ctx);
        let icon = art::icon();
        let image = ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        );
        let hosts = store.hosts()?;
        let pins = store.pins()?;
        let motion = store.motion()?;
        Ok(Self {
            removal: None,
            store,
            vault: Arc::new(vault::Native),
            hosts,
            pins,
            motion,
            intro: motion,
            logo: ctx.load_texture(
                "TuxShell",
                image,
                TextureOptions {
                    mipmap_mode: Some(TextureFilter::Linear),
                    ..TextureOptions::LINEAR
                },
            ),
            compact: false,
            time: 0.,
            phase: 0.,
            entered: -1.,
            page: Page::Hosts,
            favorites: false,
            query: String::new(),
            focus_search: false,
            tabs: vec![],
            retiring: vec![],
            selected: 0,
            next_id: 1,
            show_tab: false,
            dialog: None,
            menu: None,
            notice: None,
            quitting: false,
        })
    }
    fn refresh(&mut self) {
        match (self.store.hosts(), self.store.pins()) {
            (Ok(h), Ok(p)) => {
                self.hosts = h;
                self.pins = p
            }
            (Err(e), _) | (_, Err(e)) => self.message(e),
        }
    }
    fn message(&mut self, text: &str) {
        self.notice = Some((text.into(), self.time + NOTICE_DURATION as f32 / 1000.));
    }
    fn update_list(&mut self, out: Result<()>) {
        match out {
            Ok(()) => self.refresh(),
            Err(e) => self.message(e),
        }
    }
    fn busy(&self, id: &str) -> bool {
        self.removing(id)
            || self
                .tabs
                .iter()
                .chain(&self.retiring)
                .any(|t| t.host.id == id && t.busy())
    }
    fn removing(&self, id: &str) -> bool {
        self.removal.as_ref().is_some_and(|op| op.host.id == id)
    }
    fn in_use(&self, endpoint: &str) -> bool {
        self.tabs
            .iter()
            .chain(&self.retiring)
            .any(|t| t.host.endpoint() == endpoint && t.busy())
    }
    fn home(&self) -> Page {
        if self.favorites {
            Page::Favorites
        } else {
            Page::Hosts
        }
    }
    fn goto(&mut self, page: Page) {
        if matches!(page, Page::Favorites | Page::Hosts) {
            self.favorites = page == Page::Favorites;
        }
        if self.page != page {
            if !(matches!(self.page, Page::Hosts | Page::Favorites)
                && matches!(page, Page::Hosts | Page::Favorites))
            {
                self.entered = self.time;
            }
            self.menu = None;
            self.page = page;
        }
    }
    fn current_id(&self) -> Option<u64> {
        self.tabs.get(self.selected).map(|t| t.id)
    }
    fn activate(&mut self, index: usize) {
        if index >= self.tabs.len() {
            return;
        }
        self.selected = index;
        self.show_tab = true;
        self.goto(Page::Terminal);
    }
    fn cycle(&mut self, back: bool) {
        let n = self.tabs.len();
        if n > 0 {
            self.activate((self.selected + if back { n - 1 } else { 1 }) % n);
        }
    }
    fn connect(&mut self, ctx: &Context, id: &str, replace: Option<u64>) {
        if self.removing(id) {
            self.message(IN_USE);
            return;
        }
        let host = match self.store.host(id) {
            Ok(h) => h,
            Err(_) => {
                self.message("This login changed or was removed. Connect from Hosts.");
                return;
            }
        };
        let index = if let Some(previous) = replace {
            let Some(i) = self.tabs.iter().position(|t| t.id == previous) else {
                return;
            };
            let t = &self.tabs[i];
            if t.stage == Stage::Mismatch || t.stage.active() {
                return;
            }
            if t.worker.is_some() {
                self.message("This session is still closing. Wait a moment and reconnect.");
                return;
            }
            if t.host.id != host.id || !t.host.same_login(&host) {
                self.message("This login changed or was removed. Connect from Hosts.");
                return;
            }
            i
        } else {
            self.tabs.len()
        };
        match Tab::start(self.next_id, host, self.vault.clone(), ctx) {
            Ok(tab) => {
                self.next_id += 1;
                if index == self.tabs.len() {
                    self.tabs.push(tab)
                } else {
                    self.tabs[index] = tab
                }
                self.activate(index);
            }
            Err(e) => self.message(e),
        }
    }
    fn ask_close(&mut self, id: u64) {
        if let Some(tab) = self.tabs.iter().find(|t| t.id == id) {
            if tab.shell && tab.stage.active() {
                self.dialog = Some(Dialog::Confirm(Confirm::Disconnect(
                    id,
                    tab.host.endpoint(),
                )));
            } else {
                self.close(id)
            }
        }
    }
    fn close(&mut self, id: u64) {
        let Some(index) = self.tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let mut tab = self.tabs.remove(index);
        tab.stop();
        if tab.worker.is_some() {
            self.retiring.push(tab);
        }
        if index < self.selected {
            self.selected -= 1;
        }
        self.selected = self.selected.min(self.tabs.len().saturating_sub(1));
        self.show_tab = true;
        if self.tabs.is_empty() {
            self.goto(self.home());
        }
    }
    fn tick(&mut self, ctx: &Context) {
        if let Some(op) = self.removal.take() {
            if op.worker.is_finished() {
                let result = op
                    .worker
                    .join()
                    .unwrap_or(Err(vault::UNAVAILABLE))
                    .and_then(|_| {
                        self.store.mark_saved(&op.host, false)?;
                        if op.remove_host {
                            self.store.remove(&op.host.id)?;
                        }
                        Ok(())
                    });
                self.update_list(result);
            } else {
                self.removal = Some(op);
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
        let mut changes = Changes::default();
        for t in self.tabs.iter_mut().chain(&mut self.retiring) {
            t.tick(&self.store, ctx, &mut changes);
        }
        self.retiring.retain(|t| t.worker.is_some());
        if changes.refresh {
            self.refresh();
        }
        if let Some(e) = changes.notice {
            self.message(e);
        }
        if self.dialog.as_ref().is_some_and(|d| !d.still_valid(self)) {
            self.dialog = None;
        }
        if self.menu.is_none()
            && self.dialog.is_none()
            && self.page == Page::Terminal
            && let Some(tab) = self.tabs.get(self.selected)
        {
            self.dialog = Dialog::prompt(tab);
        }
        if let Some((_, end)) = &self.notice {
            if self.time >= *end {
                self.notice = None
            } else {
                ctx.request_repaint_after(Duration::from_secs_f32(*end - self.time));
            }
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            let count = self.tabs.iter().filter(|t| t.stage.active()).count();
            if count != 0 {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.menu = None;
                self.dialog = Some(Dialog::Confirm(Confirm::Quit(count)));
            } else if self.removal.is_some()
                || self
                    .tabs
                    .iter()
                    .chain(&self.retiring)
                    .any(|t| t.worker.is_some())
            {
                self.quitting = true;
            }
        }
        if self.quitting {
            self.dialog = None;
            self.menu = None;
            for tab in &mut self.tabs {
                if tab.stage.active() {
                    tab.stop()
                }
            }
            if self.removal.is_some()
                || self
                    .tabs
                    .iter()
                    .chain(&self.retiring)
                    .any(|t| t.worker.is_some())
            {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                ctx.request_repaint_after(Duration::from_millis(10));
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }
    fn shortcuts(&mut self, ctx: &Context) {
        if self.dialog.is_some() || self.menu.is_some() {
            return;
        }
        let pressed = |key, shift| {
            ctx.input_mut(|i|{
            if !i.events.iter().any(|e|matches!(e,Event::Key{key:k,pressed:true,modifiers:m,..} if *k==key && m.command && m.shift==shift && !m.alt)){return false}
            i.consume_key(Modifiers{command:true,shift,..Modifiers::NONE},key)
        })
        };
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F11)) {
            let full = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!full));
        }
        if pressed(Key::H, true) {
            self.goto(Page::Hosts);
            self.focus_search = true;
        } else if pressed(Key::Tab, true) {
            self.cycle(true);
        } else if pressed(Key::Tab, false) {
            self.cycle(false);
        } else if self.page == Page::Terminal {
            if pressed(Key::W, true)
                && let Some(id) = self.current_id()
            {
                self.ask_close(id)
            }
        } else if pressed(Key::N, false) {
            self.dialog = Some(Dialog::add())
        } else if pressed(Key::K, false) {
            self.goto(self.home());
            self.focus_search = true;
        }
    }
    pub fn draw(&mut self, ctx: &Context, time: f32) {
        let active = ctx.input(|i| i.focused && !i.viewport().minimized.unwrap_or(false));
        if active && self.motion {
            self.phase += (time - self.time).clamp(0., 0.1);
        }
        self.time = time;
        let intro_ms = time * 1000.;
        let mut skip = false;
        if self.intro {
            skip = ctx.input(|i| {
                i.pointer.any_click()
                    || [Key::Escape, Key::Space, Key::Enter]
                        .iter()
                        .any(|k| i.key_pressed(*k))
            });
            if skip || intro_ms >= (INTRO_MOVEMENT + INTRO_FADE) as f32 {
                self.intro = false
            }
            ctx.request_repaint();
        }
        self.tick(ctx);
        if !self.intro && !skip && !self.quitting {
            self.shortcuts(ctx)
        }
        if self.motion
            && active
            && !self.intro
            && (!self.compact
                || self.page != Page::Terminal
                || self
                    .tabs
                    .get(self.selected)
                    .is_some_and(|t| t.stage.pending()))
        {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        CentralPanel::default()
            .frame(Frame::NONE.fill(CANVAS))
            .show(ctx, |ui| {
                let bounds = ui.max_rect();
                if !self.intro || intro_ms >= INTRO_MOVEMENT as f32 {
                    if self.intro
                        || self.quitting
                        || skip
                        || self.dialog.is_some()
                        || self.menu.is_some()
                    {
                        ui.disable();
                        ui.set_opacity(1.);
                    }
                    let t = if self.motion && self.page != Page::Terminal {
                        SIDEBAR_TRANSITION as f32 / 1000.
                    } else {
                        0.
                    };
                    let narrow = ctx.animate_bool_with_time_and_easing(
                        Id::new("compact"),
                        self.compact,
                        t,
                        tween,
                    );
                    let rail = (EXPANDED_SIDEBAR + (COLLAPSED_SIDEBAR - EXPANDED_SIDEBAR) * narrow)
                        .round();
                    let (sidebar, mut body) = bounds.split_left_right_at_x(bounds.left() + rail);
                    self.sidebar(ui, sidebar);
                    if let Some((s, _)) = &self.notice {
                        let galley = ui.painter().layout(
                            s.clone(),
                            FontId::proportional(14.),
                            color(0xffe3b5),
                            body.width() - 36.,
                        );
                        let y = body.bottom() - galley.size().y - 20.;
                        ui.painter().rect_filled(
                            Rect::from_min_max(pos2(body.left(), y), body.max),
                            0,
                            color(0x393022),
                        );
                        ui.painter().galley(
                            pos2(body.left() + 18., y + 10.),
                            galley,
                            color(0xffe3b5),
                        );
                        body.max.y = y;
                    }
                    let mut page = ui.new_child(UiBuilder::new().id_salt("page").max_rect(body));
                    page.set_clip_rect(body);
                    if self.motion && time - self.entered < 0.155 {
                        page.set_opacity(
                            0.72 + 0.28
                                * tween((time - self.entered) * 1000. / PAGE_TRANSITION as f32),
                        );
                        ctx.request_repaint();
                    }
                    match self.page {
                        Page::Hosts | Page::Favorites => self.hosts_page(&mut page, body),
                        Page::Known => self.known_page(&mut page, body),
                        Page::Terminal => self.terminal_page(&mut page, body),
                    }
                }
                if self.intro {
                    let mut p = ui.painter().clone();
                    p.set_opacity(
                        1. - fade((intro_ms - INTRO_MOVEMENT as f32) / INTRO_FADE as f32),
                    );
                    art::intro(&p, bounds, self.logo.id(), time);
                }
            });
        if !self.intro {
            self.show_menu(ctx);
            self.show_dialog(ctx);
        }
    }
}
