//! The desktop widgets' pictures: the layouts of the design canvas (page «Виджеты · Windows», WinWidget) drawn at a
//! scale into a picture with an alpha of its own for every pixel, which a layered window shows as it is and the
//! settings show small.
//!
//! The shapes (the card, the rings, the bars, the lightning) are drawn here, each pixel by how much of it a shape
//! covers; the texts and the kinds' glyphs are GDI's, drawn white on black aside, which then says how much of the
//! color each pixel gets (GDI knows no alpha). A glyph and the "!" are put by the middle of what is seen of them, not
//! by their line: the icon fonts' glyphs don't sit in the middle of theirs.

use crate::settings::{WidgetKind as Kind, WidgetSize as Size};
use crate::view::Tone;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, DrawTextW, GdiFlush,
    GetTextExtentPoint32W, SelectObject, SetBkMode, SetTextColor, ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DIB_RGB_COLORS, DRAW_TEXT_FORMAT, DT_CALCRECT, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_NOCLIP, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_TOP, DT_VCENTER, DT_WORDBREAK,
    FF_SWISS, FW_BOLD, FW_NORMAL, FW_SEMIBOLD, HBITMAP, HDC, HFONT, HGDIOBJ, OUT_TT_PRECIS, TRANSPARENT,
    VARIABLE_PITCH,
};

pub type Rgb = (u8, u8, u8);

/// The battery a widget shows when it has no device to show (Segoe Fluent Icons and Segoe MDL2 Assets both have it)
const NO_DEVICES: &str = "\u{E850}";

/// One device as the widgets show it (view::WidgetDevice with its glyph and its texts made).
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub glyph: &'static str,
    pub name: String,
    /// "37%", "≈15%", empty when the device only says it is charging, "—" without a level
    pub level: String,
    /// How much of the ring or the bar is filled, 0 to 1
    pub fill: f32,
    pub estimate: bool,
    /// On its charger: a lightning follows the level
    pub power: bool,
    /// Charging with no readable level: the ring is full and faint with the lightning in it
    pub indeterminate: bool,
    pub tone: Tone,
    pub connected: bool,
    /// Under the name: how it is connected and whether it charges, or why it is off and since when
    pub detail: String,
    /// For a device that is off: how long ago its last level was read; empty otherwise
    pub ago: String,
}

/// The widgets' own texts, in the app's language
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Texts {
    pub charging: String,
    pub empty_title: String,
    pub empty_hint: String,
    pub none_online: String,
}

/// What the widgets show (view::WidgetView): the devices, the one to charge next, those a widget with four places
/// and one with six shows, and whether the app's windows are light.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Content {
    pub devices: Vec<Device>,
    pub next: Option<usize>,
    pub four: Vec<usize>,
    pub six: Vec<usize>,
    pub light: bool,
    pub texts: Texts,
}

/// One widget's look: which layout, whether every level is in its color, whether the pointer is over it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub kind: Kind,
    pub size: Size,
    pub colorful: bool,
    pub hover: bool,
}

/// A widget's width and height at 100%. Between two widgets are 8 px: two small ones stand under a medium one, a
/// medium one and two small ones beside a large one.
pub fn extent(size: Size) -> (f32, f32) {
    match size {
        Size::Small => (168.0, 168.0),
        Size::Medium => (344.0, 168.0),
        Size::Large => (344.0, 344.0),
    }
}

/// A picture GDI can draw text into and a layered window can show: 32 bits a pixel, top row first, the colors
/// multiplied by the alpha.
pub struct Picture {
    pub dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    bits: *mut u8,
    pub w: i32,
    pub h: i32,
}

impl Picture {
    pub(super) unsafe fn new(w: i32, h: i32) -> Option<Self> {
        if w <= 0 || h <= 0 {
            return None;
        }
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(bitmap) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            return None;
        };
        let before = SelectObject(dc, HGDIOBJ(bitmap.0));
        Some(Picture { dc, bitmap, before, bits: bits as *mut u8, w, h })
    }

    /// Blue, green, red, alpha for every pixel
    pub fn pixels(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h * 4) as usize) }
    }

    /// A color laid over a pixel with this much of it (0 to 1)
    fn blend(&mut self, x: i32, y: i32, color: Rgb, amount: f32) {
        if amount <= 0.0 || x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let amount = amount.min(1.0);
        let at = ((y * self.w + x) * 4) as usize;
        let pixels = self.pixels();
        let mix = |new: u8, old: u8| (new as f32 * amount + old as f32 * (1.0 - amount)).round() as u8;
        pixels[at] = mix(color.2, pixels[at]);
        pixels[at + 1] = mix(color.1, pixels[at + 1]);
        pixels[at + 2] = mix(color.0, pixels[at + 2]);
        pixels[at + 3] = mix(255, pixels[at + 3]);
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            let _ = DeleteDC(self.dc);
        }
    }
}

/// The colors of a widget: ui/theme.slint's (the window, stroke-strong, the track, the text, the secondary text, the
/// name of a device that is off), light or dark as the app's windows. In a contrast theme the theme's own two: its
/// window and its text, for everything; a state is then told by the ring, the lightning and the "!" alone.
struct Paint {
    light: bool,
    contrast: bool,
    window: Rgb,
    stroke: Rgb,
    stroke_hover: Rgb,
    track: Rgb,
    /// How much of the track's color the track gets: the contrast theme's text, faint
    track_strength: f32,
    text: Rgb,
    secondary: Rgb,
    dim: Rgb,
}

