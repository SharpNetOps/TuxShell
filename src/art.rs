use eframe::egui::*;

pub fn icon() -> IconData {
    let rgba = image::load_from_memory_with_format(
        include_bytes!("../assets/TuxShell.ico"),
        image::ImageFormat::Ico,
    )
    .expect("TuxShell icon")
    .into_rgba8();
    IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    }
}

use crate::config::*;
use std::f32::consts::{PI, TAU};

pub const fn color(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}
pub const MUTED: Color32 = color(0xa39f9d);
pub const SECONDARY: Color32 = color(0xbdb9b6);
pub const RAISED: Color32 = color(0x2b2c30);
pub const ACCENT: Color32 = color(0xff9980);
pub const ONLINE: Color32 = color(0x77dcba);
pub const WARNING: Color32 = color(0xffc078);
pub const STAR: Color32 = color(0xedc16e);

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn box_at(center: Pos2, w: f32, h: f32) -> Rect {
    Rect::from_center_size(center, vec2(w, h))
}
pub fn panel(p: &Painter, r: Rect, radius: u8, fill: Color32, line: Color32) {
    p.rect(
        r,
        radius,
        fill,
        Stroke::new(1.0_f32, line),
        StrokeKind::Inside,
    );
}
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0., 1.);
    let c = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(
        c(a.r(), b.r()),
        c(a.g(), b.g()),
        c(a.b(), b.b()),
        c(a.a(), b.a()),
    )
}
pub fn tween(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}
pub fn fade(t: f32) -> f32 {
    0.5 - 0.5 * (PI * t.clamp(0., 1.)).cos()
}

pub fn gradient(p: &Painter, r: Rect, rad: f32, a: Color32, b: Color32) {
    let mut m = Mesh::default();
    let radius = rad.min(r.width() * 0.5).min(r.height() * 0.5);
    let inner = r.shrink(radius);
    m.colored_vertex(r.center(), mix(a, b, 0.5));
    let corners = [
        inner.right_bottom(),
        inner.left_bottom(),
        inner.left_top(),
        inner.right_top(),
    ];
    for (i, c) in corners.into_iter().enumerate() {
        for j in 0..=8 {
            let at = c + Vec2::angled((i as f32 + j as f32 / 8.) * TAU / 4.) * radius;
            m.colored_vertex(at, mix(a, b, (at.x - r.left()) / r.width()));
        }
    }
    for i in 1..=36 {
        m.add_triangle(0, i, i % 36 + 1);
    }
    p.add(m);
}
fn glow(p: &Painter, c: Pos2, radii: Vec2, shades: [Color32; 3]) {
    let mut m = Mesh::default();
    m.colored_vertex(c, shades[0]);
    for (dist, shade) in [(0.52, shades[1]), (1., shades[2])] {
        for i in 0..80 {
            let v = Vec2::angled(i as f32 * TAU / 80.);
            m.colored_vertex(c + vec2(radii.x * v.x, radii.y * v.y) * dist, shade);
        }
    }
    for i in 1..=80 {
        let j = i % 80 + 1;
        m.add_triangle(0, i, j);
        m.add_triangle(i, i + 80, j + 80);
        m.add_triangle(i, j + 80, j);
    }
    p.add(m);
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Hosts,
    Terminal,
    Shield,
    Alert,
    Star,
    FilledStar,
    Search,
    Lock,
    Plus,
    Panel,
    Pause,
    Play,
    More,
    Close,
    Copy,
    Device,
    Down,
    Check,
}

