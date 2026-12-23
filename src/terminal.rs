//! Cell-based terminal. Remote text can change cells but cannot set the window
//! title, access the clipboard, or launch anything on the local machine.
use crate::{
    config::*,
    host::{Result, safe},
    ssh::Grid,
};
use ab_glyph::{Font, FontArc};
use eframe::egui::{Color32, Key, Modifiers, Pos2, Vec2, vec2};
use std::{cell::OnceCell, collections::VecDeque, num::NonZeroU16, sync::OnceLock};
use vt100::{Cell, Color, Parser, Screen};

fn nz(value: u16) -> NonZeroU16 {
    NonZeroU16::new(value).unwrap()
}

struct Row {
    width: u16,
    encoded: String,
    decoded: OnceCell<Screen>,
}
impl Row {
    fn cell(&self, col: u16) -> Option<&Cell> {
        if col >= self.width {
            return None;
        }
        self.decoded
            .get_or_init(|| {
                let mut parser = Parser::new(nz(1), nz(self.width), 0);
                parser.process(self.encoded.as_bytes());
                parser.screen().clone()
            })
            .cell(0, col)
    }
}
#[derive(Default)]
struct Hooks {
    width: u16,
    history: VecDeque<Row>,
    count: usize,
    offset: usize,
    replies: Vec<u8>,
}
impl Hooks {
    fn clear(&mut self) {
        self.history.clear();
        self.count = 0;
        self.offset = 0;
    }
}
impl vt100::Callbacks for Hooks {
    fn on_scroll(&mut self, contents: vt100::capture::RowContents<'_>, alternate: bool) {
        if alternate || self.width == 0 {
            return;
        }
        let mut encoded = String::new();
        let _ = contents.write_formatted_basic(&mut encoded, &mut Default::default());
        self.history.push_back(Row {
            width: self.width,
            encoded,
            decoded: OnceCell::new(),
        });
        self.count += self.width as usize;
        if self.offset > 0 {
            self.offset += 1
        }
        while self.history.len() > HISTORY_LINE_LIMIT || self.count > HISTORY_CELL_LIMIT {
            self.count -= self.history.pop_front().unwrap().width as usize;
        }
        self.offset = self.offset.min(self.history.len());
    }
    fn unhandled_csi(
        &mut self,
        screen: &mut Screen,
        first: Option<u8>,
        _: Option<u8>,
        args: &[&[u16]],
        code: char,
    ) {
        if self.replies.len() > WRITE_BATCH {
            return;
        }
        let n = args
            .first()
            .and_then(|v| v.first())
            .copied()
            .unwrap_or_default();
        match (first, n, code) {
            (None, 5, 'n') => self.replies.extend_from_slice(b"\x1b[0n"),
            (None | Some(b'?'), 6, 'n') => {
                let (y, x) = screen.cursor_position();
                let kind = if first.is_some() { "?" } else { "" };
                self.replies
                    .extend_from_slice(format!("\x1b[{kind}{};{}R", y + 1, x + 1).as_bytes());
            }
            (None, 0, 'c') => self.replies.extend_from_slice(b"\x1b[?1;2c"),
            (Some(b'>'), 0, 'c') => self.replies.extend_from_slice(b"\x1b[>0;100;0c"),
            _ => {}
        }
    }
}

