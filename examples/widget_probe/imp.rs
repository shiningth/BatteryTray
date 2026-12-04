//! The desktop widgets without the app around them: `cargo run --example widget_probe -- [folder] [seconds]
//! [light|dark]`. With a folder ("-" for none) it first draws every widget to PNG files there, with the demo's
//! devices: each layout plain and colorful, in the dark and the light colors, at the primary screen's scale, and
//! what a widget says without devices. Then it puts the widgets on the real desktop for the seconds told (60 unless
//! told; 0: the pictures only): a medium "Rings" and a "Charge next" that find their own free places. They can be
//! dragged, and their menus work; what the app would be told is printed, and what the menu changes is done as the
//! app would do it. For looking at the widgets on a real desktop - behind the windows, through "Show desktop", beside
//! another app's desktop windows - with nothing installed.

use batterytray::main_view::glyph;
use batterytray::reading::DeviceKind;
use batterytray::settings::{DesktopWidget, WidgetKind, WidgetSize};
use batterytray::view::Tone;
use batterytray::widgets::{self, Action, Content, Device, Look, Texts, Widgets};
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

fn device(kind: DeviceKind, name: &str, level: i32, tone: Tone, detail: &str) -> Device {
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
        detail: detail.into(),
        ago: String::new(),
    }
}

/// The devices of the app's pictures, in the order of its list: a headset, a mouse on its cable, a keyboard below
/// its reminder level with a guessed level, earbuds at a critical level, and two that are off.
fn demo(light: bool, devices: usize) -> Content {
    let all = vec![
        device(DeviceKind::Headset, "Razer Barracuda X", 37, Tone::Good, "2.4 ГГц"),
        Device {
            power: true, ..device(DeviceKind::Mouse, "Attack Shark R3", 62, Tone::Charge, "Заряжается · кабель")
        },
        Device {
            level: "≈15%".into(),
            estimate: true,
            ..device(DeviceKind::Keyboard, "Rainy 75", 15, Tone::Warn, "2.4 ГГц")
        },
        device(DeviceKind::Headset, "AirPods Pro", 8, Tone::Bad, "Bluetooth"),
        Device {
            ago: "2 ч назад".into(),
            ..device(DeviceKind::Gamepad, "Xbox Wireless Controller", 80, Tone::Offline, "Нет связи · 2 ч назад")
        },
        Device {
            ago: "5 ч назад".into(),
            ..device(DeviceKind::Keyboard, "Logitech MX Keys", 64, Tone::Offline, "Нет связи · 5 ч назад")
        },
    ];
    let devices: Vec<Device> = all.into_iter().take(devices).collect();
    let first = |n: usize| (0..devices.len().min(n)).collect();
    Content {
        next: devices.iter().position(|d| d.tone == Tone::Bad).or(devices.iter().position(|d| d.connected)),
        four: first(4),
        six: first(6),
        devices,
        light,
        texts: Texts {
            charging: "Заряжается".into(),
            empty_title: "Нет устройств".into(),
            empty_hint: "Подключите наушники, мышь или клавиатуру".into(),
            none_online: "Сейчас ни одно устройство не на связи".into(),
        },
    }
}

fn save(folder: &Path, name: &str, look: Look, content: &Content, scale: f32) {
    let Some((pixels, w, h)) = widgets::picture(look, content, scale) else {
        eprintln!("{name}: no picture");
        return;
    };
    let file = folder.join(name);
    let written = std::fs::File::create(&file).map_err(|e| e.to_string()).and_then(|f| {
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(f), w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&pixels).map_err(|e| e.to_string())
    });
    match written {
        Ok(()) => println!("{} ({w}x{h})", file.display()),
        Err(e) => eprintln!("{}: {e}", file.display()),
    }
}

const LOOKS: [(&str, WidgetKind, WidgetSize); 5] = [
    ("next", WidgetKind::Next, WidgetSize::Small),
    ("rings-small", WidgetKind::Rings, WidgetSize::Small),
    ("rings-medium", WidgetKind::Rings, WidgetSize::Medium),
    ("rings-large", WidgetKind::Rings, WidgetSize::Large),
    ("list", WidgetKind::List, WidgetSize::Large),
];

pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let folder = args.first().filter(|f| f.as_str() != "-");
    let seconds: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(60);
    let light = args.get(2).map(String::as_str) == Some("light");
    let scale = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() }.max(96) as f32 / 96.0;
    if let Some(folder) = folder.map(Path::new) {
        let _ = std::fs::create_dir_all(folder);
        for (name, kind, size) in LOOKS {
            for (mode, light) in [("dark", false), ("light", true)] {
                for (tint, colorful) in [("", false), ("-colorful", true)] {
                    let look = Look { kind, size, colorful, hover: false };
                    save(folder, &format!("widget-{name}-{mode}{tint}.png"), look, &demo(light, 6), scale);
                }
            }
            let look = Look { kind, size, colorful: false, hover: false };
            save(folder, &format!("widget-{name}-three.png"), look, &demo(false, 3), scale);
            save(folder, &format!("widget-{name}-empty.png"), look, &demo(false, 0), scale);
        }
        let next = Look { kind: WidgetKind::Next, size: WidgetSize::Small, colorful: false, hover: false };
        save(folder, "widget-next-none-online.png", next, &Content { next: None, ..demo(false, 6) }, scale);
        save(
            folder,
            "widget-rings-medium-100.png",
            Look { kind: WidgetKind::Rings, size: WidgetSize::Medium, ..next },
            &demo(false, 6),
            1.0,
        );
    }
    if seconds == 0 {
        return;
    }
    println!("the desktop's window: {}", widgets::desktop_class());
    let (said, actions) = channel();
    let Some(shown) = Widgets::new(move |action| {
        let _ = said.send(action);
    }) else {
        eprintln!("the widgets couldn't be started");
        return;
    };
    let mut placed = vec![
        DesktopWidget::new(WidgetKind::Rings, WidgetSize::Medium),
        DesktopWidget::new(WidgetKind::Next, WidgetSize::Small),
    ];
    let content = demo(light, 6);
    shown.set(&placed, content.clone(), "BatteryTray");
    let end = Instant::now() + Duration::from_secs(seconds);
    while Instant::now() < end && !placed.is_empty() {
        let Ok(action) = actions.recv_timeout(Duration::from_millis(200)) else { continue };
        println!("{action:?}");
        // What the app does with it: the settings change, and the widgets are told the settings
        match action {
            Action::Open | Action::Add => continue,
            Action::Moved { index, x, y } => {
                if let Some(widget) = placed.get_mut(index) {
                    (widget.x, widget.y) = (Some(x), Some(y));
                }
            }
            Action::Colorful { index, on } => {
                if let Some(widget) = placed.get_mut(index) {
                    widget.colorful = on;
                }
            }
            Action::Sized { index, size } => {
                if let Some(widget) = placed.get_mut(index) {
                    widget.size = size;
                }
            }
            Action::Removed { index } => {
                if index < placed.len() {
                    placed.remove(index);
                }
            }
        }
        shown.set(&placed, content.clone(), "BatteryTray");
    }
    drop(shown);
    // The widgets' thread takes its windows away
    std::thread::sleep(Duration::from_millis(300));
}
