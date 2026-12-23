use super::*;
use eframe::egui::text::{CCursor, CCursorRange};
use std::hash::Hash;
pub fn font(px: f32, bold: bool) -> FontId {
    if bold {
        bold_font(px)
    } else {
        FontId::proportional(px)
    }
}
pub fn width(p: &Painter, label: &str, px: f32, bold: bool) -> f32 {
    p.layout_no_wrap(label.to_string(), font(px, bold), FOREGROUND)
        .size()
        .x
}
pub fn left(p: &Painter, x: f32, y: f32, label: &str, px: f32, bold: bool, ink: Color32) {
    p.text(pos2(x, y), Align2::LEFT_CENTER, label, font(px, bold), ink);
}
pub fn center(p: &Painter, at: Pos2, label: &str, px: f32, bold: bool, ink: Color32) {
    p.text(at, Align2::CENTER_CENTER, label, font(px, bold), ink);
}
pub fn ellipsis(
    p: &Painter,
    bounds: Rect,
    label: &str,
    px: f32,
    bold: bool,
    ink: Color32,
    middle: bool,
) {
    if bounds.width() <= 0. {
        return;
    }
    let mut fitted = label.to_string();
    if width(p, label, px, bold) > bounds.width() {
        let chars: Vec<char> = label.chars().collect();
        let shorten = |n: usize| {
            let tail = if middle { n / 2 } else { 0 };
            let mut s: String = chars[..n - tail].iter().collect();
            s.push('…');
            s.extend(&chars[chars.len() - tail..]);
            s
        };
        let (mut lo, mut hi) = (0, chars.len());
        while hi > lo + 1 {
            let n = (lo + hi) / 2;
            if width(p, &shorten(n), px, bold) <= bounds.width() {
                lo = n;
            } else {
                hi = n;
            }
        }
        fitted = shorten(lo);
    }
    left(
        &p.with_clip_rect(p.clip_rect().intersect(bounds)),
        bounds.left(),
        bounds.center().y,
        &fitted,
        px,
        bold,
        ink,
    );
}
pub fn wrap(p: &Painter, bounds: Rect, s: &str, px: f32, ink: Color32, centered: bool) -> f32 {
    let mut job =
        text::LayoutJob::simple(s.to_owned(), FontId::proportional(px), ink, bounds.width());
    if centered {
        job.halign = Align::Center;
    }
    let galley = p.layout_job(job);
    let at = pos2(
        if centered {
            bounds.center().x
        } else {
            bounds.left()
        },
        bounds.top(),
    );
    let h = galley.size().y;
    p.galley(at, galley, ink);
    h
}

pub fn hit(ui: &Ui, id: impl Hash, r: Rect, name: &str) -> Response {
    let resp = ui
        .interact(r, ui.make_persistent_id(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), name));
    resp
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
    Dialog,
    Accept,
    Danger,
    Cancel,
    Disabled,
}
pub fn button_width(p: &Painter, text: &str, icon: Option<Glyph>) -> f32 {
    if text.is_empty() {
        ICON_BUTTON_SIZE
    } else {
        width(p, text, 14., true).ceil() + 32. + if icon.is_some() { 23. } else { 0. }
    }
}
pub struct Button<'a> {
    label: &'a str,
    hint: &'a str,
    kind: Kind,
    symbol: Option<Glyph>,
    tint: Option<Color32>,
}
impl<'a> Button<'a> {
    pub fn new(label: &'a str, kind: Kind) -> Self {
        Self {
            label,
            hint: "",
            kind,
            symbol: None,
            tint: None,
        }
    }
    pub fn glyph(mut self, glyph: Glyph) -> Self {
        self.symbol = Some(glyph);
        self
    }
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }
    pub fn tint(mut self, ink: Color32) -> Self {
        self.tint = Some(ink);
        self
    }
    pub fn icon(symbol: Glyph, hint: &'a str) -> Self {
        Self::new("", Kind::Quiet).glyph(symbol).hint(hint)
    }
    pub fn width(&self, p: &Painter) -> f32 {
        button_width(p, self.label, self.symbol)
    }
    pub fn show(&self, ui: &Ui, id: impl Hash, r: Rect) -> Response {
        let disabled = self.kind == Kind::Disabled;
        #[cfg(test)]
        if self.label.is_empty() && !disabled && ui.is_enabled() && ui.is_rect_visible(r) {
            super::tests::record_icon(ui.ctx(), self.hint, r);
        }
        let resp = if disabled {
            ui.interact(r, ui.make_persistent_id(id), Sense::hover())
        } else {
            hit(
                ui,
                id,
                r,
                if self.label.is_empty() {
                    self.hint
                } else {
                    self.label
                },
            )
        };
        let p = ui.painter();
        let hovered = resp.hovered() && !disabled;
        let down = resp.is_pointer_button_down_on();
        let r = if down { r.shrink2(r.size() * 0.02) } else { r };
        let state = |normal, over| if hovered { color(over) } else { color(normal) };
        let (fill, mut line, ink) = match self.kind {
            Kind::Primary => (Color32::TRANSPARENT, PRIMARY_EDGE, Color32::WHITE),
            Kind::Normal => (
                if hovered { color(0x3c3736) } else { RAISED },
                color(0x49494e),
                FOREGROUND,
            ),
            Kind::Quiet => (
                if hovered {
                    color(0x3c3736)
                } else {
                    Color32::TRANSPARENT
                },
                Color32::TRANSPARENT,
                SECONDARY,
            ),
            Kind::Cancel => (
                if hovered {
                    color(0x303135)
                } else {
                    Color32::TRANSPARENT
                },
                Color32::TRANSPARENT,
                color(0xc3bebc),
            ),
            Kind::Dialog => (
                state(0x2d2e32, 0x39393e),
                state(0x47474c, 0x605b59),
                color(0xefecea),
            ),
            Kind::Accept => (
                if hovered { PRIMARY_HOVER } else { PRIMARY },
                PRIMARY_EDGE,
                Color32::WHITE,
            ),
            Kind::Danger => (state(0xa13850, 0xbc435f), color(0xdb5b73), Color32::WHITE),
            Kind::Disabled => (color(0x303034), color(0x393a3e), color(0x908c8b)),
        };
        if resp.has_focus() && !hovered {
            line = FOCUS;
        }
        let ink = self.tint.unwrap_or(ink);
        if self.kind == Kind::Primary {
            gradient(
                p,
                r,
                8.,
                if hovered { PRIMARY_HOVER } else { PRIMARY },
                state(0xa92219, 0xbc2a1b),
            );
        }
        panel(
            p,
            r,
            if matches!(self.kind, Kind::Primary | Kind::Normal | Kind::Quiet) {
                8
            } else {
                7
            },
            fill,
            line,
        );
        let mut at = r.center();
        if let Some(item) = self.symbol {
            let shift = if self.label.is_empty() {
                0.
            } else {
                (width(p, self.label, 14., true) + 7.) / 2.
            };
            glyph(p, item, at - vec2(shift, 0.), 18., ink);
            at.x += 12.5;
        }
        if !self.label.is_empty() {
            center(p, at - vec2(0., 1.), self.label, 14., true, ink);
        }
        if !self.hint.is_empty() {
            resp.on_hover_text(self.hint)
        } else {
            resp
        }
    }
}
pub fn checkbox(ui: &Ui, id: impl Hash, origin: Pos2, name: &str, value: &mut bool, enabled: bool) {
    let r = Rect::from_min_size(
        origin,
        vec2(30. + width(ui.painter(), name, 14., false), 20.),
    );
    let resp = if enabled {
        hit(ui, id, r, name)
    } else {
        ui.interact(r, ui.make_persistent_id(id), Sense::hover())
    };
    if enabled && resp.clicked() {
        *value = !*value;
    }
    let at = origin + vec2(9., 10.);
    let p = ui.painter();
    let ink = if enabled { color(0xd6d2d0) } else { MUTED };
    let line = if resp.hovered() || resp.has_focus() {
        FOCUS
    } else {
        color(0x746d6a)
    };
    panel(
        p,
        box_at(at, 18., 18.),
        4,
        if *value && enabled { PRIMARY } else { CANVAS },
        line,
    );
    if *value {
        glyph(
            p,
            Glyph::Check,
            at,
            15.,
            if enabled { Color32::WHITE } else { MUTED },
        )
    }
    left(p, origin.x + 27., at.y, name, 14., false, ink);
}