pub struct Terminal {
    parser: Parser<Hooks>,
    pub font: f32,
    pub size: Grid,
    pub select: Option<(usize, usize)>,
    clear_tail: u32,
}
impl Default for Terminal {
    fn default() -> Self {
        let size = (INITIAL_COLUMNS as u16, INITIAL_ROWS as u16);
        Self {
            parser: Parser::new_with_callbacks(
                nz(size.1),
                nz(size.0),
                0,
                Hooks {
                    width: size.0,
                    ..Default::default()
                },
            ),
            font: INITIAL_FONT_SIZE,
            size,
            select: None,
            clear_tail: 0,
        }
    }
}
// Use the hinted device advance for a monospaced M. The unhinted
// outline width can be a fraction of a pixel wider on Windows.
#[cfg(windows)]
fn windows_metrics(px: usize) -> Option<(Vec2, f32)> {
    use windows_sys::Win32::{Foundation::SIZE, Graphics::Gdi::*};
    static CACHE: [OnceLock<Option<(Vec2, f32)>>; MAXIMUM_FONT_SIZE as usize + 1] =
        [const { OnceLock::new() }; MAXIMUM_FONT_SIZE as usize + 1];
    *CACHE.get(px)?.get_or_init(|| {
        let face: Vec<u16> = TERMINAL_FONT.encode_utf16().chain([0]).collect();
        let mut size = SIZE::default();
        let mut tm = TEXTMETRICW::default();
        // SAFETY: the name is NUL-terminated, output pointers are writable,
        // and the temporary font is deselected before releasing both handles.
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let font = CreateFontW(
                -(px as i32),
                0,
                0,
                0,
                FW_NORMAL as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                OUT_DEFAULT_PRECIS.into(),
                CLIP_DEFAULT_PRECIS.into(),
                CLEARTYPE_QUALITY.into(),
                (FIXED_PITCH | FF_MODERN).into(),
                face.as_ptr(),
            );
            if font.is_null() {
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, font);
            let ok = !old.is_null()
                && GetTextExtentPoint32W(dc, &(b'M' as u16), 1, &mut size) != 0
                && GetTextMetricsW(dc, &mut tm) != 0;
            if !old.is_null() {
                SelectObject(dc, old);
            }
            DeleteDC(dc);
            DeleteObject(font);
            if !ok || size.cx < 1 || tm.tmHeight < 1 {
                return None;
            }
            Some((
                vec2(size.cx as f32, tm.tmHeight as f32 + 3.),
                tm.tmAscent as f32 + 1.,
            ))
        }
    })
}

