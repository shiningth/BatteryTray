//! AJAZZ mice on the JUXING (VID 363C) chipset, including the AJ200, T520, AJ139 V4, AJ139P, AJ159 V3 and
//! AJ135 V2 families (2.4 GHz receiver and USB cable).
//!
//! They talk on the vendor collection `FFA0:0002` using 64-byte numbered reports:
//!
//! ```text
//! request  0B <cmd> 00 00 ..    (0x13 = device info / battery, 0x14 = sleep state)
//! reply    0A <cmd> <len> 00 <payload..>
//! ```
//!
//! For `0x13` (GetInfo), the web driver (`ajazz.x.isparkchip.com`) reads:
//! - `r[4]`: mode (`2 | 3 | 6 | 7` wired, `0 | 1 | 4 | 5` wireless)
//! - `r[17]`: charging flag (`1` when charging, both on cable and on 2.4 GHz magnetic dock)
//! - `r[18]`: battery level in percent (`0..=100`)
//! - `r[20]`: wireless link flag (`1` when connected over 2.4 GHz)
//!
//! For `0x14` (GetSleep), `r[4] == 0` means asleep and non-zero means awake.
//!
//! Verified against live hardware (`363C:ED00`, AJAZZ AJ200P NL AI MC):
//!
//! ```text
//! > 0B 13 00 00 ..
//! < 0A 13 37 00 00 FE F6 98 CD E3 85 2B 01 2B 01 02 01 00 48 00 01 ..  (72%, wireless, not charging)
//! < 0A 13 37 00 00 FE F6 98 CD E3 85 2B 01 2B 01 02 01 01 60 00 01 ..  (96%, wireless, charging on dock)
//! > 0B 14 00 00 ..
//! < 0A 14 03 00 01 ..                                                 (awake)
//! ```

use super::{
    group_by, hex_trimmed as hex, no_link_reason, one_per_id, receiver_name, remaining_ms, secs, ClearOnDrop, Provider,
};
use crate::hid::{self, HidDevice, HidInfo};
use crate::loc::{t, tf};
use crate::log;
use crate::monitor::{no_push, Pusher};
use crate::reading::{DeviceKind, DeviceReading};
use crate::sys;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const VID: u16 = 0x363C;
const VENDOR_PAGE: u16 = 0xFFA0;
const VENDOR_USAGE: u16 = 0x0002;
const OUTPUT_REPORT_ID: u8 = 0x0B;
const INPUT_REPORT_ID: u8 = 0x0A;
const CMD_EVENT: u8 = 0x12;
const CMD_INFO: u8 = 0x13;
const CMD_SLEEP: u8 = 0x14;
const EVENT_BATTERY: u8 = 0xC4;
const EVENT_SLEEP: u8 = 0xC6;
const EVENT_LINK: u8 = 0xC7;
const REPORT_LENGTH: usize = 64;
const TIMEOUT_MS: u64 = 700;

/// Non-mouse `363C` devices that also expose `FFA0:0002`.
const EXCLUDED_PIDS: &[u16] = &[0xED20]; // AJAZZ K203 USB SMALL KEYBOARD

struct Model {
    id: &'static str,
    name: &'static str,
    wired: Option<u16>,
    dongles: &'static [u16],
}

