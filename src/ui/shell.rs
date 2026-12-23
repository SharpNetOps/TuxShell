use super::*;
use crate::terminal::{Terminal, clean_paste, term_color};
use zeroize::Zeroizing;

enum Action {
    None,
    Close,
    Reconnect,
    Continue,
    Copy,
    Menu(Pos2),
}

impl TuxShell {
    pub(super) fn terminal_page(&mut self, ui: &mut Ui, r: Rect) {
        if self.tabs.is_empty() {
            if self.empty(
                ui,
                r.shrink(32.),
                "No terminal tabs",
                "Connect to a saved host to open an SSH session.",
                "View hosts",
                Glyph::Hosts,
            ) {
                self.goto(self.home())
            }
            return;
        }
        let (strip, body) = r.split_top_bottom_at_y(r.top() + TAB_STRIP_HEIGHT);
        self.tab_strip(ui, strip);
        let Some(t) = self.tabs.get_mut(self.selected) else {
            return;
        };
        let action = if t.shell {
            surface(ui, body, t)
        } else {
            connection(ui, body, t, self.phase, self.motion)
        };
        let id = t.id;
        let host_id = t.host.id.clone();
        let interactive =
            ui.is_enabled() && t.shell && self.dialog.is_none() && self.menu.is_none();
        let ctx = ui.ctx();
        match action {
            Action::Close => self.ask_close(id),
            Action::Reconnect => self.connect(ctx, &host_id, Some(id)),
            Action::Continue => self.dialog = Dialog::prompt(&self.tabs[self.selected]),
            Action::Menu(at) => self.menu = Some(Menu::Terminal(at, id)),
            Action::Copy => self.copy_current(ctx),
            Action::None if interactive => self.terminal_input(ctx),
            _ => {}
        }
    }

    fn tab_strip(&mut self, ui: &mut Ui, r: Rect) {
        ui.painter().rect_filled(r, 0, SIDEBAR);
        let mut strip = ui.new_child(
            UiBuilder::new()
                .id_salt("tabs")
                .max_rect(r)
                .layout(Layout::left_to_right(Align::Center)),
        );
        strip.set_clip_rect(r.intersect(ui.clip_rect()));
        let mut clicked = None;
        let mut close = None;
        ScrollArea::horizontal()
            .id_salt("tab-scroll")
            .auto_shrink([false, false])
            .max_height(r.height())
            .scroll_bar_visibility(scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(&mut strip, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                for (i, t) in self.tabs.iter().enumerate() {
                    let name = &t.host.name;
                    let w = (width(ui.painter(), name, 13., false) + 92.).clamp(148., 232.);
                    let (_, tab) = ui.allocate_space(vec2(w, TAB_STRIP_HEIGHT));
                    let active = i == self.selected;
                    if active && self.show_tab {
                        ui.scroll_to_rect(tab, None);
                    }
                    if !ui.is_rect_visible(tab) {
                        continue;
                    }
                    let click = hit(
                        ui,
                        ("activate", t.id),
                        tab.with_max_x(tab.right() - 35.),
                        name,
                    )
                    .on_hover_text(t.host.login());
                    if click.clicked() {
                        clicked = Some(i)
                    }
                    let p = ui.painter();
                    let ink = if active { FOREGROUND } else { SECONDARY };
                    p.rect_filled(
                        tab,
                        0,
                        if active {
                            CANVAS
                        } else if click.hovered() {
                            RAISED
                        } else {
                            SURFACE
                        },
                    );
                    p.rect_filled(tab.with_min_x(tab.right() - 1.), 0, BORDER);
                    if active {
                        p.rect_filled(tab.with_max_y(tab.top() + 2.), 0, FOCUS);
                    }
                    glyph(
                        p,
                        Glyph::Terminal,
                        tab.left_center() + vec2(22., 0.),
                        18.,
                        if t.stage == Stage::Live {
                            ONLINE
                        } else if t.stage.active() {
                            ACCENT
                        } else {
                            MUTED
                        },
                    );
                    ellipsis(
                        p,
                        rect(tab.left() + 40., tab.top(), w - 83., tab.height()),
                        name,
                        13.,
                        false,
                        ink,
                        false,
                    );
                    if Button::icon(Glyph::Close, "Close tab")
                        .show(
                            ui,
                            ("close", t.id),
                            box_at(tab.right_center() - vec2(21., 0.), 28., 28.),
                        )
                        .clicked()
                    {
                        close = Some(t.id);
                    }
                }
            });
        self.show_tab = false;
        if let Some(i) = clicked {
            self.activate(i);
        }
        if let Some(id) = close {
            self.ask_close(id);
        }
    }