impl Terminal {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<u8> {
        let alternate = self.parser.screen().alternate_screen();
        let mut start = 0;
        // The parser's internal scrollback is disabled. Observe history-clear
        // and full-reset sequences even when split across SSH packets.
        for (index, b) in bytes.iter().enumerate() {
            self.clear_tail = (self.clear_tail << 8) | (*b as u32);
            if self.clear_tail == u32::from_be_bytes(*b"\x1b[3J")
                || self.clear_tail & 0xffff == 0x1b63
            {
                self.parser.process(&bytes[start..=index]);
                start = index + 1;
                self.parser.callbacks_mut().clear();
                self.select = None;
            }
        }
        self.parser.process(&bytes[start..]);
        if self.parser.screen().alternate_screen() != alternate {
            self.bottom();
        }
        std::mem::take(&mut self.parser.callbacks_mut().replies)
    }
    pub fn cell(&self, row: u16, col: u16) -> Option<&Cell> {
        let h = self.parser.callbacks();
        let row = row as usize;
        if row < h.offset {
            h.history.get(h.history.len() - h.offset + row)?.cell(col)
        } else {
            self.parser.screen().cell((row - h.offset) as u16, col)
        }
    }
    pub fn cursor(&self) -> Option<(u16, u16)> {
        let screen = self.parser.screen();
        let (row, col) = screen.cursor_position();
        if self.parser.callbacks().offset == 0
            && !screen.hide_cursor()
            && col < self.size.0
            && row < self.size.1
        {
            Some((col, row))
        } else {
            None
        }
    }
    pub fn grid_metrics(&self) -> (Vec2, f32) {
        #[cfg(windows)]
        if let Some(hinted) = windows_metrics(self.font as usize) {
            return hinted;
        }
        static FACE: OnceLock<Option<FontArc>> = OnceLock::new();
        let face = FACE.get_or_init(|| {
            let path =
                std::path::PathBuf::from(std::env::var_os("WINDIR")?).join("Fonts/consola.ttf");
            FontArc::try_from_vec(std::fs::read(path).ok()?).ok()
        });
        if let Some(face) = face {
            let ratio = self.font / face.units_per_em().unwrap_or(2048.);
            let width = (face.h_advance_unscaled(face.glyph_id('M')) * ratio).ceil();
            let height = ((face.height_unscaled() + face.line_gap_unscaled()) * ratio).ceil() + 3.;
            let baseline = (face.ascent_unscaled() * ratio).ceil() + 1.;
            (vec2(width.max(1.), height.max(1.)), baseline)
        } else {
            (
                vec2((self.font * 0.6).ceil(), (self.font * 1.2).ceil() + 3.),
                self.font + 1.,
            )
        }
    }
    pub fn viewport(&mut self, space: Vec2) -> bool {
        let inner = space - Vec2::splat(GRID_MARGIN * 2.);
        if inner.x <= 0. || inner.y <= 0. {
            return false;
        }
        let (cell, _) = self.grid_metrics();
        self.resize(((inner.x / cell.x) as u16, (inner.y / cell.y) as u16))
    }
    fn resize(&mut self, size: Grid) -> bool {
        let (cols, rows) = (size.0.clamp(2, 500), size.1.clamp(2, 300));
        if self.size == (cols, rows) {
            return false;
        }
        self.bottom();
        self.parser.set_size(nz(rows), nz(cols));
        self.parser.callbacks_mut().width = cols;
        self.size = (cols, rows);
        true
    }
    pub fn zoom(&mut self, delta: i32) {
        self.font = if delta == 0 {
            INITIAL_FONT_SIZE
        } else {
            (self.font + ZOOM_INCREMENT * delta as f32).clamp(MINIMUM_FONT_SIZE, MAXIMUM_FONT_SIZE)
        };
    }
    pub fn scroll(&mut self, rows: i32) {
        if self.parser.screen().alternate_screen() {
            return;
        }
        let h = self.parser.callbacks_mut();
        h.offset = (h.offset as i32 + rows).clamp(0, h.history.len() as i32) as usize;
        self.select = None;
    }
    pub fn bottom(&mut self) {
        self.parser.callbacks_mut().offset = 0;
        self.select = None;
    }
    pub fn index_at(&self, point: Pos2, origin: Pos2) -> usize {
        let v = point - origin;
        let (cell, _) = self.grid_metrics();
        let y = ((v.y / cell.y) as u16).min(self.size.1 - 1);
        let mut x = ((v.x / cell.x) as u16).min(self.size.0 - 1);
        if x > 0 && self.cell(y, x).is_some_and(Cell::is_wide_continuation) {
            x -= 1
        }
        y as usize * self.size.0 as usize + x as usize
    }
    pub fn selected(&self, x: u16, y: u16) -> bool {
        let idx = y as usize * self.size.0 as usize + x as usize;
        self.select
            .is_some_and(|(a, b)| (a.min(b)..=a.max(b)).contains(&idx))
    }
    pub fn selection(&self) -> String {
        let Some((a, b)) = self.select else {
            return String::new();
        };
        let (first, last) = (a.min(b), a.max(b));
        let cols = self.size.0 as usize;
        let mut result = String::new();
        for row in first / cols..=last / cols {
            if row != first / cols {
                result.push('\n')
            }
            let mut line = String::new();
            for idx in first.max(row * cols)..=last.min((row + 1) * cols - 1) {
                match self.cell(row as u16, (idx % cols) as u16) {
                    Some(c) if c.is_wide_continuation() => {}
                    Some(c) if c.has_contents() => line.push_str(c.contents()),
                    _ => line.push(' '),
                }
            }
            result.push_str(line.trim_end_matches(' '));
        }
        result
    }
    pub fn paste(&mut self, text: &str) -> Vec<u8> {
        self.bottom();
        let text = text.replace('\n', "\r");
        if self.parser.screen().bracketed_paste() {
            format!("\x1b[200~{text}\x1b[201~").into_bytes()
        } else {
            text.into_bytes()
        }
    }
    pub fn key(&mut self, key: Key, mods: Modifiers) -> Vec<u8> {
        if mods.shift
            && matches!(key, Key::PageUp | Key::PageDown)
            && !self.parser.screen().alternate_screen()
        {
            self.scroll((self.size.1 as i32 - 1) * if key == Key::PageUp { 1 } else { -1 });
            return vec![];
        }
        let bytes = encode(key, mods, self.parser.screen().application_cursor());
        if !bytes.is_empty() {
            self.bottom();
        }
        bytes
    }
}