impl Paint {
    fn of(light: bool, contrast: Option<(Rgb, Rgb)>) -> Self {
        if let Some((window, text)) = contrast {
            return Paint {
                light,
                contrast: true,
                window,
                stroke: text,
                stroke_hover: text,
                track: text,
                track_strength: 0.3,
                text,
                secondary: text,
                dim: text,
            };
        }
        let (window, stroke, stroke_hover, track, text, secondary, dim) = if light {
            (0xF3F3F3, 0xD1D1D1, 0x8B8B8B, 0xE0E0E0, 0x1A1A1A, 0x5F5F5F, 0x474747)
        } else {
            (0x202020, 0x4A4A4A, 0x9E9E9E, 0x404040, 0xF3F3F3, 0x9E9E9E, 0xB4B4B4)
        };
        let rgb = |c: u32| ((c >> 16) as u8, (c >> 8) as u8, c as u8);
        Paint {
            light,
            contrast: false,
            window: rgb(window),
            stroke: rgb(stroke),
            stroke_hover: rgb(stroke_hover),
            track: rgb(track),
            track_strength: 1.0,
            text: rgb(text),
            secondary: rgb(secondary),
            dim: rgb(dim),
        }
    }

    fn tone(&self, tone: Tone) -> Rgb {
        if self.contrast {
            self.text
        } else {
            tone.rgb(self.light)
        }
    }

    /// The color of a level's ring or bar: its tone's when it is low or the device is off, and for a colorful widget
    /// always; the text's otherwise (macos/Widget/Views.swift: Palette.color).
    fn level(&self, device: &Device, colorful: bool) -> Rgb {
        match device.tone {
            Tone::Warn | Tone::Bad | Tone::Offline => self.tone(device.tone),
            Tone::Good | Tone::Charge if colorful => self.tone(device.tone),
            Tone::Good | Tone::Charge => self.text,
        }
    }

    fn number(&self, device: &Device, colorful: bool) -> Rgb {
        if device.connected {
            self.level(device, colorful)
        } else {
            self.secondary
        }
    }

    fn name(&self, device: &Device) -> Rgb {
        if device.connected {
            self.text
        } else {
            self.dim
        }
    }

    fn glyph(&self, device: &Device) -> Rgb {
        if device.connected {
            self.text
        } else {
            self.tone(Tone::Offline)
        }
    }
}

/// How strong a level's ring or bar is: a device that is off and a guessed level are fainter; charging without a
/// level, the full ring faintest.
fn strength(device: &Device) -> f32 {
    if !device.connected {
        0.5
    } else if device.indeterminate {
        0.3
    } else if device.estimate {
        0.7
    } else {
        1.0
    }
}

/// How much of a pixel's middle is inside a rectangle with round corners (0 to 1).
fn in_round_rect(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, radius: f32) -> f32 {
    let (qx, qy) = ((px - (x + w / 2.0)).abs() - (w / 2.0 - radius), (py - (y + h / 2.0)).abs() - (h / 2.0 - radius));
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - radius;
    (0.5 - outside).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, PartialEq)]
enum Face {
    Text,
    Strong,
    Bold,
    Icons,
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Middle,
    Right,
}

/// A box in the widget, at 100%: left, top, width, height
type Place = (f32, f32, f32, f32);

unsafe fn measure(font: HFONT, text: &str) -> SIZE {
    let wide: Vec<u16> = text.encode_utf16().collect();
    let dc = CreateCompatibleDC(None);
    let before = SelectObject(dc, HGDIOBJ(font.0));
    let mut size = SIZE::default();
    let _ = GetTextExtentPoint32W(dc, &wide, &mut size);
    SelectObject(dc, before);
    let _ = DeleteDC(dc);
    size
}

/// A text drawn white on black in a picture of its own, as large as told.
unsafe fn masked(font: HFONT, text: &str, w: i32, h: i32, at: RECT, format: DRAW_TEXT_FORMAT) -> Option<Picture> {
    let aside = Picture::new(w, h)?;
    SetBkMode(aside.dc, TRANSPARENT);
    SetTextColor(aside.dc, COLORREF(0x00FF_FFFF));
    let own = SelectObject(aside.dc, HGDIOBJ(font.0));
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    let mut rect = at;
    DrawTextW(aside.dc, &mut wide, &mut rect, format | DT_NOPREFIX);
    SelectObject(aside.dc, own);
    let _ = GdiFlush();
    Some(aside)
}

/// What draws one widget: the picture, its scale and colors, and the fonts made so far.
struct Pen<'a> {
    picture: Picture,
    scale: f32,
    paint: Paint,
    colorful: bool,
    content: &'a Content,
    /// Windows 11: its own text and icon fonts; Windows 10 has Segoe UI and Segoe MDL2 Assets
    eleven: bool,
    fonts: Vec<(Face, i32, HFONT)>,
}

impl Drop for Pen<'_> {
    fn drop(&mut self) {
        for font in &self.fonts {
            unsafe {
                let _ = DeleteObject(HGDIOBJ(font.2 .0));
            }
        }
    }
}