pub fn focus(ctx: &Context, id: Id, content: &str) {
    ctx.memory_mut(|m| m.request_focus(id));
    let mut state = TextEdit::load_state(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(0),
        CCursor::new(content.chars().count()),
    )));
    state.store(ctx, id);
}

pub fn edit(
    ui: &mut Ui,
    id: Id,
    r: Rect,
    value: &mut String,
    hint: &str,
    secret: bool,
    enabled: bool,
) -> Response {
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt(id)
            .max_rect(r)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.set_clip_rect(r.intersect(ui.clip_rect()));
    if !enabled {
        child.disable();
    }
    let editor = TextEdit::singleline(value)
        .id(id)
        .frame(false)
        .vertical_align(Align::Center)
        .font(FontId::proportional(INTERFACE_FONT))
        .text_color(FOREGROUND)
        .min_size(r.size())
        .desired_width(r.width())
        .margin(Margin::ZERO)
        .hint_text(RichText::new(hint).color(MUTED).size(INTERFACE_FONT))
        .password(secret)
        .clip_text(true)
        .char_limit(if secret { CREDENTIAL_LIMIT + 1 } else { 4096 });
    let mut out = editor.show(&mut child);
    if secret {
        out.state.clear_undoer();
        out.state.store(ui.ctx(), id);
    }
    out.response
}
pub fn field(
    ui: &mut Ui,
    id: Id,
    r: Rect,
    value: &mut String,
    hint: &str,
    secret: bool,
    enabled: bool,
) -> Response {
    let focused = ui.memory(|m| m.has_focus(id));
    panel(
        ui.painter(),
        r,
        7,
        CANVAS,
        if focused { FOCUS } else { color(0x434348) },
    );
    let clear = focused && !value.is_empty() && !secret;
    let input = Rect::from_min_max(
        r.min + vec2(12., 2.),
        r.max - vec2(if clear { 31. } else { 10. }, 2.),
    );
    let mut resp = edit(ui, id, input, value, hint, secret, enabled);
    if clear
        && Button::icon(Glyph::Close, "Clear")
            .show(
                ui,
                id.with("clear"),
                box_at(r.right_center() - vec2(16., 0.), 24., 24.),
            )
            .clicked()
    {
        value.clear();
        resp.request_focus();
        resp.mark_changed();
    }
    resp
}
pub fn selectable(ui: &mut Ui, r: Rect, text: &str, ink: Color32, font: FontId) {
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    );
    child.set_clip_rect(ui.clip_rect().intersect(r));
    child.add(
        Label::new(RichText::new(text).font(font).color(ink))
            .selectable(true)
            .wrap(),
    );
}