static MODELS: &[Model] = &[
    Model { id: "ajazz-juxing:t520-3311", name: "AJAZZ T520 3311", wired: Some(0xED01), dongles: &[0xED02] },
    Model { id: "ajazz-juxing:t520-3955", name: "AJAZZ T520 3955", wired: Some(0xED50), dongles: &[0xED51] },
    Model { id: "ajazz-juxing:aj200-3311", name: "AJAZZ AJ200 3311", wired: Some(0xED03), dongles: &[0xED05] },
    Model { id: "ajazz-juxing:aj200p-mc", name: "AJAZZ AJ200P NL AI MC", wired: Some(0xED06), dongles: &[0xED00] },
    Model { id: "ajazz-juxing:aj200-3395", name: "AJAZZ AJ200 3395", wired: Some(0xED07), dongles: &[0xED08, 0xFC08] },
    Model { id: "ajazz-juxing:aj200-3950", name: "AJAZZ AJ200 3950", wired: Some(0xED09), dongles: &[0xED0A, 0xFC0A] },
    Model {
        id: "ajazz-juxing:aj200-3950-up",
        name: "AJAZZ AJ200 3950 Ultra+",
        wired: Some(0xED0B),
        dongles: &[0xED0C, 0xFC0C],
    },
    Model {
        id: "ajazz-juxing:aj200-master",
        name: "AJAZZ AJ200 3955 Master",
        wired: Some(0xED1B),
        dongles: &[0xED1C, 0xFC1C],
    },
    Model {
        id: "ajazz-juxing:aj200-ultra",
        name: "AJAZZ AJ200 3955 Ultra",
        wired: Some(0xED1D),
        dongles: &[0xED1E, 0xFC1E],
    },
    Model {
        id: "ajazz-juxing:aj200p-s-ultra",
        name: "AJAZZ AJ200P NL AI S Ultra",
        wired: Some(0xED25),
        dongles: &[0xED26, 0xFC26],
    },
    Model { id: "ajazz-juxing:aj139v4-3311", name: "AJAZZ AJ139 V4 3311", wired: Some(0xED52), dongles: &[0xED53] },
    Model { id: "ajazz-juxing:aj139v4-3315", name: "AJAZZ AJ139 V4 3315", wired: Some(0xED54), dongles: &[0xED55] },
    Model { id: "ajazz-juxing:aj139v4-3395", name: "AJAZZ AJ139 V4 3395", wired: Some(0xED56), dongles: &[0xED57] },
    Model { id: "ajazz-juxing:aj139v4-3950", name: "AJAZZ AJ139 V4 3950", wired: Some(0xED58), dongles: &[0xED59] },
    Model { id: "ajazz-juxing:aj139v4-3955", name: "AJAZZ AJ139 V4 3955", wired: Some(0xED5A), dongles: &[0xED5B] },
    Model {
        id: "ajazz-juxing:aj139v4-fw-3950",
        name: "AJAZZ AJ139 V4 Flywheel 3950",
        wired: Some(0xED5C),
        dongles: &[0xED5D],
    },
    Model {
        id: "ajazz-juxing:aj139v4-fw-3955",
        name: "AJAZZ AJ139 V4 Flywheel 3955",
        wired: Some(0xED5E),
        dongles: &[0xED5F],
    },
    Model { id: "ajazz-juxing:aj139p-3395", name: "AJAZZ AJ139P 3395", wired: Some(0xED0E), dongles: &[0xED0F] },
    Model { id: "ajazz-juxing:aj139p-3950", name: "AJAZZ AJ139P 3950", wired: Some(0xED10), dongles: &[0xED11] },
    Model { id: "ajazz-juxing:aj139pnl-3395", name: "AJAZZ AJ139P NL V3 Pro", wired: Some(0xED27), dongles: &[0xED28] },
    Model {
        id: "ajazz-juxing:aj139pnl-3950",
        name: "AJAZZ AJ139P NL V3 Ultra",
        wired: Some(0xED29),
        dongles: &[0xED2A],
    },
    Model { id: "ajazz-juxing:aj159v3-3315", name: "AJAZZ AJ159 V3", wired: Some(0xED21), dongles: &[0xED22] },
    Model { id: "ajazz-juxing:aj159sv3-3395", name: "AJAZZ AJ159S V3 Pro", wired: Some(0xED12), dongles: &[0xED13] },
    Model { id: "ajazz-juxing:aj159sv3-3950", name: "AJAZZ AJ159S V3 Ultra", wired: Some(0xED15), dongles: &[0xED16] },
    Model {
        id: "ajazz-juxing:aj159sv3-3955",
        name: "AJAZZ AJ159S V3 Ultra+",
        wired: Some(0xED17),
        dongles: &[0xED18],
    },
    Model { id: "ajazz-juxing:aj135v2-ultra", name: "AJAZZ AJ135 V2 Ultra", wired: Some(0xED2B), dongles: &[0xED2C] },
    Model { id: "ajazz-juxing:bow-mb163p", name: "BOW MB163P", wired: Some(0xEF01), dongles: &[0xEF02] },
];