impl Pen<'_> {
    fn px(&self, v: f32) -> f32 {
        v * self.scale
    }

    unsafe fn font(&mut self, face: Face, size: f32) -> HFONT {
        let px = (size * self.scale).round().max(1.0) as i32;
        if let Some(made) = self.fonts.iter().find(|f| f.0 == face && f.1 == px) {
            return made.2;
        }
        // Windows 11's text font has a cut of its own for large sizes
        let letters = match (self.eleven, size >= 20.0) {
            (true, true) => "Segoe UI Variable Display",
            (true, false) => "Segoe UI Variable Text",
            (false, _) => "Segoe UI",
        };
        let (name, weight) = match face {
            Face::Icons => (crate::gui::icon_font(), FW_NORMAL),
            Face::Text => (letters, FW_NORMAL),
            Face::Strong => (letters, FW_SEMIBOLD),
            Face::Bold => (letters, FW_BOLD),
        };
        let name: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let made = CreateFontW(
            -px,
            0,
            0,
            0,
            weight.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_TT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            (VARIABLE_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(name.as_ptr()),
        );
        self.fonts.push((face, px, made));
        made
    }

    /// A drawn text laid into the picture in a color, its left top at a pixel
    fn stamp(&mut self, mask: &mut Picture, left: i32, top: i32, color: Rgb) {
        let (w, h) = (mask.w, mask.h);
        let drawn = mask.pixels();
        for y in 0..h {
            for x in 0..w {
                let amount = drawn[((y * w + x) * 4 + 1) as usize];
                if amount > 0 {
                    self.picture.blend(left + x, top + y, color, amount as f32 / 255.0);
                }
            }
        }
    }

    /// One line of text in a box, in the middle of its height, cut with "…" when it is too long.
    unsafe fn line(&mut self, face: Face, size: f32, text: &str, (x, y, w, h): Place, side: Side, color: Rgb) {
        let font = self.font(face, size);
        let (left, top) = (self.px(x).round() as i32, self.px(y).round() as i32);
        let (w, h) = (self.px(x + w).round() as i32 - left, self.px(y + h).round() as i32 - top);
        let side = match side {
            Side::Left => DT_LEFT,
            Side::Middle => DT_CENTER,
            Side::Right => DT_RIGHT,
        };
        let whole = RECT { left: 0, top: 0, right: w, bottom: h };
        let format = side | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS;
        if let Some(mut mask) = masked(font, text, w, h, whole, format) {
            self.stamp(&mut mask, left, top, color);
        }
    }

    /// A glyph of the icon font, or a mark, with the middle of what is seen of it at a place.
    unsafe fn centered(&mut self, face: Face, size: f32, text: &str, cx: f32, cy: f32, color: Rgb) {
        // Room around the line, for what a glyph draws outside it
        const EDGE: i32 = 4;
        let font = self.font(face, size);
        let line = measure(font, text);
        let (w, h) = (line.cx + 2 * EDGE, line.cy + 2 * EDGE);
        let at = RECT { left: EDGE, top: EDGE, right: w - EDGE, bottom: h - EDGE };
        let Some(mut mask) = masked(font, text, w, h, at, DT_LEFT | DT_TOP | DT_SINGLELINE | DT_NOCLIP) else { return };
        // What is seen of it: left, top, right, bottom. Nothing (a font without the glyph): its whole line
        let mut seen = [w, h, -1, -1];
        let drawn = mask.pixels();
        for y in 0..h {
            for x in 0..w {
                if drawn[((y * w + x) * 4 + 1) as usize] > 40 {
                    seen = [seen[0].min(x), seen[1].min(y), seen[2].max(x), seen[3].max(y)];
                }
            }
        }
        if seen[2] < 0 {
            seen = [EDGE, EDGE, w - EDGE - 1, h - EDGE - 1];
        }
        let middle = ((seen[0] + seen[2] + 1) as f32 / 2.0, (seen[1] + seen[3] + 1) as f32 / 2.0);
        let (left, top) = ((self.px(cx) - middle.0).round() as i32, (self.px(cy) - middle.1).round() as i32);
        self.stamp(&mut mask, left, top, color);
    }

    /// A text broken into lines for a width, three at most: the drawn lines, to be laid in with `stamp`.
    unsafe fn wrapped(&mut self, face: Face, size: f32, text: &str, w: f32) -> Option<Picture> {
        if text.is_empty() {
            return None;
        }
        let font = self.font(face, size);
        let w = self.px(w).round() as i32;
        let tall = measure(font, "Ag").cy;
        let dc = CreateCompatibleDC(None);
        let before = SelectObject(dc, HGDIOBJ(font.0));
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let mut rect = RECT { left: 0, top: 0, right: w, bottom: 0 };
        DrawTextW(dc, &mut wide, &mut rect, DT_WORDBREAK | DT_NOPREFIX | DT_CALCRECT);
        SelectObject(dc, before);
        let _ = DeleteDC(dc);
        let h = rect.bottom.clamp(tall, tall * 3);
        masked(font, text, w, h, RECT { left: 0, top: 0, right: w, bottom: h }, DT_WORDBREAK)
    }

    /// The widget's card: the window's color with a line around it, 8 px corners.
    fn card(&mut self, hover: bool) {
        let (w, h) = (self.picture.w as f32, self.picture.h as f32);
        let (radius, line) = (self.px(8.0), self.scale.round().max(1.0));
        let stroke = if hover { self.paint.stroke_hover } else { self.paint.stroke };
        let window = self.paint.window;
        for y in 0..self.picture.h {
            for x in 0..self.picture.w {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let whole = in_round_rect(px, py, 0.0, 0.0, w, h, radius);
                if whole <= 0.0 {
                    continue;
                }
                let inside = in_round_rect(px, py, line, line, w - 2.0 * line, h - 2.0 * line, radius - line);
                self.picture.blend(x, y, window, whole);
                self.picture.blend(x, y, stroke, (whole - inside).max(0.0));
            }
        }
    }

    /// A filled box with round ends, as strong as told.
    fn bar(&mut self, (x, y, w, h): Place, color: Rgb, strength: f32) {
        let (x, y, w, h) = (self.px(x), self.px(y), self.px(w), self.px(h));
        if w <= 0.0 {
            return;
        }
        let radius = (h / 2.0).min(w / 2.0);
        for row in y.floor() as i32..=(y + h).ceil() as i32 {
            for column in x.floor() as i32..=(x + w).ceil() as i32 {
                let inside = in_round_rect(column as f32 + 0.5, row as f32 + 0.5, x, y, w, h, radius);
                self.picture.blend(column, row, color, inside * strength);
            }
        }
    }

    /// A device's level as a ring `size` across around a place: its track, and over it the level's part from the top
    /// clockwise, with round ends. The line's middle is at `radius` of the size from the centre, the line as wide as
    /// `line` of it.
    fn ring(&mut self, cx: f32, cy: f32, size: f32, radius: f32, line: f32, device: &Device) {
        let (cx, cy, radius, line) = (self.px(cx), self.px(cy), self.px(size * radius), self.px(size * line));
        let fill = if device.indeterminate { 1.0 } else { device.fill.clamp(0.0, 1.0) };
        let (color, strength) = (self.paint.level(device, self.colorful), strength(device));
        let (track, faint) = (self.paint.track, self.paint.track_strength);
        let reach = radius + line;
        let end = fill * std::f32::consts::TAU;
        let caps = [(cx, cy - radius), (cx + radius * end.sin(), cy - radius * end.cos())];
        for y in (cy - reach).floor() as i32..=(cy + reach).ceil() as i32 {
            for x in (cx - reach).floor() as i32..=(cx + reach).ceil() as i32 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let band = (0.5 - ((dx.hypot(dy) - radius).abs() - line / 2.0)).clamp(0.0, 1.0);
                self.picture.blend(x, y, track, band * faint);
                if fill <= 0.0 {
                    continue;
                }
                let mut turn = dx.atan2(-dy);
                if turn < 0.0 {
                    turn += std::f32::consts::TAU;
                }
                let mut part = if fill >= 0.999 || turn <= end { band } else { 0.0 };
                if fill < 0.999 {
                    for (capx, capy) in caps {
                        let far = (x as f32 + 0.5 - capx).hypot(y as f32 + 0.5 - capy);
                        part = part.max((0.5 - (far - line / 2.0)).clamp(0.0, 1.0));
                    }
                }
                self.picture.blend(x, y, color, part * strength);
            }
        }
    }

    /// The "!" of a critical level: a disc `size` across around a place, the mark in the window's color.
    unsafe fn badge(&mut self, cx: f32, cy: f32, size: f32) {
        let (px, py, radius) = (self.px(cx), self.px(cy), self.px(size / 2.0));
        let color = self.paint.tone(Tone::Bad);
        for y in (py - radius - 1.0) as i32..=(py + radius + 1.0) as i32 {
            for x in (px - radius - 1.0) as i32..=(px + radius + 1.0) as i32 {
                let far = (x as f32 + 0.5 - px).hypot(y as f32 + 0.5 - py);
                self.picture.blend(x, y, color, (0.5 - (far - radius)).clamp(0.0, 1.0));
            }
        }
        let mark = self.paint.window;
        self.centered(Face::Bold, size * 0.66, "!", cx, cy, mark);
    }

    /// The lightning of a device on its charger, `tall` pixels high with its left top at a pixel: the canvas's
    /// shape, each pixel asked at 16 places.
    fn bolt(&mut self, x: f32, y: f32, tall: f32, color: Rgb) {
        // In a 15 x 20 box
        const SHAPE: [(f32, f32); 6] = [(9.0, 0.0), (0.0, 12.0), (7.0, 12.0), (6.0, 20.0), (15.0, 8.0), (8.0, 8.0)];
        let unit = tall / 20.0;
        let inside = |px: f32, py: f32| {
            let mut odd = false;
            for i in 0..SHAPE.len() {
                let ((ax, ay), (bx, by)) = (SHAPE[i], SHAPE[(i + 1) % SHAPE.len()]);
                if (ay > py) != (by > py) && px < (bx - ax) * (py - ay) / (by - ay) + ax {
                    odd = !odd;
                }
            }
            odd
        };
        for row in y.floor() as i32..=(y + tall).ceil() as i32 {
            for column in x.floor() as i32..=(x + 15.0 * unit).ceil() as i32 {
                let mut hits = 0;
                for sy in 0..4 {
                    for sx in 0..4 {
                        let px = (column as f32 + (sx as f32 + 0.5) / 4.0 - x) / unit;
                        let py = (row as f32 + (sy as f32 + 0.5) / 4.0 - y) / unit;
                        hits += inside(px, py) as i32;
                    }
                }
                self.picture.blend(column, row, color, hits as f32 / 16.0);
            }
        }
    }

    /// The lightning in the middle of a ring, for a device that charges without a level: in the text's color.
    fn bolt_at(&mut self, cx: f32, cy: f32, tall: f32) {
        let tall = self.px(tall);
        let color = self.paint.text;
        self.bolt(self.px(cx) - tall * 0.375, self.px(cy) - tall / 2.0, tall, color);
    }

    /// A device's level in its color, the lightning after it while it is on its charger; "Charging" in its place
    /// without a level when a size for the word is given. From a place to the right, around it, or up to it, in a
    /// line `h` high from `y`.
    #[allow(clippy::too_many_arguments)]
    unsafe fn level(
        &mut self,
        device: &Device,
        side: Side,
        x: f32,
        (y, h): (f32, f32),
        size: f32,
        word: Option<f32>,
        bolt: f32,
        percent: bool,
    ) {
        let (text, size) = match (device.indeterminate, word) {
            (true, Some(word)) => (self.content.texts.charging.clone(), word),
            (true, None) => (String::new(), size),
            (false, _) if percent => (device.level.clone(), size),
            (false, _) => (device.level.replace('%', ""), size),
        };
        let font = self.font(Face::Strong, size);
        let wide = if text.is_empty() { 0.0 } else { measure(font, &text).cx as f32 };
        let (tall, gap) = (self.px(bolt), if text.is_empty() { 0.0 } else { self.px((size * 0.15).max(1.0)) });
        let whole = wide + if device.power { gap + tall * 0.75 } else { 0.0 };
        let left = match side {
            Side::Left => self.px(x),
            Side::Middle => self.px(x) - whole / 2.0,
            Side::Right => self.px(x) - whole,
        };
        let color = self.paint.number(device, self.colorful);
        let (top, bottom) = (self.px(y).round() as i32, self.px(y + h).round() as i32);
        if !text.is_empty() {
            let (w, h) = (wide.ceil() as i32 + 1, bottom - top);
            let at = RECT { left: 0, top: 0, right: w, bottom: h };
            if let Some(mut mask) = masked(font, &text, w, h, at, DT_LEFT | DT_VCENTER | DT_SINGLELINE) {
                self.stamp(&mut mask, left.round() as i32, top, color);
            }
        }
        if device.power {
            self.bolt(left + wide + gap, top as f32 + ((bottom - top) as f32 - tall) / 2.0, tall, color);
        }
    }

    /// What is inside a ring: the kind's glyph, or the lightning alone while it charges without a level.
    unsafe fn inside(&mut self, device: &Device, cx: f32, cy: f32, glyph: f32, bolt: f32) {
        if device.indeterminate {
            self.bolt_at(cx, cy, bolt);
        } else {
            let color = self.paint.glyph(device);
            self.centered(Face::Icons, glyph, device.glyph, cx, cy, color);
        }
    }

    /// Small, "Charge next": the device to charge next, large.
    unsafe fn next(&mut self, device: &Device) {
        self.ring(44.0, 44.0, 56.0, 0.43, 0.10, device);
        self.inside(device, 44.0, 44.0, 22.0, 22.0);
        if device.tone == Tone::Bad {
            self.badge(68.0, 22.0, 18.0);
        }
        self.level(device, Side::Left, 16.0, (84.0, 34.0), 28.0, Some(20.0), 18.0, true);
        let name = self.paint.name(device);
        self.line(Face::Strong, 13.0, &device.name, (16.0, 118.0, 136.0, 18.0), Side::Left, name);
        let secondary = self.paint.secondary;
        self.line(Face::Text, 12.0, &device.detail, (16.0, 136.0, 136.0, 16.0), Side::Left, secondary);
    }

    /// Small rings: four, each with its kind and its level inside. One alone stands in the middle, two in one row.
    unsafe fn rings_small(&mut self, devices: &[&Device]) {
        let places: &[(f32, f32)] = match devices.len() {
            1 => &[(84.0, 84.0)],
            2 => &[(45.0, 84.0), (123.0, 84.0)],
            _ => &[(45.0, 45.0), (123.0, 45.0), (45.0, 123.0), (123.0, 123.0)],
        };
        for (device, &(cx, cy)) in devices.iter().zip(places) {
            self.ring(cx, cy, 62.0, 0.44, 0.09, device);
            if device.indeterminate {
                self.bolt_at(cx, cy, 18.0);
            } else {
                let color = self.paint.glyph(device);
                self.centered(Face::Icons, 15.0, device.glyph, cx, cy - 7.5, color);
                self.level(device, Side::Middle, cx, (cy + 1.5, 14.0), 12.0, None, 9.0, false);
            }
            if device.tone == Tone::Bad {
                self.badge(cx + 26.0, cy - 26.0, 16.0);
            }
        }
    }

    /// Medium rings: up to four in a row that share the width, each with its level and its name under it.
    unsafe fn rings_medium(&mut self, devices: &[&Device]) {
        let column = 316.0 / devices.len().max(1) as f32;
        let top = (168.0 - (62.0 + 6.0 + 18.0 + 1.0 + 16.0)) / 2.0;
        for (i, device) in devices.iter().enumerate() {
            let cx = 14.0 + column * (i as f32 + 0.5);
            self.ring(cx, top + 31.0, 62.0, 0.44, 0.09, device);
            self.inside(device, cx, top + 31.0, 22.0, 22.0);
            if device.tone == Tone::Bad {
                self.badge(cx + 25.5, top + 5.5, 17.0);
            }
            self.level(device, Side::Middle, cx, (top + 68.0, 18.0), 15.0, Some(12.0), 11.0, true);
            let secondary = self.paint.secondary;
            let name = (cx - column / 2.0 + 3.0, top + 87.0, column - 6.0, 16.0);
            self.line(Face::Text, 12.0, &device.name, name, Side::Middle, secondary);
        }
    }

    /// Large rings: up to six, three in a row, a device that is off saying since when.
    unsafe fn rings_large(&mut self, devices: &[&Device]) {
        let columns = devices.len().clamp(1, 3);
        let column = 320.0 / columns as f32;
        let rows: Vec<&[&Device]> = devices.chunks(3).collect();
        // A row is as high as its tallest device: one that is off has a line more
        let tall = |row: &[&Device]| if row.iter().any(|d| !d.ago.is_empty()) { 135.0 } else { 118.0 };
        let whole: f32 = rows.iter().map(|r| tall(r)).sum::<f32>() + 20.0 * (rows.len().max(1) - 1) as f32;
        let mut top = (344.0 - whole) / 2.0;
        for row in rows {
            for (i, device) in row.iter().enumerate() {
                let cx = 12.0 + column * (i as f32 + 0.5);
                self.ring(cx, top + 38.0, 76.0, 0.44, 0.08, device);
                self.inside(device, cx, top + 38.0, 26.0, 26.0);
                if device.tone == Tone::Bad {
                    self.badge(cx + 30.5, top + 7.5, 19.0);
                }
                self.level(device, Side::Middle, cx, (top + 83.0, 18.0), 15.0, Some(12.0), 11.0, true);
                let secondary = self.paint.secondary;
                let under = |y: f32| (cx - column / 2.0 + 4.0, top + y, column - 8.0, 16.0);
                self.line(Face::Text, 12.0, &device.name, under(102.0), Side::Middle, secondary);
                if !device.ago.is_empty() {
                    self.line(Face::Text, 12.0, &device.ago, under(119.0), Side::Middle, secondary);
                }
            }
            top += tall(row) + 20.0;
        }
    }

    /// Large list: up to six rows, each the kind, the name, the level, how it is connected and a bar.
    unsafe fn list(&mut self, devices: &[&Device]) {
        for (i, device) in devices.iter().enumerate() {
            let top = 14.0 + 53.0 * i as f32;
            let color = self.paint.glyph(device);
            self.centered(Face::Icons, 20.0, device.glyph, 30.0, top + 25.0, color);
            if device.tone == Tone::Bad {
                self.badge(41.0, top + 15.0, 14.0);
            }
            // The level up to the right edge; the name has what is left of the line
            let font = self.font(Face::Strong, 15.0);
            let number = if device.indeterminate { 0.0 } else { measure(font, &device.level).cx as f32 / self.scale };
            let taken = number + if device.power { 11.0 * 0.75 + 2.5 } else { 0.0 };
            self.level(device, Side::Right, 328.0, (top + 4.5, 18.0), 15.0, None, 11.0, true);
            let name = self.paint.name(device);
            let room = (54.0, top + 4.5, 274.0 - taken - 8.0, 18.0);
            self.line(Face::Strong, 13.0, &device.name, room, Side::Left, name);
            let secondary = self.paint.secondary;
            self.line(Face::Text, 12.0, &device.detail, (54.0, top + 25.5, 274.0, 14.0), Side::Left, secondary);
            let (track, faint) = (self.paint.track, self.paint.track_strength);
            self.bar((54.0, top + 42.5, 274.0, 3.0), track, faint);
            let fill = if device.indeterminate { 1.0 } else { device.fill.clamp(0.0, 1.0) };
            let level = self.paint.level(device, self.colorful);
            self.bar((54.0, top + 42.5, 274.0 * fill, 3.0), level, strength(device));
        }
    }

    /// What a widget says instead of devices: none yet, or none on the air.
    unsafe fn notice(&mut self, title: &str, hint: &str, size: Size) {
        let (w, h) = extent(size);
        let (secondary, text) = (self.paint.secondary, self.paint.text);
        // The battery and its room; the texts beside it, or under it in a small widget
        let (x, room) = if size == Size::Small { (16.0, w - 32.0) } else { (70.0, w - 90.0) };
        let mut title = self.wrapped(Face::Strong, if size == Size::Small { 13.0 } else { 15.0 }, title, room);
        let mut hint = self.wrapped(Face::Text, 12.0, hint, room);
        let tall = |p: &Option<Picture>| p.as_ref().map(|p| p.h as f32 / self.scale).unwrap_or(0.0);
        let (title_tall, hint_tall) = (tall(&title), tall(&hint));
        let whole = title_tall + if hint_tall > 0.0 { 4.0 + hint_tall } else { 0.0 };
        let top = if size == Size::Small {
            self.centered(Face::Icons, 24.0, NO_DEVICES, 29.0, 28.0, secondary);
            h - 16.0 - whole
        } else {
            self.centered(Face::Icons, 32.0, NO_DEVICES, 37.0, h / 2.0, secondary);
            (h - whole) / 2.0
        };
        let left = self.px(x).round() as i32;
        if let Some(title) = &mut title {
            self.stamp(title, left, self.px(top).round() as i32, text);
        }
        if let Some(hint) = &mut hint {
            self.stamp(hint, left, self.px(top + title_tall + 4.0).round() as i32, secondary);
        }
    }
}