    pub(super) fn copy_current(&mut self, ctx: &Context) {
        if let Some(t) = self.tabs.get(self.selected).filter(|t| t.shell) {
            let text = t.term.selection();
            if !text.is_empty() {
                ctx.copy_text(text)
            }
        }
    }
    pub(super) fn paste_current(&mut self) {
        if self
            .tabs
            .get(self.selected)
            .is_none_or(|t| t.stage != Stage::Live)
        {
            return;
        }
        match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
            Ok(text) => self.paste_text(&Zeroizing::new(text)),
            Err(_) => self.message("Could not read text from the clipboard."),
        }
    }
    fn paste_text(&mut self, source: &str) {
        let Some(t) = self
            .tabs
            .get_mut(self.selected)
            .filter(|t| t.stage == Stage::Live)
        else {
            return;
        };
        let text = match clean_paste(source) {
            Ok(text) if !text.is_empty() => Zeroizing::new(text),
            Ok(_) => return,
            Err(e) => return self.message(e),
        };
        if text.contains('\n') {
            self.dialog = Some(Dialog::Confirm(Confirm::Paste(
                t.id,
                t.host.endpoint(),
                text,
            )));
        } else {
            let bytes = Zeroizing::new(t.term.paste(&text));
            if let Err(e) = t.send(&bytes) {
                self.message(e)
            }
        }
    }
    fn terminal_input(&mut self, ctx: &Context) {
        let (events, mods) = ctx.input(|i| (i.events.clone(), i.modifiers));
        let index = self.selected;
        for event in events {
            if self.dialog.is_some() {
                break;
            }
            let tab = &mut self.tabs[index];
            let live = tab.stage == Stage::Live;
            let bytes = match event {
                // egui-winit translates these key presses to clipboard events.
                // A plain Ctrl+C/V/X remains terminal input.
                Event::Copy if mods.shift || mods.mac_cmd => {
                    self.copy_current(ctx);
                    continue;
                }
                Event::Copy => vec![3],
                Event::Cut if mods.shift => tab.term.key(Key::Delete, mods),
                Event::Cut => vec![24],
                Event::Paste(text) if mods.shift || mods.mac_cmd => {
                    self.paste_text(&Zeroizing::new(text));
                    continue;
                }
                Event::Paste(_) => vec![22],
                Event::Key {
                    key,
                    modifiers: m,
                    pressed: true,
                    ..
                } => match key {
                    Key::C if m.command && m.shift => {
                        self.copy_current(ctx);
                        continue;
                    }
                    Key::V if m.command && m.shift => {
                        self.paste_current();
                        continue;
                    }
                    Key::Insert if m.shift => {
                        self.paste_current();
                        continue;
                    }
                    Key::Plus | Key::Equals | Key::Minus | Key::Num0 if m.command && !m.alt => {
                        tab.term.zoom(match key {
                            Key::Minus => -1,
                            Key::Num0 => 0,
                            _ => 1,
                        });
                        ctx.request_repaint();
                        continue;
                    }
                    Key::PageUp | Key::PageDown if m.shift => tab.term.key(key, m),
                    _ if live => tab.term.key(key, m),
                    _ => continue,
                },
                Event::Ime(ImeEvent::Commit(s)) => {
                    self.paste_text(&s);
                    continue;
                }
                Event::Text(s) if live && !s.is_empty() && !s.chars().any(char::is_control) => {
                    if mods.alt && !mods.ctrl {
                        format!("\x1b{s}").into_bytes()
                    } else {
                        s.into_bytes()
                    }
                }
                _ => continue,
            };
            if live && !bytes.is_empty() {
                tab.term.bottom();
                if let Err(e) = tab.send(&bytes) {
                    self.message(e);
                    break;
                }
                ctx.request_repaint();
            }
        }
    }
}