/// Finds a known JUXING model by PID, returning `(model, is_cable)`.
fn model_for_pid(pid: u16) -> Option<(&'static Model, bool)> {
    MODELS.iter().find_map(|m| {
        if m.wired == Some(pid) {
            Some((m, true))
        } else if m.dongles.contains(&pid) {
            Some((m, false))
        } else {
            None
        }
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub level: i32,
    pub charging: bool,
    pub full_on_charger: bool,
    pub wired: bool,
}

pub struct AjazzJuxingProvider {
    push: Pusher,
    listeners: HashMap<String, EventListener>,
    logged: HashSet<String>,
}

impl Default for AjazzJuxingProvider {
    fn default() -> Self {
        Self { push: no_push(), listeners: HashMap::new(), logged: HashSet::new() }
    }
}

impl Provider for AjazzJuxingProvider {
    fn name(&self) -> &'static str {
        "AJAZZ JUXING"
    }

    fn set_pusher(&mut self, push: Pusher) {
        self.push = push;
    }

    fn poll(&mut self) -> Vec<DeviceReading> {
        let mut result = Vec::new();
        let mut active_paths = HashSet::new();
        let found = hid::enumerate(|v, p| v == VID && !EXCLUDED_PIDS.contains(&p));
        for ((vid, pid), collections) in group_by(found, |i| (i.vendor_id, i.product_id)) {
            let known = model_for_pid(pid);
            let vendor = collections.iter().find(|i| {
                i.usage_page == VENDOR_PAGE
                    && i.usage == VENDOR_USAGE
                    && i.output_length >= REPORT_LENGTH
                    && i.input_length >= REPORT_LENGTH
            });
            // Ignore unrelated 363C devices (e.g. keyboards on FFDF:0001) unless the PID is a known mouse.
            if known.is_none() && vendor.is_none() {
                continue;
            }
            if let Some(v) = vendor {
                active_paths.insert(v.path.clone());
                if !self.listeners.get(&v.path).is_some_and(EventListener::running) {
                    self.listeners.insert(v.path.clone(), EventListener::start(v.clone(), self.push.clone()));
                }
            }
            let mut trace = Vec::new();
            let mut battery = None;
            let mut error = None;
            match vendor {
                None => error = Some(t(no_link_reason(&collections))),
                Some(v) => match self.query(v, known.map(|(_, cable)| !cable), &mut trace) {
                    Ok(b) => battery = b,
                    Err(e) => {
                        trace.push(format!("error: {e}"));
                        error = Some(tf("d.error", &[&e]));
                    }
                },
            }
            let product = vendor
                .and_then(|v| v.product.as_deref())
                .or_else(|| collections.iter().find_map(|i| i.product.as_deref()));
            self.log_once((vid, pid), &collections, vendor, product, &trace, battery.is_some());

            let (id, name, cable) = match known {
                Some((m, cable)) => (m.id.to_string(), m.name.to_string(), cable),
                None => (
                    format!("ajazz-juxing:{pid:04x}"),
                    receiver_name::mouse(product, Some("AJAZZ Mouse")),
                    battery.is_some_and(|b| b.wired),
                ),
            };
            result.push(DeviceReading {
                online: battery.is_some(),
                level: battery.map(|b| b.level),
                charging: battery.is_some_and(|b| b.charging),
                full_on_charger: battery.is_some_and(|b| b.full_on_charger),
                detail: if battery.is_none() { Some(error.unwrap_or_else(|| t("d.asleep"))) } else { None },
                ..DeviceReading::new(id, name, DeviceKind::Mouse, t(if cable { "via.cable" } else { "via.24" }))
            });
        }
        self.listeners.retain(|path, _| active_paths.contains(path));
        // A mouse charging on USB cable while its dongle stays plugged in shares one `id`: keep the online one.
        one_per_id(result, |r| r.online)
    }

    fn delay(&self, last: &[DeviceReading]) -> Duration {
        if last.is_empty() {
            secs(30)
        } else if last.iter().any(|r| r.online) {
            secs(3)
        } else {
            secs(5)
        }
    }
}

struct ListenerShared {
    stopped: AtomicBool,
    running: AtomicBool,
}

struct EventListener {
    shared: Arc<ListenerShared>,
}

impl Drop for EventListener {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::Relaxed);
    }
}