/// A widget's picture at a scale. `contrast`: a contrast theme's window and text colors, when one is on.
pub unsafe fn draw(look: Look, content: &Content, scale: f32, contrast: Option<(Rgb, Rgb)>) -> Option<Picture> {
    let (w, h) = extent(look.size);
    let picture = Picture::new((w * scale).round() as i32, (h * scale).round() as i32)?;
    let mut pen = Pen {
        picture,
        scale,
        paint: Paint::of(content.light, contrast),
        colorful: look.colorful,
        content,
        eleven: crate::win::windows_build() >= 22000,
        fonts: Vec::new(),
    };
    pen.card(look.hover);
    let at = |places: &[usize]| -> Vec<&Device> { places.iter().filter_map(|&i| content.devices.get(i)).collect() };
    let texts = &content.texts;
    if content.devices.is_empty() {
        pen.notice(&texts.empty_title, &texts.empty_hint, look.size);
    } else {
        match (look.kind, look.size) {
            (Kind::Next, _) => match content.next.and_then(|i| content.devices.get(i)) {
                Some(device) => pen.next(device),
                None => pen.notice(&texts.none_online, "", look.size),
            },
            (Kind::Rings, Size::Small) => pen.rings_small(&at(&content.four)),
            (Kind::Rings, Size::Medium) => pen.rings_medium(&at(&content.four)),
            (Kind::Rings, Size::Large) => pen.rings_large(&at(&content.six)),
            (Kind::List, _) => pen.list(&at(&content.six)),
        }
    }
    // The fonts go; the picture is taken out of the pen first
    let Pen { picture, fonts, .. } = &mut pen;
    for font in fonts.drain(..) {
        let _ = DeleteObject(HGDIOBJ(font.2 .0));
    }
    let taken = std::mem::replace(picture, Picture::new(1, 1)?);
    Some(taken)
}