fn connection(ui: &mut Ui, r: Rect, t: &Tab, phase: f32, motion: bool) -> Action {
    let w = (r.width() - 44.).min(530.);
    let mismatch = t.stage == Stage::Mismatch;
    let pending = t.stage.pending();
    let icon_h = if pending { 80. } else { 48. };
    let login = t.host.login();
    let length = |text: &str, px| {
        ui.painter()
            .layout(text.to_owned(), FontId::proportional(px), SECONDARY, w)
            .size()
            .y
    };
    let mut height = icon_h + 15. + 28. + 15. + length(&login, 14.) + 15. + ACTION_HEIGHT;
    if !t.detail.is_empty() {
        height += 15. + length(t.detail, 14.)
    }
    let comparison = if let (true, Some(old), Some(key)) = (mismatch, &t.old_key, &t.key) {
        let s = format!("Saved     {}\n\nReceived  {}", old.display(), key.display());
        let h = ui
            .painter()
            .layout(s.clone(), mono_font(14., false, false), WARNING, w - 28.)
            .size()
            .y
            + 28.;
        height += 15. + h;
        Some((s, h))
    } else {
        None
    };
    let mut child = ui.new_child(UiBuilder::new().id_salt(t.id).max_rect(r));
    child.set_clip_rect(r.intersect(ui.clip_rect()));
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            let (_, area) =
                ui.allocate_space(vec2(ui.available_width(), (height + 24.).max(r.height())));
            let x = area.center().x;
            let mut y = area.center().y - height / 2.;
            let c = pos2(x, y + icon_h / 2.);
            let p = ui.painter().clone();
            if pending {
                p.circle(c, 31., SELECTED, Stroke::new(1.0_f32, color(0x9a4a39)));
                let active = motion && ui.input(|i| i.focused);
                let f = if active {
                    (phase * 1000. / CONNECTION_PULSE as f32).fract()
                } else {
                    0.
                };
                let a = if active { 0.65 * (1. - f) } else { 0.3 };
                p.circle_stroke(
                    c,
                    31. * (1. + 0.38 * f * (2. - f)),
                    Stroke::new(1.0_f32, FOCUS.gamma_multiply(a)),
                );
            }
            let shape = match t.stage {
                Stage::Mismatch => Glyph::Alert,
                Stage::Trust => Glyph::Shield,
                Stage::Login | Stage::Authenticating => Glyph::Lock,
                _ => Glyph::Terminal,
            };
            glyph(
                &p,
                shape,
                c,
                if pending { 32. } else { 42. },
                if mismatch { WARNING } else { ACCENT },
            );
            y += icon_h + 15.;
            center(&p, pos2(x, y + 14.), t.stage.title(), 21., true, FOREGROUND);
            y += 43.;
            for s in [&login[..], t.detail] {
                if !s.is_empty() {
                    y += wrap(&p, rect(x - w / 2., y, w, 30.), s, 14., SECONDARY, true) + 15.;
                }
            }
            if let Some((s, h)) = comparison {
                let comparison = rect(x - w / 2., y, w, h);
                panel(&p, comparison, 9, color(0x251e27), color(0x553944));
                selectable(
                    ui,
                    comparison.shrink(14.),
                    &s,
                    WARNING,
                    mono_font(14., false, false),
                );
                y += h + 15.;
            }
            let active = t.stage.active();
            let close = Button::new(if active { "Cancel" } else { "Close tab" }, Kind::Normal);
            let next = Button::new(if active { "Continue" } else { "Reconnect" }, Kind::Primary);
            let both = !pending && !mismatch;
            let left_w = close.width(&p);
            let right_w = if both { next.width(&p) + 10. } else { 0. };
            let x = x - (left_w + right_w) / 2.;
            if close
                .show(ui, "stop", rect(x, y, left_w, ACTION_HEIGHT))
                .clicked()
            {
                return Action::Close;
            }
            if both
                && next
                    .show(
                        ui,
                        "next",
                        rect(x + left_w + 10., y, right_w - 10., ACTION_HEIGHT),
                    )
                    .clicked()
            {
                return if active {
                    Action::Continue
                } else {
                    Action::Reconnect
                };
            }
            Action::None
        })
        .inner
}