impl EventListener {
    fn start(info: HidInfo, changed: Pusher) -> Self {
        let shared = Arc::new(ListenerShared { stopped: AtomicBool::new(false), running: AtomicBool::new(true) });
        let s = shared.clone();
        let started =
            std::thread::Builder::new().name("AJAZZ JUXING events".into()).spawn(move || Self::listen(info, s, changed));
        if started.is_err() {
            shared.running.store(false, Ordering::Relaxed);
        }
        Self { shared }
    }

    fn running(&self) -> bool {
        self.shared.running.load(Ordering::Relaxed)
    }

    fn listen(info: HidInfo, shared: Arc<ListenerShared>, changed: Pusher) {
        let _running = ClearOnDrop(&shared.running);
        let _ = (|| -> sys::Result<()> {
            let dev = HidDevice::open_read_only(&info)?;
            while !shared.stopped.load(Ordering::Relaxed) {
                if let Some(r) = dev.read(1000)? {
                    if is_push_event(&r) {
                        changed();
                    }
                }
            }
            Ok(())
        })();
    }
}

pub fn is_push_event(r: &[u8]) -> bool {
    r.len() >= 5
        && r[0] == INPUT_REPORT_ID
        && r[1] == CMD_EVENT
        && matches!(r[3], EVENT_BATTERY | EVENT_SLEEP | EVENT_LINK)
}

impl AjazzJuxingProvider {
    fn query(
        &self,
        vendor: &HidInfo,
        is_dongle: Option<bool>,
        trace: &mut Vec<String>,
    ) -> sys::Result<Option<Battery>> {
        let dev = HidDevice::open(vendor)?;
        let Some(reply) = ask(&dev, &request(CMD_INFO), |r| is_reply(r, CMD_INFO), trace)? else {
            return Ok(None);
        };
        let Some(battery) = parse_info(&reply, is_dongle) else {
            return Ok(None);
        };
        if is_dongle.unwrap_or(!battery.wired)
            && ask(&dev, &request(CMD_SLEEP), |r| is_reply(r, CMD_SLEEP), trace)?
                .is_some_and(|r| parse_sleep(&r) == Some(true))
        {
            return Ok(None);
        }
        Ok(Some(battery))
    }

    fn log_once(
        &mut self,
        id: (u16, u16),
        collections: &[HidInfo],
        vendor: Option<&HidInfo>,
        product: Option<&str>,
        trace: &[String],
        online: bool,
    ) {
        let key = format!("{:04x}:{:04x}", id.0, id.1);
        if !self.logged.insert(format!("{key}{online}")) {
            return;
        }
        log::write(&format!(
            "AJAZZ JUXING {key}: found {}, {} HID collections, product \"{}\"",
            if online { "on" } else { "off" },
            collections.len(),
            product.unwrap_or_default()
        ));
        for info in collections {
            let role = if vendor.is_some_and(|v| v.path == info.path) { "asked" } else { "not used" };
            log::write(&format!("  mi={} {info}: {role}", info.interface_number()));
        }
        log::write(&format!("  {}", if trace.is_empty() { "nothing sent".into() } else { trace.join("  ") }));
    }
}