/// A widget's picture at a scale for a PNG file: red, green, blue, alpha for every pixel, the colors as they are
/// (not multiplied by the alpha), with the width and the height.
pub fn picture(look: Look, content: &Content, scale: f32) -> Option<(Vec<u8>, u32, u32)> {
    let mut drawn = unsafe { draw(look, content, scale, None)? };
    let (w, h) = (drawn.w as u32, drawn.h as u32);
    let pixels = drawn
        .pixels()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| {
            let plain = |c: u8| (c as u32 * 255 / (p[3] as u32).max(1)).min(255) as u8;
            [plain(p[2]), plain(p[1]), plain(p[0]), p[3]]
        })
        .collect();
    Some((pixels, w, h))
}

/// A widget's picture for the settings, at a scale: the pixels as red, green, blue, alpha, multiplied by the alpha,
/// with the width and the height. Smaller than the widget itself, it is drawn twice as large as asked and halved,
/// each pixel the mean of four, which keeps the thin lines and the small texts whole; as large or larger, it is the
/// widget as the desktop has it.
pub fn small(look: Look, content: &Content, scale: f32) -> Option<(Vec<u8>, u32, u32)> {
    if scale >= 1.0 {
        let mut drawn = unsafe { draw(look, content, scale, None)? };
        let (w, h) = (drawn.w as u32, drawn.h as u32);
        let pixels = drawn.pixels().as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        return Some((pixels, w, h));
    }
    let mut large = unsafe { draw(look, content, scale * 2.0, None)? };
    let (w, h) = (large.w / 2, large.h / 2);
    let stride = large.w as usize * 4;
    let pixels = large.pixels();
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h as usize {
        for x in 0..w as usize {
            let at = y * 2 * stride + x * 8;
            let mean = |channel: usize| {
                let sum = pixels[at + channel] as u32
                    + pixels[at + 4 + channel] as u32
                    + pixels[at + stride + channel] as u32
                    + pixels[at + stride + 4 + channel] as u32;
                ((sum + 2) / 4) as u8
            };
            out.extend([mean(2), mean(1), mean(0), mean(3)]);
        }
    }
    Some((out, w as u32, h as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::main_view::glyph;
    use crate::reading::DeviceKind;

    fn device(kind: DeviceKind, name: &str, level: i32, tone: Tone) -> Device {
        Device {
            glyph: glyph(kind),
            name: name.into(),
            level: format!("{level}%"),
            fill: level as f32 / 100.0,
            estimate: false,
            power: false,
            indeterminate: false,
            tone,
            connected: tone != Tone::Offline,
            detail: "2.4 GHz".into(),
            ago: String::new(),
        }
    }

    fn content(count: usize) -> Content {
        let all = vec![
            device(DeviceKind::Headset, "Razer Barracuda X", 37, Tone::Good),
            Device { power: true, ..device(DeviceKind::Mouse, "Attack Shark R3", 62, Tone::Charge) },
            Device { estimate: true, ..device(DeviceKind::Keyboard, "Rainy 75", 15, Tone::Warn) },
            device(DeviceKind::Headset, "AirPods Pro", 8, Tone::Bad),
            Device {
                ago: "2 h ago".into(),
                ..device(DeviceKind::Gamepad, "Xbox Wireless Controller", 80, Tone::Offline)
            },
            Device { ago: "5 h ago".into(), ..device(DeviceKind::Keyboard, "Logitech MX Keys", 64, Tone::Offline) },
        ];
        let devices: Vec<Device> = all.into_iter().take(count).collect();
        let places = |n: usize| (0..devices.len().min(n)).collect();
        Content {
            next: devices.iter().position(|d| d.tone == Tone::Bad).or(if devices.is_empty() { None } else { Some(0) }),
            four: places(4),
            six: places(6),
            devices,
            light: false,
            texts: Texts {
                charging: "Charging".into(),
                empty_title: "No devices".into(),
                empty_hint: "Connect a headset, a mouse or a keyboard".into(),
                none_online: "No devices connected right now".into(),
            },
        }
    }

    const LOOKS: [(Kind, Size); 5] = [
        (Kind::Next, Size::Small),
        (Kind::Rings, Size::Small),
        (Kind::Rings, Size::Medium),
        (Kind::Rings, Size::Large),
        (Kind::List, Size::Large),
    ];

    /// The tests here make many GDI objects and one counts them: one at a time, and not while the strip counts its own
    fn alone() -> std::sync::MutexGuard<'static, ()> {
        crate::win::GDI_TESTS.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// How many of a picture's pixels are a color, solid
    fn count(picture: &mut Picture, color: Rgb) -> usize {
        picture.pixels().as_chunks::<4>().0.iter().filter(|p| p[3] == 255 && (p[2], p[1], p[0]) == color).count()
    }

    #[test]
    fn every_widget_is_drawn_at_every_scale_with_round_corners() {
        let _one = alone();
        for (kind, size) in LOOKS {
            for scale in [1.0, 1.25, 1.5, 2.0] {
                let look = Look { kind, size, colorful: false, hover: false };
                let mut picture = unsafe { draw(look, &content(6), scale, None) }.expect("a picture");
                let (w, h) = extent(size);
                assert_eq!((picture.w, picture.h), ((w * scale).round() as i32, (h * scale).round() as i32));
                let (pw, ph) = (picture.w, picture.h);
                let alpha = |p: &mut Picture, x: i32, y: i32| p.pixels()[((y * pw + x) * 4 + 3) as usize];
                assert_eq!(alpha(&mut picture, 0, 0), 0, "{kind:?} {size:?} at {scale}: the corner is see-through");
                assert_eq!(alpha(&mut picture, pw / 2, ph - 3), 255, "{kind:?} {size:?} at {scale}: the card is solid");
                assert!(count(&mut picture, (0x20, 0x20, 0x20)) > (pw * ph / 3) as usize, "the window's color");
                assert!(count(&mut picture, (0xF3, 0xF3, 0xF3)) > 20, "{kind:?} {size:?} at {scale}: text is seen");
            }
        }
    }

    #[test]
    fn a_level_is_in_color_only_when_low_unless_the_widget_is_colorful() {
        let _one = alone();
        let (good, charge, bad) = ((0x6C, 0xCB, 0x5F), (0x60, 0xCD, 0xFF), (0xFF, 0x6B, 0x6B));
        for (kind, size) in LOOKS.into_iter().filter(|l| l.0 != Kind::Next) {
            let look = Look { kind, size, colorful: false, hover: false };
            let mut plain = unsafe { draw(look, &content(6), 2.0, None) }.unwrap();
            assert_eq!((count(&mut plain, good), count(&mut plain, charge)), (0, 0), "{kind:?} {size:?}");
            assert!(count(&mut plain, bad) > 20, "{kind:?} {size:?}: the critical level is red");
            let mut colorful = unsafe { draw(Look { colorful: true, ..look }, &content(6), 2.0, None) }.unwrap();
            assert!(count(&mut colorful, good) > 20 && count(&mut colorful, charge) > 20, "{kind:?} {size:?}");
        }
        // The one to charge next is the critical one
        let look = Look { kind: Kind::Next, size: Size::Small, colorful: false, hover: false };
        assert!(count(&mut unsafe { draw(look, &content(6), 2.0, None) }.unwrap(), bad) > 20);
    }

    #[test]
    fn light_windows_and_a_contrast_theme_have_their_own_colors() {
        let _one = alone();
        let look = Look { kind: Kind::Rings, size: Size::Medium, colorful: true, hover: false };
        let light = Content { light: true, ..content(6) };
        let mut picture = unsafe { draw(look, &light, 1.0, None) }.unwrap();
        assert!(count(&mut picture, (0xF3, 0xF3, 0xF3)) > 10_000, "the light window");
        assert!(count(&mut picture, (0x0F, 0x7B, 0x0F)) > 5, "the light theme's green");
        // A contrast theme: black and white alone, whatever the tones
        let mut contrast = unsafe { draw(look, &content(6), 1.0, Some(((0, 0, 0), (255, 255, 255)))) }.unwrap();
        let other = contrast
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] == 255 && !(p[0] == p[1] && p[1] == p[2]))
            .count();
        assert_eq!(other, 0, "no color but the theme's two and what is between them");
    }

    const WINDOW: Rgb = (0x20, 0x20, 0x20);
    const TRACK: Rgb = (0x40, 0x40, 0x40);

    /// A pixel's color
    fn at(picture: &mut Picture, (x, y): (i32, i32)) -> Rgb {
        let from = ((y * picture.w + x) * 4) as usize;
        let p = &picture.pixels()[from..from + 4];
        (p[2], p[1], p[0])
    }

    /// The left end of a ring's track, at 100%: the ring 62 across around a place (every level of the test's
    /// devices ends before it comes round to there)
    fn track(cx: f32, cy: f32) -> (i32, i32) {
        ((cx - 62.0 * 0.44).round() as i32, cy as i32)
    }

    /// A place on the track of the first device's ring or bar in each widget, at 100%, with six devices
    const FIRST: [(i32, i32); 5] = [(20, 44), (18, 45), (26, 63), (32, 73), (300, 57)];

    #[test]
    fn a_widget_without_devices_says_so() {
        let _one = alone();
        for ((kind, size), place) in LOOKS.into_iter().zip(FIRST) {
            let look = Look { kind, size, colorful: false, hover: false };
            let mut full = unsafe { draw(look, &content(6), 1.0, None) }.unwrap();
            assert_eq!(at(&mut full, place), TRACK, "{kind:?} {size:?}: the first device's ring or bar");
            let mut empty = unsafe { draw(look, &content(0), 1.0, None) }.unwrap();
            assert_eq!(at(&mut empty, place), WINDOW, "{kind:?} {size:?}: no ring, no bar");
            assert!(count(&mut empty, (0xF3, 0xF3, 0xF3)) > 20, "{kind:?} {size:?}: the title");
        }
        // Devices, none of them on the air: "Charge next" has nobody to name
        let off = Content { next: None, ..content(6) };
        let look = Look { kind: Kind::Next, size: Size::Small, colorful: false, hover: false };
        let mut nobody = unsafe { draw(look, &off, 1.0, None) }.unwrap();
        assert_eq!(at(&mut nobody, FIRST[0]), WINDOW);
        assert!(count(&mut nobody, (0xF3, 0xF3, 0xF3)) > 20, "it says that none is connected");
    }

    #[test]
    fn fewer_devices_than_places_are_drawn_too() {
        let _one = alone();
        let look = |kind, size| Look { kind, size, colorful: false, hover: false };
        // Medium rings: as many as there are devices, sharing the width
        for devices in 1..=4 {
            let mut picture = unsafe { draw(look(Kind::Rings, Size::Medium), &content(devices), 1.0, None) }.unwrap();
            let column = 316.0 / devices as f32;
            for ring in 0..devices {
                let place = track(14.0 + column * (ring as f32 + 0.5), 63.5);
                assert_eq!(at(&mut picture, place), TRACK, "{devices} devices: ring {ring}");
            }
        }
        // Small rings: one alone in the middle, two in one row, more in two
        let mut one = unsafe { draw(look(Kind::Rings, Size::Small), &content(1), 1.0, None) }.unwrap();
        assert_eq!((at(&mut one, track(84.0, 84.5)), at(&mut one, track(45.0, 45.5))), (TRACK, WINDOW));
        let mut two = unsafe { draw(look(Kind::Rings, Size::Small), &content(2), 1.0, None) }.unwrap();
        assert_eq!((at(&mut two, track(45.0, 84.5)), at(&mut two, track(123.0, 84.5))), (TRACK, TRACK));
        assert_eq!(at(&mut two, track(45.0, 45.5)), WINDOW);
        let mut three = unsafe { draw(look(Kind::Rings, Size::Small), &content(3), 1.0, None) }.unwrap();
        assert_eq!((at(&mut three, track(45.0, 123.5)), at(&mut three, track(123.0, 123.5))), (TRACK, WINDOW));
        // The list: a row with its bar for each device, and none after the last
        for devices in 1..=6 {
            let mut picture = unsafe { draw(look(Kind::List, Size::Large), &content(devices), 1.0, None) }.unwrap();
            for row in 0..6 {
                let wanted = if row < devices { TRACK } else { WINDOW };
                assert_eq!(at(&mut picture, (300, 57 + 53 * row as i32)), wanted, "{devices} devices: row {row}");
            }
        }
        // Large rings: three in a row, the second row only with a fourth device
        let mut three = unsafe { draw(look(Kind::Rings, Size::Large), &content(3), 1.0, None) }.unwrap();
        let top = (344.0 - 118.0) / 2.0;
        let large = |cx: f32, cy: f32| ((cx - 76.0 * 0.44).round() as i32, cy as i32);
        for ring in 0..3 {
            let place = large(12.0 + 320.0 / 3.0 * (ring as f32 + 0.5), top + 38.5);
            assert_eq!(at(&mut three, place), TRACK, "ring {ring}");
        }
    }

    #[test]
    fn the_small_picture_is_the_size_asked_for() {
        let _one = alone();
        let look = Look { kind: Kind::Rings, size: Size::Medium, colorful: false, hover: false };
        let (pixels, w, h) = small(look, &content(6), 0.4).unwrap();
        // Twice 0.4 of 344 x 168 is 275 x 134 pixels, halved
        assert_eq!((w, h), (137, 67));
        assert_eq!(pixels.len(), (w * h * 4) as usize);
        assert_eq!(&pixels[0..4], &[0, 0, 0, 0], "the corner is see-through");
    }

    #[test]
    fn drawing_leaves_no_gdi_objects_behind() {
        let _one = alone();
        use windows::Win32::System::Threading::{GetCurrentProcess, GetGuiResources, GR_GDIOBJECTS};
        let objects = || unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) };
        let all = || {
            for (kind, size) in LOOKS {
                let look = Look { kind, size, colorful: true, hover: false };
                drop(unsafe { draw(look, &content(6), 1.5, None) });
                drop(unsafe { draw(look, &content(0), 1.5, None) });
            }
        };
        // Once for what GDI keeps for itself after a first use
        all();
        let before = objects();
        for _ in 0..10 {
            all();
        }
        // A hundred pictures, each with its fonts: a leak would leave hundreds; the few are other tests' own
        assert!(objects() <= before + 8, "{before} GDI objects before, {} after", objects());
    }
}