fn surface(ui: &mut Ui, area: Rect, t: &mut Tab) -> Action {
    let (screen, bar) = area.split_top_bottom_at_y(area.bottom() - STATUS_HEIGHT);
    let term = &mut t.term;
    if term.viewport(screen.size())
        && let Some(worker) = &t.worker
    {
        worker.resize(term.size)
    }
    let origin = screen.min + Vec2::splat(GRID_MARGIN);
    let id = ui.make_persistent_id(("terminal", t.id));
    let input = ui
        .interact(screen, id, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Text);
    input.widget_info(|| WidgetInfo::labeled(WidgetType::Other, ui.is_enabled(), "SSH terminal"));
    let mut action = Action::None;
    if ui.is_enabled() {
        ui.memory_mut(|m| {
            if !m.has_focus(id) {
                m.request_focus(id);
            }
            m.set_focus_lock_filter(
                id,
                EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                },
            );
        });
        if input.clicked() {
            term.select = None;
        }
        if input.dragged_by(PointerButton::Primary)
            && let Some((start, end)) =
                ui.input(|i| i.pointer.press_origin().zip(i.pointer.interact_pos()))
        {
            term.select = Some((term.index_at(start, origin), term.index_at(end, origin)));
        }
        if input.secondary_clicked()
            && let Some(p) = input.interact_pointer_pos()
        {
            action = Action::Menu(p);
        }
        if input.hovered() {
            let lines = ui.input(|i| {
                i.events
                    .iter()
                    .filter_map(|e| {
                        let Event::MouseWheel { unit, delta, .. } = e else {
                            return None;
                        };
                        Some(match unit {
                            MouseWheelUnit::Line => delta.y * 3.,
                            MouseWheelUnit::Point => delta.y / term.grid_metrics().0.y,
                            MouseWheelUnit::Page => delta.y * term.size.1 as f32,
                        })
                    })
                    .sum::<f32>()
            });
            if lines.abs() >= 0.5 {
                term.scroll(lines.round() as i32);
            }
        }
    }
    let p = ui.painter();
    paint_cells(
        &p.with_clip_rect(screen.intersect(ui.clip_rect())),
        origin,
        term,
        ui.is_enabled() && ui.input(|i| i.focused),
    );
    p.rect_filled(bar, 0, SURFACE);
    let live = t.stage == Stage::Live;
    let label = if live {
        "●  Connected"
    } else {
        "●  Disconnected"
    };
    let detail = if live {
        t.host.login()
    } else {
        t.detail.to_string()
    };
    let y = bar.center().y;
    left(
        p,
        bar.left() + 15.,
        y,
        label,
        13.,
        false,
        if live { ONLINE } else { WARNING },
    );
    let left = bar.left() + 29. + width(p, label, 13., false);
    let button = Button::new(if live { "Disconnect" } else { "Reconnect" }, Kind::Quiet);
    let bw = button.width(p);
    let mut right = bar.right() - 9. - bw;
    if button
        .show(
            ui,
            "disconnect",
            rect(right, y - ACTION_HEIGHT / 2., bw, ACTION_HEIGHT),
        )
        .clicked()
    {
        action = if live {
            Action::Close
        } else {
            Action::Reconnect
        };
    }
    right -= 14. + ICON_BUTTON_SIZE;
    if Button::icon(Glyph::Copy, "Copy selection (Ctrl+Shift+C)")
        .show(
            ui,
            "copy",
            rect(
                right,
                y - ICON_BUTTON_SIZE / 2.,
                ICON_BUTTON_SIZE,
                ICON_BUTTON_SIZE,
            ),
        )
        .clicked()
    {
        action = Action::Copy;
    }
    if bar.width() >= GRID_LABEL_THRESHOLD {
        let text = format!("{} × {}", term.size.0, term.size.1);
        right = p
            .text(
                pos2(right - 14., y),
                Align2::RIGHT_CENTER,
                text,
                mono_font(13., false, false),
                MUTED,
            )
            .left();
    }
    ellipsis(
        p,
        rect(left, bar.top(), right - left - 14., bar.height()),
        &detail,
        13.,
        false,
        SECONDARY,
        true,
    );
    action
}