pub fn glyph(p: &Painter, item: Glyph, c: Pos2, size: f32, ink: Color32) {
    let scale = size / 24.;
    let pt = |x: f32, y: f32| c + vec2(x - 12., y - 12.) * scale;
    let width = (1.68 * scale).max(0.85);
    let stroke = Stroke::new(width, ink);
    let line = |pts: &[(f32, f32)]| {
        let points: Vec<_> = pts.iter().map(|&(x, y)| pt(x, y)).collect();
        p.add(Shape::line(points, stroke));
    };
    let rounded = |x: f32, y: f32, w: f32, h: f32, r: f32| {
        p.rect_stroke(
            Rect::from_min_size(pt(x, y), vec2(w, h) * scale),
            (r * scale).round() as u8,
            stroke,
            StrokeKind::Middle,
        );
    };
    use Glyph::*;
    match item {
        Hosts => {
            for y in [4., 14.] {
                rounded(3., y, 18., 6.5, 1.8);
                p.circle_filled(pt(6.6, y + 3.25), width * 0.55, ink);
                line(&[(14.5, y + 3.25), (17.5, y + 3.25)]);
            }
        }
        Terminal => {
            rounded(2.5, 4., 19., 16., 3.);
            line(&[(6.5, 9.), (9.7, 12.), (6.5, 15.)]);
            line(&[(13., 15.), (17., 15.)]);
        }
        Shield | Alert => {
            let mut curve = vec![pt(12., 2.5), pt(20., 6.), pt(20., 11.)];
            for sign in [1., -1.] {
                for j in 0..=10 {
                    let t = if sign > 0. {
                        j as f32 / 10.
                    } else {
                        1. - j as f32 / 10.
                    };
                    let a = 1. - t;
                    let x = 8. * a.powi(3) + 24. * a * a * t + 14.1 * a * t * t;
                    let y = 11. * a.powi(3) + 48. * a * a * t + 58.5 * a * t * t + 21.5 * t.powi(3);
                    let pos = pt(12. + sign * x, y);
                    if curve.last() != Some(&pos) {
                        curve.push(pos)
                    }
                }
            }
            curve.push(pt(4., 6.));
            p.add(Shape::closed_line(curve, stroke));
            if item == Alert {
                line(&[(12., 8.), (12., 12.)]);
                p.circle_filled(pt(12., 15.), width * 0.55, ink);
            } else {
                line(&[(8.5, 11.6), (11., 14.), (15.8, 9.)]);
            }
        }
        Star | FilledStar => {
            let points: Vec<_> = [
                (12., 2.5),
                (15., 8.6),
                (21.5, 9.5),
                (16.8, 14.2),
                (17.9, 21.),
                (12., 17.8),
                (6.1, 21.),
                (7.2, 14.2),
                (2.5, 9.5),
                (9., 8.6),
            ]
            .map(|(x, y)| pt(x, y))
            .to_vec();
            if item == FilledStar {
                let mut m = Mesh::default();
                m.colored_vertex(c, ink);
                for &v in &points {
                    m.colored_vertex(v, ink)
                }
                for i in 1..=10 {
                    m.add_triangle(0, i, i % 10 + 1)
                }
                p.add(m);
            }
            p.add(Shape::closed_line(points, stroke));
        }
        Search => {
            p.circle_stroke(pt(10.4, 10.4), 6.7 * scale, stroke);
            line(&[(15., 15.), (21., 21.)]);
        }
        Lock => {
            rounded(5., 10., 14., 11., 2.);
            p.add(Shape::line(
                (0..=12)
                    .map(|j| {
                        let a = PI * j as f32 / 12.;
                        pt(12. + 4. * a.cos(), 10. - 6. * a.sin())
                    })
                    .collect(),
                stroke,
            ));
            line(&[(12., 14.), (12., 17.)]);
        }
        Plus => {
            line(&[(5., 12.), (19., 12.)]);
            line(&[(12., 5.), (12., 19.)]);
        }
        Panel => {
            rounded(2.7, 4., 18.6, 16., 2.);
            line(&[(9., 4.), (9., 20.)]);
        }
        Pause | Play => {
            p.circle_stroke(c, 9. * scale, stroke);
            if item == Pause {
                line(&[(10., 9.), (10., 15.)]);
                line(&[(14., 9.), (14., 15.)]);
            } else {
                p.add(Shape::convex_polygon(
                    vec![pt(10., 7.8), pt(16.5, 12.), pt(10., 16.2)],
                    ink,
                    Stroke::NONE,
                ));
            }
        }
        More => {
            for x in [5., 12., 19.] {
                p.circle_filled(pt(x, 12.), 1.65 * scale, ink);
            }
        }
        Close => {
            line(&[(6., 6.), (18., 18.)]);
            line(&[(6., 18.), (18., 6.)]);
        }
        Copy => {
            rounded(8., 8., 13., 13., 2.);
            line(&[(15., 5.), (15., 3.), (3., 3.), (3., 15.), (5., 15.)]);
        }
        Device => {
            rounded(3., 4., 18., 13., 2.);
            line(&[(12., 17.), (12., 21.)]);
            line(&[(8., 21.), (16., 21.)]);
        }
        Down => line(&[(6., 9.), (12., 15.), (18., 9.)]),
        Check => line(&[(4., 12.), (10., 18.), (20., 6.)]),
    }
}