pub fn clean_paste(text: &str) -> Result<String> {
    if text.len() > PASTE_LIMIT {
        return Err("Paste is limited to 64 KiB.");
    }
    let value = text.replace("\r\n", "\n").replace('\r', "\n");
    if !value.chars().all(|c| matches!(c, '\n' | '\t') || safe(c)) {
        return Err("Paste blocked because it contains hidden controls or invalid Unicode.");
    }
    Ok(value)
}
fn encode(key: Key, m: Modifiers, application: bool) -> Vec<u8> {
    use Key::*;
    let modifier = 1 + u8::from(m.shift) + 2 * u8::from(m.alt) + 4 * u8::from(m.ctrl);
    let esc = if m.alt { "\x1b" } else { "" };
    let letter = match key {
        ArrowUp => "A",
        ArrowDown => "B",
        ArrowRight => "C",
        ArrowLeft => "D",
        Home => "H",
        End => "F",
        F1 => "P",
        F2 => "Q",
        F3 => "R",
        F4 => "S",
        _ => "",
    };
    if !letter.is_empty() {
        if modifier != 1 {
            return format!("\x1b[1;{modifier}{letter}").into_bytes();
        }
        let prefix = if application || matches!(key, F1 | F2 | F3 | F4) {
            "O"
        } else {
            "["
        };
        return format!("\x1b{prefix}{letter}").into_bytes();
    }
    let code = match key {
        Insert => 2,
        Delete => 3,
        PageUp => 5,
        PageDown => 6,
        F5 => 15,
        F6 => 17,
        F7 => 18,
        F8 => 19,
        F9 => 20,
        F10 => 21,
        F11 => 23,
        F12 => 24,
        F13 => 25,
        F14 => 26,
        F15 => 28,
        F16 => 29,
        F17 => 31,
        F18 => 32,
        F19 => 33,
        F20 => 34,
        _ => 0,
    };
    if code != 0 {
        return if modifier == 1 {
            format!("\x1b[{code}~")
        } else {
            format!("\x1b[{code};{modifier}~")
        }
        .into_bytes();
    }
    let plain = match key {
        Enter => "\r",
        Tab if m.shift => "\x1b[Z",
        Tab => "\t",
        Escape => "\x1b",
        Backspace if m.ctrl => "\x08",
        Backspace => "\x7f",
        _ => "",
    };
    if !plain.is_empty() {
        return format!("{esc}{plain}").into_bytes();
    }
    if m.ctrl && !m.alt {
        if (A..=Z).contains(&key) {
            return vec![key as u8 - A as u8 + 1];
        }
        return match key {
            Space | Num2 => vec![0],
            OpenBracket => vec![27],
            Backslash => vec![28],
            CloseBracket => vec![29],
            Num6 => vec![30],
            Minus => vec![31],
            _ => vec![],
        };
    }
    Vec::new()
}