fn paint_cells(p: &Painter, origin: Pos2, term: &Terminal, focused: bool) {
    p.rect_filled(p.clip_rect(), 0, BACKGROUND_COLOR);
    let (step, baseline) = term.grid_metrics();
    let mut glyphs = std::collections::HashMap::new();
    let (cols, rows) = term.size;
    for y in 0..rows {
        for x in 0..cols {
            let at = origin + vec2(step.x * x as f32, step.y * y as f32);
            let selected = term.selected(x, y);
            let Some(cell) = term.cell(y, x) else {
                if selected {
                    p.rect_filled(Rect::from_min_size(at, step), 0, SELECTION_COLOR);
                }
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }
            let mut fg = term_color(cell.fgcolor(), TEXT_COLOR);
            let mut bg = term_color(cell.bgcolor(), BACKGROUND_COLOR);
            if cell.inverse() {
                std::mem::swap(&mut fg, &mut bg);
            }
            if selected {
                bg = SELECTION_COLOR;
            }
            if cell.dim() {
                fg = mix(fg, bg, 0.5);
            }
            let w = if cell.is_wide() { step.x * 2. } else { step.x };
            if bg != BACKGROUND_COLOR {
                p.rect_filled(Rect::from_min_size(at, vec2(w, step.y)), 0, bg);
            }
            if cell.has_contents() && cell.contents() != " " {
                let key = (cell.contents(), cell.bold(), cell.italic());
                let (galley, offset) = glyphs.entry(key).or_insert_with(|| {
                    let galley = p.layout_no_wrap(
                        key.0.to_owned(),
                        mono_font(term.font, key.1, key.2),
                        TEXT_COLOR,
                    );
                    let ascent = galley
                        .rows
                        .first()
                        .and_then(|row| row.glyphs.first())
                        .map_or(baseline - 1., |g| g.pos.y);
                    (galley, vec2(0., baseline - ascent))
                });
                p.galley_with_override_text_color(at + *offset, galley.clone(), fg);
            }
            if cell.underline() {
                p.hline(
                    at.x..=at.x + w,
                    at.y + baseline + 2.,
                    Stroke::new(1.0_f32, fg),
                );
            }
        }
    }
    if let Some((x, y)) = term.cursor() {
        let cursor = Rect::from_min_size(origin + vec2(x as f32 * step.x, y as f32 * step.y), step);
        if focused {
            p.rect_filled(
                cursor.with_min_y(cursor.bottom() - FOCUSED_CURSOR_HEIGHT),
                0,
                CURSOR_COLOR,
            );
        } else {
            p.rect_stroke(
                cursor,
                0,
                Stroke::new(1.0_f32, CURSOR_COLOR),
                StrokeKind::Inside,
            );
        }
    }
}