fn track(p: &Painter, points: &[Pos2], width: f32, shade: impl Fn(Pos2) -> Color32) {
    // A continuous strip with colors evaluated in diagram coordinates.
    for pair in points.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let n = ((a.distance(b) / 12.).ceil() as i32).max(1);
        for i in 0..n {
            let pt = |i: f32| a.lerp(b, i / n as f32);
            let col = shade(pt(i as f32 + 0.5));
            let (mut from, mut to) = (pt(i as f32), pt((i + 1) as f32));
            let unit = (to - from).normalized();
            if i > 0 {
                from -= unit * 0.45
            }
            if i + 1 < n {
                to += unit * 0.45
            }
            p.line_segment([from, to], Stroke::new(width, col));
        }
    }
}
pub fn illustration(p: &Painter, bounds: Rect, phase: f32) {
    let c = bounds.center();
    let s = bounds.width() / ILLUSTRATION_WIDTH;
    let pt = |x: f32, y: f32| c + vec2(x - 320., y - 85.) * s;
    glow(
        p,
        c,
        vec2(270., 86.4) * s,
        [
            color(0xff4e28).gamma_multiply(0.29),
            color(0xd5381f).gamma_multiply(0.098),
            Color32::TRANSPARENT,
        ],
    );
    for x in (16..640i32).step_by(16) {
        for y in (5..170i32).step_by(16) {
            let a = 9 + (320 - (x - 320).abs()) * (85 - (y - 85).abs()) / 330;
            p.circle_filled(
                pt(x as f32, y as f32),
                0.85 * s,
                Color32::from_rgba_unmultiplied(255, 142, 106, a as u8),
            );
        }
    }
    let tracks: &[&[(f32, f32)]] = &[
        &[(55., 40.), (134., 40.), (159., 65.), (270., 65.)],
        &[(89., 126.), (168., 126.), (190., 104.), (270., 104.)],
        &[(26., 85.), (217., 85.), (228., 74.), (270., 74.)],
        &[(177., 24.), (202., 24.), (232., 54.), (270., 54.)],
        &[(213., 144.), (243., 114.), (270., 114.)],
    ];
    for sign in [1., -1.] {
        let point = |x: f32, y: f32| pt(320. + sign * (x - 320.), y);
        let shade = |v: Pos2| {
            let f = ((288. - (v.x - c.x).abs() / s) / 238.).clamp(0., 1.);
            let mid = color(0xf36745).gamma_multiply(0.51);
            if f < 0.55 {
                mix(color(0xffa14f).gamma_multiply(0.118), mid, f / 0.55)
            } else {
                mix(
                    mid,
                    color(0xff5636).gamma_multiply(0.765),
                    (f - 0.55) / 0.45,
                )
            }
        };
        for pts in tracks {
            let points: Vec<_> = pts.iter().map(|&(x, y)| point(x, y)).collect();
            track(p, &points, 1.15 * s, shade);
            p.circle(
                points[0],
                3.2 * s,
                color(0x45241f),
                Stroke::new(1.15 * s, shade(points[0])),
            );
        }
        for (x, y) in [(134., 40.), (108., 85.), (168., 126.)] {
            p.circle(
                point(x, y),
                2.8 * s,
                color(0x45241f),
                Stroke::new(1.3 * s, color(0xff8b64).gamma_multiply(0.55)),
            );
        }
        let clock = (phase + if sign == 1. { 0.13 } else { 0.58 }) % 1.;
        for (t, tint, top) in [
            (clock, color(0xffa082), true),
            ((clock + 0.46) % 1., color(0xffc27f), false),
        ] {
            let x = if top { 55. + 215. * t } else { 270. - 181. * t };
            let y = if top {
                40. + (x - 134.).clamp(0., 25.)
            } else {
                126. - (x - 168.).clamp(0., 22.)
            };
            let alpha = 1f32.min(9. * t).min(9. * (1. - t));
            for (r, opacity) in [(9., 0.1), (4.5, 0.28), (2., 1.)] {
                p.circle_filled(point(x, y), r * s, tint.gamma_multiply(alpha * opacity));
            }
        }
    }
    let border = Rect::from_min_size(pt(253.5, 34.5), vec2(132., 103.) * s);
    let inner = border.shrink(21. * s);
    let mut ring = vec![];
    for (i, origin) in [
        inner.right_bottom(),
        inner.left_bottom(),
        inner.left_top(),
        inner.right_top(),
    ]
    .iter()
    .enumerate()
    {
        for j in 0..=12 {
            ring.push(*origin + Vec2::angled((i as f32 + j as f32 / 12.) * PI / 2.) * 21. * s)
        }
    }
    ring.push(ring[0]);
    p.extend(Shape::dashed_line(
        &ring,
        Stroke::new(s, color(0xc36950).gamma_multiply(0.22)),
        4. * s,
        2. * s,
    ));
    for top in [49., 88.] {
        let r = Rect::from_min_size(pt(270., top), vec2(100., 31.) * s);
        gradient(p, r, s * 8., color(0x8b382b), color(0x42231e));
        p.rect_stroke(
            r,
            (8. * s).round() as u8,
            Stroke::new(1.4 * s, color(0xf6775d)),
            StrokeKind::Middle,
        );
        p.circle_filled(pt(285.5, top + 15.5), 3.3 * s, color(0x79e9ce));
        for (x, y, w, h) in [
            (297., 14., 27., 3.),
            (341., 11., 2., 9.),
            (348., 11., 2., 9.),
            (355., 11., 2., 9.),
        ] {
            p.rect_filled(
                Rect::from_min_size(pt(x, top + y), vec2(w, h) * s),
                2,
                color(0xff9b77),
            );
        }
    }
    p.circle(
        pt(364., 114.),
        21. * s,
        color(0xc43923),
        Stroke::new(4. * s, color(0x5b2b23)),
    );
    glyph(p, Glyph::Shield, pt(364., 114.), 26. * s, Color32::WHITE);
}