pub fn term_color(value: Color, default: Color32) -> Color32 {
    match value {
        Color::Default => default,
        Color::Rgb(r, g, b) => Color32::from_rgb(r, g, b),
        Color::Idx(n @ 0..=15) => {
            const PALETTE: [u32; 16] = [
                0x000000, 0xe00000, 0x00e000, 0xe0e000, 0x0000e0, 0xe000e0, 0x00e0e0, 0xe0e0e0,
                0x808080, 0xff4040, 0x40ff40, 0xffff40, 0x4040ff, 0xff40ff, 0x40ffff, 0xffffff,
            ];
            crate::art::color(PALETTE[n as usize])
        }
        Color::Idx(n @ 16..=231) => {
            let v = n - 16;
            let q = |a: u8| a * 51;
            Color32::from_rgb(q(v / 36), q(v / 6 % 6), q(v % 6))
        }
        Color::Idx(n) => Color32::from_gray(((n - 232) as u16 * 255 / 23) as u8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_colors_and_reports() {
        let mut t = Terminal::default();
        t.feed(b"\x1b[38;2;31;142;214;48;5;196mA\xe7\x95");
        t.feed(b"\x8ca\xcc\x81");
        let a = t.cell(0, 0).unwrap();
        assert_eq!(a.fgcolor(), Color::Rgb(31, 142, 214));
        assert_eq!(term_color(a.bgcolor(), CANVAS), Color32::RED);
        assert!(t.cell(0, 1).unwrap().is_wide());
        assert!(t.cell(0, 2).unwrap().is_wide_continuation());
        t.select = Some((3, 0));
        assert_eq!(t.selection(), "A界a\u{301}");
        assert_eq!(t.feed(b"\x1b[5;10H!\x1b[6n"), b"\x1b[5;11R");
        assert_eq!(t.cursor(), Some((10, 4)));
        assert!(
            t.feed(b"\x1b]52;c;dGVzdA==\x07\x1b]52;c;?\x07\x1b]0;remote\x07")
                .is_empty()
        );
    }
    #[test]
    fn paste_and_keyboard() {
        let mut t = Terminal::default();
        let value = clean_paste("one\r\ntwo\r").unwrap();
        assert_eq!(value, "one\ntwo\n");
        assert_eq!(t.paste(&value), b"one\rtwo\r");
        t.feed(b"\x1b[?2004h");
        assert_eq!(t.paste(&value), b"\x1b[200~one\rtwo\r\x1b[201~");
        for bad in ["\x1b[A", "word\u{202e}", "\u{e0001}", "\u{2028}", "\x7f"] {
            assert!(clean_paste(bad).is_err());
        }
        assert!(clean_paste(&"é".repeat(32769)).is_err());
        assert!(clean_paste(&"a".repeat(65536)).is_ok());
        assert_eq!(t.key(Key::C, Modifiers::CTRL), b"\x03");
        assert_eq!(t.key(Key::W, Modifiers::CTRL), b"\x17");
        assert_eq!(t.key(Key::Enter, Modifiers::NONE), b"\r");
        assert_eq!(t.key(Key::ArrowUp, Modifiers::NONE), b"\x1b[A");
        t.feed(b"\x1b[?1h");
        assert_eq!(t.key(Key::ArrowUp, Modifiers::NONE), b"\x1bOA");
    }
    #[test]
    fn alternate_and_scrollback() {
        let mut t = Terminal::default();
        t.resize((10, 2));
        t.feed(b"one\r\ntwo\r\nthree");
        t.scroll(1);
        t.select = Some((0, 19));
        assert_eq!(t.selection(), "one\ntwo");
        t.feed(b"\x1b[?1049h\x1b[Heditor");
        t.scroll(2);
        t.select = Some((0, 9));
        assert_eq!(t.selection(), "editor");
        t.feed(b"\x1b[?1049l");
        t.select = Some((0, 19));
        assert_eq!(t.selection(), "two\nthree");
        t.scroll(1);
        t.select = Some((0, 9));
        assert_eq!(t.selection(), "one");
        t.feed(b"\x1b[3");
        t.feed(b"J");
        assert!(t.parser.callbacks().history.is_empty());
    }
    #[test]
    fn history_and_zoom_limits() {
        let mut t = Terminal::default();
        t.resize((100, 5));
        t.feed(&b"test\r\n".repeat(4200));
        assert_eq!(t.parser.callbacks().history.len(), 3000);
        t.resize((20, 5));
        t.feed(&b"test\r\n".repeat(4200));
        assert_eq!(t.parser.callbacks().history.len(), 4000);
        t.zoom(-100);
        assert_eq!(t.font, 9.);
        t.zoom(100);
        assert_eq!(t.font, 36.);
        t.zoom(0);
        t.viewport(vec2(100000., 100000.));
        assert_eq!(t.size, (500, 300));
        t.viewport(vec2(27., 27.));
        assert_eq!(t.size, (2, 2));
    }
}