fn ask(
    dev: &HidDevice,
    request: &[u8],
    accepts_reply: impl Fn(&[u8]) -> bool,
    trace: &mut Vec<String>,
) -> sys::Result<Option<Vec<u8>>> {
    dev.flush();
    trace.push(format!("> {}", hex(request)));
    if !dev.write(request, TIMEOUT_MS as u32)? {
        trace.push("(not sent)".into());
        return Ok(None);
    }
    let deadline = Instant::now() + Duration::from_millis(TIMEOUT_MS);
    while Instant::now() < deadline {
        let Some(r) = dev.read(remaining_ms(deadline))? else {
            trace.push("< nothing".into());
            return Ok(None);
        };
        trace.push(format!("< {}", hex(&r)));
        if accepts_reply(&r) {
            return Ok(Some(r));
        }
    }
    Ok(None)
}

pub fn request(cmd: u8) -> Vec<u8> {
    let mut r = vec![0u8; REPORT_LENGTH];
    r[0] = OUTPUT_REPORT_ID;
    r[1] = cmd;
    r
}

fn is_reply(r: &[u8], cmd: u8) -> bool {
    r.get(0..2) == Some(&[INPUT_REPORT_ID, cmd]) && r.get(3) == Some(&0)
}

pub fn parse_info(r: &[u8], is_dongle: Option<bool>) -> Option<Battery> {
    if !is_reply(r, CMD_INFO) || r.len() < 21 {
        return None;
    }
    let wired = matches!(r[4], 2 | 3 | 6 | 7);
    let wireless_connected = r[20] == 1;
    let dongle = is_dongle.unwrap_or(!wired);
    if dongle && !wireless_connected {
        return None;
    }
    let level = i32::from(r[18]);
    let charging = r[17] == 1;
    let full_on_charger = charging && level >= 100;
    if level > 100 || (level == 0 && !charging) {
        return None;
    }
    Some(Battery { level, charging, full_on_charger, wired })
}