pub fn logo(p: &Painter, texture: TextureId, c: Pos2, size: f32) {
    p.image(
        texture,
        box_at(c, size, size),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
}

pub fn intro(p: &Painter, r: Rect, texture: TextureId, t: f32) {
    let scale = 1.15f32.min(r.width() / 960.).min(r.height() / 560.);
    let c = r.center() - vec2(0., 63. * scale);
    let point = |x: f32, y: f32| c + vec2(x, y) * scale;
    let progress = tween(1000. * t / INTRO_MOVEMENT as f32);
    let bg = CANVAS;
    p.rect_filled(r, 0, bg);
    glow(
        p,
        c,
        vec2(280., 173.6) * scale,
        [color(0x60281f), color(0x311d1a), bg],
    );
    for x in (20..1000).step_by(20) {
        for y in (17..480).step_by(20) {
            let (x, y) = (x as f32, y as f32);
            let alpha = 0.32 * (x * PI / 1000.).sin() * (y * PI / 480.).sin();
            p.rect_filled(
                Rect::from_min_size(point(x - 500., y - 177.), Vec2::splat(1.4 * scale)),
                0,
                color(0xea7755).gamma_multiply(alpha),
            );
        }
    }
    for (radius, col) in [(68., 0x9e402e), (86., 0x632e23)] {
        p.circle_stroke(c, radius * scale, Stroke::new(1.2 * scale, color(col)));
    }
    let paths: &[&[(f32, f32)]] = &[
        &[(86., 0.), (221., 0.), (255., -34.), (430., -34.)],
        &[(80., -32.), (144., -32.), (183., -71.), (327., -71.)],
        &[(80., 32.), (174., 32.), (204., 62.), (384., 62.)],
        &[(238., 14.), (451., 14.)],
    ];
    for sign in [-1., 1.] {
        let shade = |v: Pos2| {
            let f = ((v.x - c.x).abs() / scale - 86.) / 371.;
            if f < 0.65 {
                mix(color(0xf56848), color(0x7c3929), f / 0.65)
            } else {
                mix(color(0x7c3929), color(0x271a18), (f - 0.65) / 0.35)
            }
        };
        for pts in paths {
            let points: Vec<_> = pts.iter().map(|&(x, y)| point(x * sign, y)).collect();
            track(p, &points, 1.2 * scale, shade);
            p.circle(
                points[1],
                3.2 * scale,
                color(0x241c1b),
                Stroke::new(1.2 * scale, shade(points[1])),
            );
        }
    }
    for (angle, radius, ink) in [
        (
            190. + 185. * progress,
            86.,
            color(0xffad5c).gamma_multiply(0.26),
        ),
        (
            25. - 150. * progress,
            68.,
            color(0xff7049).gamma_multiply(0.33),
        ),
    ] {
        let at = c + Vec2::angled(angle.to_radians()) * radius * scale;
        p.circle_filled(at, 7. * scale, ink);
        p.circle_filled(at, 2.5 * scale, color(0xfff1dc));
    }
    logo(
        p,
        texture,
        c,
        86. * scale * (0.77 + 0.23 * (progress * 1.8).min(1.)),
    );
    let alpha = (progress * 2.6).min(1.);
    let shift = 12. * (1. - alpha);
    let lettered = |at: Pos2, label: &str, size: f32, kern: f32, ink: Color32, bold: bool| {
        let font_id = if bold {
            bold_font(size)
        } else {
            FontId::proportional(size)
        };
        let mut job = text::LayoutJob::default();
        job.append(
            label,
            0.,
            TextFormat {
                font_id,
                color: ink,
                extra_letter_spacing: kern,
                ..Default::default()
            },
        );
        let galley = p.layout_job(job);
        p.galley(at - galley.size() / 2., galley, ink);
    };
    lettered(
        point(0., 137. + shift),
        APPLICATION_TITLE,
        46. * scale,
        -1.5 * scale,
        FOREGROUND.gamma_multiply(alpha),
        true,
    );
    lettered(
        point(0., 190. + shift),
        "SharpNetOps",
        20. * scale,
        1.2 * scale,
        mix(ACCENT, color(0xffc07a), fade(t / 1.35)).gamma_multiply(alpha),
        true,
    );
    lettered(
        pos2(r.center().x, r.bottom() - 38.),
        &format!("v{RELEASE}"),
        12.,
        1.,
        MUTED,
        false,
    );
}

pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}
pub fn mono_font(size: f32, bold: bool, italic: bool) -> FontId {
    let name = match (bold, italic) {
        (true, true) => "mono-bi",
        (true, false) => "mono-b",
        (false, true) => "mono-i",
        _ => return FontId::monospace(size),
    };
    FontId::new(size, FontFamily::Name(name.into()))
}