pub fn parse_sleep(r: &[u8]) -> Option<bool> {
    if !is_reply(r, CMD_SLEEP) || r.len() < 5 {
        return None;
    }
    Some(r[4] == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info_reply(mode: u8, charge: u8, level: u8, wireless_connected: u8) -> Vec<u8> {
        let mut r = vec![0u8; REPORT_LENGTH];
        r[0] = INPUT_REPORT_ID;
        r[1] = CMD_INFO;
        r[2] = 0x37;
        r[3] = 0x00;
        r[4] = mode;
        r[17] = charge;
        r[18] = level;
        r[20] = wireless_connected;
        r
    }

    #[test]
    fn builds_64_byte_requests() {
        let info = request(CMD_INFO);
        assert_eq!(info.len(), 64);
        assert_eq!(&info[..4], &[0x0B, 0x13, 0x00, 0x00]);
        assert!(info[4..].iter().all(|&b| b == 0));

        let sleep = request(CMD_SLEEP);
        assert_eq!(sleep.len(), 64);
        assert_eq!(&sleep[..4], &[0x0B, 0x14, 0x00, 0x00]);
    }

    #[test]
    fn parses_live_aj200p_wireless_capture() {
        let mut r = vec![0u8; REPORT_LENGTH];
        let prefix = [
            0x0A, 0x13, 0x37, 0x00, 0x00, 0xFE, 0xF6, 0x98, 0xCD, 0xE3, 0x85, 0x2B, 0x01, 0x2B, 0x01, 0x02, 0x01, 0x00,
            0x48, 0x00, 0x01,
        ];
        r[..prefix.len()].copy_from_slice(&prefix);
        assert_eq!(
            parse_info(&r, Some(true)),
            Some(Battery { level: 72, charging: false, full_on_charger: false, wired: false })
        );
    }

    #[test]
    fn parses_wired_charging_and_full() {
        assert_eq!(
            parse_info(&info_reply(2, 1, 65, 0), Some(false)),
            Some(Battery { level: 65, charging: true, full_on_charger: false, wired: true })
        );
        assert_eq!(
            parse_info(&info_reply(2, 1, 100, 0), Some(false)),
            Some(Battery { level: 100, charging: true, full_on_charger: true, wired: true })
        );
        assert_eq!(
            parse_info(&info_reply(2, 0, 88, 0), Some(false)),
            Some(Battery { level: 88, charging: false, full_on_charger: false, wired: true })
        );
    }

    #[test]
    fn parses_wireless_magnetic_dock_charging_and_rejects_disconnected_dongle() {
        let mut r = vec![0u8; REPORT_LENGTH];
        let prefix = [
            0x0A, 0x13, 0x37, 0x00, 0x00, 0xFE, 0xF6, 0x98, 0xCD, 0xE3, 0x85, 0x2B, 0x01, 0x2B, 0x01, 0x02, 0x01, 0x01,
            0x60, 0x00, 0x01,
        ];
        r[..prefix.len()].copy_from_slice(&prefix);
        assert_eq!(
            parse_info(&r, Some(true)),
            Some(Battery { level: 96, charging: true, full_on_charger: false, wired: false })
        );
        assert_eq!(
            parse_info(&info_reply(0, 1, 100, 1), Some(true)),
            Some(Battery { level: 100, charging: true, full_on_charger: true, wired: false })
        );
        assert_eq!(parse_info(&info_reply(0, 0, 80, 0), Some(true)), None);
    }

    #[test]
    fn rejects_invalid_or_out_of_range_info() {
        assert_eq!(parse_info(&info_reply(0, 0, 101, 1), Some(true)), None);
        assert_eq!(parse_info(&info_reply(0, 0, 0, 1), Some(true)), None);
        let mut bad_status = info_reply(0, 0, 50, 1);
        bad_status[3] = 1;
        assert_eq!(parse_info(&bad_status, Some(true)), None);
        assert_eq!(parse_info(&[0x0A, 0x13, 0x37, 0x00], Some(true)), None);
    }

    #[test]
    fn parses_sleep_reply() {
        let mut awake = vec![0u8; REPORT_LENGTH];
        awake[..5].copy_from_slice(&[0x0A, 0x14, 0x03, 0x00, 0x01]);
        assert_eq!(parse_sleep(&awake), Some(false));

        let mut asleep = vec![0u8; REPORT_LENGTH];
        asleep[..5].copy_from_slice(&[0x0A, 0x14, 0x03, 0x00, 0x00]);
        assert_eq!(parse_sleep(&asleep), Some(true));
        assert_eq!(parse_sleep(&[0x0A, 0x14, 0x03]), None);
    }

    #[test]
    fn pairs_dongle_and_wired_pids_and_excludes_keyboard() {
        let (dongle, d_cable) = model_for_pid(0xED00).unwrap();
        let (wired, w_cable) = model_for_pid(0xED06).unwrap();
        assert!(!d_cable);
        assert!(w_cable);
        assert_eq!(dongle.id, wired.id);
        assert_eq!(dongle.name, "AJAZZ AJ200P NL AI MC");
        assert!(EXCLUDED_PIDS.contains(&0xED20));
        assert!(model_for_pid(0xED20).is_none());
    }

    #[test]
    fn detects_spontaneous_push_events() {
        let mut ev = vec![0u8; REPORT_LENGTH];
        ev[0] = INPUT_REPORT_ID;
        ev[1] = CMD_EVENT;
        ev[3] = EVENT_BATTERY;
        assert!(is_push_event(&ev));
        ev[3] = EVENT_SLEEP;
        assert!(is_push_event(&ev));
        ev[3] = EVENT_LINK;
        assert!(is_push_event(&ev));
        ev[3] = 0xC1; // DPI change
        assert!(!is_push_event(&ev));
        assert!(!is_push_event(&info_reply(0, 1, 96, 1)));
        assert!(!is_push_event(&[0x0A, 0x12, 0x03, 0xC4]));
    }
}