pub fn font_dir() -> std::path::PathBuf {
    #[cfg(windows)]
    return std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "C:/Windows".into())
        .join("Fonts");
    #[cfg(not(windows))]
    [
        "/usr/share/fonts/truetype/dejavu",
        "/usr/share/fonts/dejavu-sans-mono-fonts",
        "/usr/share/fonts/dejavu",
        "/usr/share/fonts/TTF",
    ]
    .into_iter()
    .map(std::path::PathBuf::from)
    .find(|dir| dir.join(MONO_FILE).is_file())
    .unwrap_or_else(|| "/usr/share/fonts".into())
}
#[cfg(windows)]
pub const MONO_FILE: &str = "consola.ttf";
#[cfg(not(windows))]
pub const MONO_FILE: &str = "DejaVuSansMono.ttf";

pub fn configure(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let dir = font_dir();
    #[cfg(windows)]
    let files = [
        "segoeui.ttf",
        "seguisb.ttf",
        MONO_FILE,
        "consolab.ttf",
        "consolai.ttf",
        "consolaz.ttf",
    ];
    #[cfg(not(windows))]
    let files = [
        "DejaVuSans.ttf",
        "DejaVuSans-Bold.ttf",
        MONO_FILE,
        "DejaVuSansMono-Bold.ttf",
        "DejaVuSansMono-Oblique.ttf",
        "DejaVuSansMono-BoldOblique.ttf",
    ];
    let plain = FontFamily::Proportional;
    let mono = FontFamily::Monospace;
    for (file, (fam, base)) in files.into_iter().zip([
        (plain.clone(), plain.clone()),
        (bold_font(14.).family, plain.clone()),
        (mono.clone(), mono.clone()),
        (mono_font(15., true, false).family, mono.clone()),
        (mono_font(15., false, true).family, mono.clone()),
        (mono_font(15., true, true).family, mono.clone()),
    ]) {
        let mut fallbacks = fonts.families[&base].clone();
        if let Ok(bytes) = std::fs::read(dir.join(file))
            && ab_glyph::FontRef::try_from_slice(&bytes).is_ok()
        {
            fonts
                .font_data
                .insert(file.into(), FontData::from_owned(bytes).into());
            fallbacks.insert(0, file.into());
        }
        fonts.families.insert(fam, fallbacks);
    }
    #[cfg(windows)]
    let extra = ["seguisym.ttf", "msyh.ttc", "YuGothM.ttc", "malgun.ttf"];
    #[cfg(not(windows))]
    let extra = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    ];
    for file in extra {
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            if ab_glyph::FontRef::try_from_slice(&bytes).is_err() {
                continue;
            }
            fonts
                .font_data
                .insert(file.into(), FontData::from_owned(bytes).into());
            for family in fonts.families.values_mut() {
                family.push(file.to_owned());
            }
        }
    }
    ctx.set_fonts(fonts);
    let mut style = Style {
        visuals: Visuals::dark(),
        ..Style::default()
    };
    style.visuals.override_text_color = Some(FOREGROUND);
    style.visuals.extreme_bg_color = CANVAS;
    style.visuals.faint_bg_color = SURFACE;
    style.visuals.window_fill = color(0x1d1e21);
    style.visuals.panel_fill = CANVAS;
    style.visuals.selection.bg_fill = SELECTION_COLOR;
    style.visuals.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    style.visuals.hyperlink_color = ACCENT;
    style.visuals.widgets.hovered.bg_fill = color(0x512a24);
    style.visuals.widgets.inactive.fg_stroke.color = SECONDARY;
    style.visuals.widgets.active.bg_stroke.color = FOCUS;
    style.visuals.widgets.noninteractive.bg_stroke.color = BORDER;
    style.visuals.widgets.noninteractive.fg_stroke.color = MUTED;
    style.spacing.scroll.bar_width = 8.;
    style.spacing.scroll.floating = true;
    style.spacing.scroll.floating_width = 3.;
    style.interaction.tooltip_delay = TOOLTIP_DELAY as f32 / 1000.;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(INTERFACE_FONT));
    style
        .text_styles
        .insert(TextStyle::Button, bold_font(INTERFACE_FONT));
    ctx.set_style(style);
    ctx.options_mut(|opt| opt.zoom_with_keyboard = false);
}
