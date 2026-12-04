//! HID on macOS, over IOKit declared by hand. IOKit hands a USB interface over as one device with one report
//! descriptor; Windows makes a collection of each of its top-level collections, and the providers are written for
//! those. So each device is split here into the collections Windows would list, named by paths of the form Windows
//! gives them - `\\?\hid#vid_046d&pid_c539&mi_02&col01#m&1000052a1&0&0000#{4d1e55b2-..}`, the "m&..." part being the
//! device's IORegistry entry ID - and each collection reads only its own input reports.
//!
//! Input reports arrive by callback on a run loop: every open device has a thread running one, and the reports go
//! into a queue of 32, as the Windows HID driver keeps them, which `read` waits on and `flush` empties. Writes are
//! asynchronous with a timeout, so a device that never takes an output report costs its timeout and no more - except
//! on Bluetooth LE, where an output report is sent as an element's value (see `Handle::set_value`).
//!
//! A device with a keyboard collection can only be opened with the user's "Input Monitoring" permission. Without it
//! its collections are listed as access denied, and nothing tries to open them: that would only bring up the
//! system's prompt at a moment the user didn't choose.

use super::descriptor::{self, Collection, Kind};
use super::{HidInfo, UsageValue};
use crate::mac::{self, CFTypeRef, Cf};
use crate::sys::{Error, Result};
use std::collections::VecDeque;
use std::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const INTERFACE_GUID: &str = "{4d1e55b2-f16f-11cf-88cb-001111000030}";
const BLUETOOTH_CLASSIC: &str = "{00001124-0000-1000-8000-00805f9b34fb}";
const BLUETOOTH_LE: &str = "{00001812-0000-1000-8000-00805f9b34fb}";
/// As many input reports as the Windows HID driver keeps for a reader by default.
const QUEUE: usize = 32;

const IO_RETURN_SUCCESS: i32 = 0;
const IO_RETURN_TIMEOUT: i32 = 0xE000_02D6_u32 as i32;
const IO_RETURN_ABORTED: i32 = 0xE000_02EB_u32 as i32;
const USB_TRANSACTION_TIMEOUT: i32 = 0xE000_4051_u32 as i32;
const IO_RETURN_UNSUPPORTED: i32 = 0xE000_02C7_u32 as i32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Transport {
    Usb,
    BluetoothClassic,
    BluetoothLe,
}

/// What a device's IORegistry entry says about it.
struct Device {
    entry_id: u64,
    vendor_id: u16,
    product_id: u16,
    vendor_source: u16,
    transport: Transport,
    /// The USB interface number, when the USB device has more than one interface (only then Windows names it)
    interface: Option<u8>,
    product: Option<String>,
    descriptor: descriptor::Descriptor,
}

impl Device {
    fn read(service: u32) -> Option<Self> {
        let number = |key: &str| property(service, key).and_then(|v| mac::number_of(v.0));
        let vendor_id = number("VendorID")? as u16;
        let product_id = number("ProductID").unwrap_or(0) as u16;
        let transport =
            transport_of(&property(service, "Transport").and_then(|v| mac::string_of(v.0)).unwrap_or_default());
        let mut entry_id = 0u64;
        unsafe { IORegistryEntryGetRegistryEntryID(service, &mut entry_id) };
        let raw = property(service, "ReportDescriptor").and_then(|v| mac::data_of(v.0)).unwrap_or_default();
        Some(Self {
            entry_id,
            vendor_id,
            product_id,
            vendor_source: number("VendorIDSource").filter(|&s| s == 1 || s == 2).unwrap_or(2) as u16,
            transport,
            interface: if transport == Transport::Usb { usb_interface(service) } else { None },
            product: property(service, "Product").and_then(|v| mac::string_of(v.0)).filter(|p| !p.is_empty()),
            descriptor: descriptor::parse(&raw),
        })
    }

    /// The path Windows would give collection `index`: the "&mi_" of a composite USB device, the "&col" of an
    /// interface with more than one collection, and the Bluetooth forms of the device part.
    fn path(&self, index: usize) -> String {
        let col = if self.descriptor.collections.len() > 1 { format!("&col{:02x}", index + 1) } else { String::new() };
        let (vid, pid) = (self.vendor_id, self.product_id);
        let device = match self.transport {
            Transport::Usb => {
                let mi = self.interface.map(|i| format!("&mi_{i:02x}")).unwrap_or_default();
                format!("vid_{vid:04x}&pid_{pid:04x}{mi}{col}")
            }
            Transport::BluetoothClassic => {
                format!("{BLUETOOTH_CLASSIC}_vid&{:04x}{vid:04x}_pid&{pid:04x}{col}", self.vendor_source)
            }
            Transport::BluetoothLe => {
                format!("{BLUETOOTH_LE}_dev_vid&{:02x}{vid:04x}_pid&{pid:04x}_rev&0000{col}", self.vendor_source)
            }
        };
        format!(r"\\?\hid#{device}#m&{:x}&0&{index:04x}#{INTERFACE_GUID}", self.entry_id)
    }

    /// A keyboard or keypad collection: opening the device needs "Input Monitoring".
    fn has_keyboard(&self) -> bool {
        self.descriptor.collections.iter().any(|c| c.usage_page == 0x01 && matches!(c.usage, 0x06 | 0x07))
    }

    fn info(&self, index: usize, denied: bool) -> HidInfo {
        let c = &self.descriptor.collections[index];
        let mut info = HidInfo {
            path: self.path(index),
            vendor_id: self.vendor_id,
            product_id: self.product_id,
            access_denied: denied,
            ..Default::default()
        };
        // As on Windows, a collection that can't be opened shows neither its name, its usage nor its lengths
        if !denied {
            info.product = self.product.clone();
            info.usage_page = c.usage_page;
            info.usage = c.usage;
            info.input_length = c.input_length;
            info.output_length = c.output_length;
            info.feature_length = c.feature_length;
            info.output_report_id = c.output_report_id;
        }
        info
    }
}

/// The transport a device's "Transport" property names. Bluetooth LE is written "Bluetooth Low Energy" by some
/// macOS versions and "BluetoothLowEnergy" by others (the SDK's kIOHIDTransportBluetoothLowEnergyValue): both are LE.
fn transport_of(name: &str) -> Transport {
    if !name.contains("Bluetooth") {
        return Transport::Usb;
    }
    let compact = name.replace(' ', "");
    if compact.contains("LowEnergy") || compact.contains("LE") {
        Transport::BluetoothLe
    } else {
        Transport::BluetoothClassic
    }
}

/// Every HID collection of the devices whose IDs `matches` accepts.
pub fn enumerate(matches: impl Fn(u16, u16) -> bool) -> Vec<HidInfo> {
    let mut result = Vec::new();
    let allowed = input_monitoring_allowed();
    let mut present = Vec::new();
    for service in services() {
        let mut entry_id = 0u64;
        unsafe { IORegistryEntryGetRegistryEntryID(service.0, &mut entry_id) };
        present.push(entry_id);
        let quick = |key: &str| property(service.0, key).and_then(|v| mac::number_of(v.0));
        let (Some(vid), pid) = (quick("VendorID"), quick("ProductID").unwrap_or(0)) else { continue };
        if !matches(vid as u16, pid as u16) {
            continue;
        }
        let Some(device) = Device::read(service.0) else { continue };
        let denied = device.has_keyboard() && !allowed;
        for index in 0..device.descriptor.collections.len() {
            result.push(device.info(index, denied));
        }
    }
    // The objects kept for devices that are gone (unplugged, or back under a new entry) won't be opened again
    mac::autoreleased(|| {
        SPARE.lock().unwrap_or_else(|e| e.into_inner()).retain(|kept| present.contains(&kept.entry_id))
    });
    result
}

/// Whether the user has given this app "Input Monitoring" (System Settings → Privacy & Security), which opening a
/// device with a keyboard collection needs.
pub fn input_monitoring_allowed() -> bool {
    const LISTEN_EVENT: u32 = 1;
    const GRANTED: u32 = 0;
    unsafe { IOHIDCheckAccess(LISTEN_EVENT) == GRANTED }
}

/// Asks for "Input Monitoring": the system's prompt the first time, and from then on its answer (the user changes it
/// in System Settings). True when it is given.
pub fn request_input_monitoring() -> bool {
    const LISTEN_EVENT: u32 = 1;
    unsafe { IOHIDRequestAccess(LISTEN_EVENT) }
}

/// An IORegistry object, released when dropped.
struct Object(u32);

impl Drop for Object {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe { IOObjectRelease(self.0) };
        }
    }
}

fn services() -> Vec<Object> {
    let mut list = Vec::new();
    unsafe {
        let mut iterator = 0u32;
        // The matching dictionary is consumed by the call
        if IOServiceGetMatchingServices(0, IOServiceMatching(c"IOHIDDevice".as_ptr()), &mut iterator) != 0 {
            return list;
        }
        let iterator = Object(iterator);
        loop {
            let service = IOIteratorNext(iterator.0);
            if service == 0 {
                break;
            }
            list.push(Object(service));
        }
    }
    list
}

fn property(entry: u32, key: &str) -> Option<Cf> {
    let key = Cf::string(key);
    Cf::new(unsafe { IORegistryEntryCreateCFProperty(entry, key.0, std::ptr::null(), 0) })
}

/// The interface number of a USB HID device whose USB device has more than one interface.
fn usb_interface(service: u32) -> Option<u8> {
    const RECURSIVELY: u32 = 1;
    const PARENTS: u32 = 2;
    let key = Cf::string("bInterfaceNumber");
    let number = Cf::new(unsafe {
        IORegistryEntrySearchCFProperty(service, c"IOService".as_ptr(), key.0, std::ptr::null(), RECURSIVELY | PARENTS)
    })
    .and_then(|v| mac::number_of(v.0))?;
    (usb_interface_count(service) > 1).then_some(number as u8)
}

/// How many interfaces the USB device above this entry has.
fn usb_interface_count(service: u32) -> usize {
    unsafe {
        let mut entry = Object(0);
        let mut current = service;
        // Up the service plane to the USB device
        for _ in 0..8 {
            let mut parent = 0u32;
            if IORegistryEntryGetParentEntry(current, c"IOService".as_ptr(), &mut parent) != 0 {
                return 0;
            }
            entry = Object(parent);
            current = parent;
            if IOObjectConformsTo(parent, c"IOUSBHostDevice".as_ptr()) != 0
                || IOObjectConformsTo(parent, c"IOUSBDevice".as_ptr()) != 0
            {
                break;
            }
        }
        let mut children = 0u32;
        if IORegistryEntryGetChildIterator(entry.0, c"IOService".as_ptr(), &mut children) != 0 {
            return 0;
        }
        let children = Object(children);
        let mut count = 0;
        loop {
            let child = IOIteratorNext(children.0);
            if child == 0 {
                break;
            }
            let child = Object(child);
            if IOObjectConformsTo(child.0, c"IOUSBHostInterface".as_ptr()) != 0
                || IOObjectConformsTo(child.0, c"IOUSBInterface".as_ptr()) != 0
            {
                count += 1;
            }
        }
        count
    }
}

/// The IORegistry entry ID and the collection index in a path this module wrote.
fn parse_path(path: &str) -> Option<(u64, usize)> {
    let part = path.split('#').nth(2)?;
    let mut fields = part.split('&');
    if fields.next()? != "m" {
        return None;
    }
    let entry_id = u64::from_str_radix(fields.next()?, 16).ok()?;
    let index = usize::from_str_radix(fields.nth(1)?, 16).ok()?;
    Some((entry_id, index))
}

/// IOHIDDevice objects closed again, by the registry entry they were made for, kept for the entry's next open. On
/// macOS 15 every IOHIDDevice that is opened keeps two Mach ports and a few KB inside IOKit for good, pool or not,
/// while one object opened and closed again and again keeps nothing (#67, measured on GitHub's runners; macOS 26 keeps
/// nothing either way). An object serves one open at a time: a second open of the entry meanwhile makes one of its
/// own, which is kept too.
static SPARE: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

/// A closed device object, for the registry entry it was made for, with its input callback's context.
struct Kept {
    entry_id: u64,
    // Dropped in this order: the object is released before what its callback was given
    device: Cf,
    input: Option<Box<Input>>,
}

/// What a device object's input report callback is given: the buffer IOKit copies each report into and the inbox of
/// the HidDevice that has the object now, if any. Registered once for the object and gone after it, because IOKit
/// can't take a callback off a device object again: IOHIDDeviceRegisterInputReportCallback without a callback looks
/// the one to remove up by a hash of everything it is given, the callback included, and finds nothing (IOKitUser,
/// hid.subproj/IOHIDDevice.c). The objects kept for their next open (SPARE) went on calling the callbacks of the
/// HidDevices closed before, into inboxes that were gone, and the app crashed after a while (2.4.7, #67).
struct Input {
    buffer: Box<[u8]>,
    inbox: Mutex<Option<Arc<Inbox>>>,
}

/// More than enough for every collection of every device open at once; past it the oldest go.
const SPARE_LIMIT: usize = 64;

/// The open IOHIDDevice of a path, with its descriptor.
struct Handle {
    device: CFTypeRef,
    entry_id: u64,
    uses_report_ids: bool,
    collection: Collection,
    /// None until a HidDevice first listens on the object
    input: Option<Box<Input>>,
}

unsafe impl Send for Handle {}

impl Handle {
    /// In an autorelease pool of its own, whatever thread opens it (see `HidDevice::open`).
    fn open(info: &HidInfo) -> Result<Self> {
        mac::autoreleased(|| Self::open_now(info))
    }

    fn open_now(info: &HidInfo) -> Result<Self> {
        let cannot =
            |code: u32| Error::with_message(code, format!("Cannot open {}: {}", info.path, mac::system_message(code)));
        let (entry_id, index) =
            parse_path(&info.path).ok_or_else(|| Error::other(format!("Cannot open {}", info.path)))?;
        if info.access_denied {
            return Err(cannot(0xE000_02E2)); // kIOReturnNotPermitted, what opening it would answer
        }
        unsafe {
            let service = Object(IOServiceGetMatchingService(0, IORegistryEntryIDMatching(entry_id)));
            if service.0 == 0 {
                return Err(cannot(0xE000_02C0)); // kIOReturnNoDevice: it went away
            }
            // The entry's object from before when there is one and it opens, else a new one
            let kept = {
                let mut spare = SPARE.lock().unwrap_or_else(|e| e.into_inner());
                let at = spare.iter().position(|kept| kept.entry_id == entry_id);
                at.map(|at| spare.remove(at))
            };
            let (device, input) = match kept.filter(|kept| IOHIDDeviceOpen(kept.device.0, 0) == IO_RETURN_SUCCESS) {
                Some(Kept { device, input, .. }) => (device, input),
                None => {
                    let device =
                        Cf::new(IOHIDDeviceCreate(std::ptr::null(), service.0)).ok_or_else(|| cannot(0xE000_02C0))?;
                    let status = IOHIDDeviceOpen(device.0, 0);
                    if status != IO_RETURN_SUCCESS {
                        return Err(cannot(status as u32));
                    }
                    (device, None)
                }
            };
            let raw =
                mac::data_of(IOHIDDeviceGetProperty(device.0, Cf::string("ReportDescriptor").0)).unwrap_or_default();
            let parsed = descriptor::parse(&raw);
            let (device, uses_report_ids) = (device.into_raw(), parsed.uses_report_ids);
            let Some(collection) = parsed.collections.get(index).cloned() else {
                // Closed and kept, as every handle is when it goes
                drop(Self { device, entry_id, uses_report_ids, collection: Collection::default(), input });
                return Err(cannot(0xE000_02C0));
            };
            Ok(Self { device, entry_id, uses_report_ids, collection, input })
        }
    }

    /// Has the object's input reports, of up to `size` bytes, go to `inbox` once the object is on a run loop. The
    /// callback is registered the first time only, and again with the same context when a collection's reports need
    /// a bigger buffer: IOKit then only takes the new buffer, as the callback it already has is the same.
    fn listen(&mut self, size: usize, inbox: &Arc<Inbox>) {
        let input = self.input.get_or_insert_with(|| Box::new(Input { buffer: Box::new([]), inbox: Mutex::new(None) }));
        if input.buffer.len() < size {
            // Not written to meanwhile: the object is on no run loop
            input.buffer = vec![0u8; size].into_boxed_slice();
            let buffer = input.buffer.as_mut_ptr();
            let context = &mut **input as *mut Input as *mut c_void;
            unsafe { IOHIDDeviceRegisterInputReportCallback(self.device, buffer, size as isize, on_input, context) };
        }
        *input.inbox.lock().unwrap_or_else(|e| e.into_inner()) = Some(inbox.clone());
    }

    /// Sends a report (its first byte the report ID, 0 when the device has none) synchronously.
    fn set(&self, kind: u32, report: &[u8]) -> bool {
        let (id, data) = split_id(report);
        unsafe { IOHIDDeviceSetReport(self.device, kind, id as isize, data.as_ptr(), data.len() as isize) == 0 }
    }

    /// Sends an output report (its first byte the report ID, 0 when the device has none) as the value of the one
    /// output element that spans its data; None when no element does. This is how a report reaches a Bluetooth LE
    /// device: there IOHIDDeviceSetReport answers success and sends nothing, while a value set on an output element
    /// has the HID system build the report and send it (found on Logitech mice, whose HID++ report is one element of
    /// 19 bytes, by Lazy Mouse: github.com/RRY/lazy-mouse, Sources/HIDPPKit/HIDPPTransport.swift). It is sent
    /// synchronously, as that project does: the call with a timeout is not known to work there.
    fn set_value(&self, report: &[u8]) -> Option<Result<bool>> {
        let (&id, data) = report.split_first()?;
        let elements = Cf::new(unsafe { IOHIDDeviceCopyMatchingElements(self.device, std::ptr::null(), 0) })?;
        let element = mac::items_of(elements.0).into_iter().find(|&e| unsafe {
            IOHIDElementGetType(e) == ELEMENT_OUTPUT
                && IOHIDElementGetReportID(e) == id as u32
                && IOHIDElementGetReportSize(e) as usize * IOHIDElementGetReportCount(e) as usize == data.len() * 8
        })?;
        let value = Cf::new(unsafe {
            IOHIDValueCreateWithBytes(std::ptr::null(), element, 0, data.as_ptr(), data.len() as isize)
        })?;
        Some(taken(unsafe { IOHIDDeviceSetValue(self.device, element, value.0) }))
    }

    /// Reads a report into a buffer of `length` bytes, its first byte the report ID as on Windows.
    fn get(&self, kind: u32, report_id: u8, length: usize) -> Option<Vec<u8>> {
        let mut buf = vec![0u8; length];
        buf[0] = report_id;
        // Without report IDs the device's data starts at the first byte, which on Windows is the zero ID
        let (skip, mut size) = if report_id == 0 { (1, length as isize - 1) } else { (0, length as isize) };
        let status = unsafe {
            IOHIDDeviceGetReport(self.device, kind, report_id as isize, buf.as_mut_ptr().add(skip), &mut size)
        };
        (status == IO_RETURN_SUCCESS).then_some(buf)
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // In a pool, as releasing a device object is too: the oldest kept one goes past the limit
        mac::autoreleased(|| {
            unsafe { IOHIDDeviceClose(self.device, 0) };
            // Reports go nowhere until the object's next HidDevice
            let input = self.input.take();
            if let Some(input) = &input {
                *input.inbox.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
            // Kept for the entry's next open rather than released (see SPARE)
            let mut spare = SPARE.lock().unwrap_or_else(|e| e.into_inner());
            if spare.len() >= SPARE_LIMIT {
                spare.remove(0);
            }
            spare.push(Kept { entry_id: self.entry_id, device: Cf(self.device), input });
        });
    }
}

/// The report ID and the bytes IOKit is given: without report IDs, the report without its leading zero.
fn split_id(report: &[u8]) -> (u8, &[u8]) {
    match report.first() {
        Some(0) | None => (0, report.get(1..).unwrap_or(&[])),
        Some(&id) => (id, report),
    }
}

/// What the run loop's callback shares with the readers.
struct Inbox {
    reports: Mutex<VecDeque<Vec<u8>>>,
    arrived: Condvar,
    /// The input report IDs of the collection (None: the descriptor has no report IDs, every report is its own)
    ids: Option<Vec<u8>>,
    length: usize,
}

impl Inbox {
    /// One input report from IOKit: kept when it belongs to the collection, as Windows would hand it over - the ID
    /// first (0 without report IDs), padded to the collection's input length.
    fn take(&self, report: &[u8]) {
        let mut buf = match &self.ids {
            Some(ids) => {
                if !report.first().is_some_and(|id| ids.contains(id)) {
                    return;
                }
                report.to_vec()
            }
            None => std::iter::once(0).chain(report.iter().copied()).collect(),
        };
        if buf.len() < self.length {
            buf.resize(self.length, 0);
        }
        let mut reports = self.reports.lock().unwrap_or_else(|e| e.into_inner());
        if reports.len() == QUEUE {
            reports.pop_front();
        }
        reports.push_back(buf);
        self.arrived.notify_all();
    }
}

extern "C" fn on_input(
    context: *mut c_void,
    result: i32,
    _sender: *mut c_void,
    _kind: u32,
    _report_id: u32,
    report: *mut u8,
    length: isize,
) {
    if result != IO_RETURN_SUCCESS || report.is_null() || length <= 0 {
        return;
    }
    // The context is the device object's Input, which lives as long as the object
    let input = unsafe { &*(context as *const Input) };
    let inbox = input.inbox.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(inbox) = inbox {
        inbox.take(unsafe { std::slice::from_raw_parts(report, length as usize) });
    }
}

/// The thread whose run loop the device's callbacks run on. It is stopped through a source of its own: a signal stays
/// pending until the loop next runs, so a stop that comes between two runs isn't lost (CFRunLoopStop would be), and
/// the loop, which only its thread keeps alive, is held here until the thread has ended.
struct RunLoop {
    run_loop: usize,
    wake: usize,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

extern "C" fn woken(_info: *const c_void) {}

impl RunLoop {
    fn start(device: usize) -> Option<Self> {
        let mut context = SourceContext { version: 0, perform: Some(woken), ..SourceContext::default() };
        let wake = unsafe { CFRunLoopSourceCreate(std::ptr::null(), 0, &mut context) } as usize;
        if wake == 0 {
            return None;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (sender, receiver) = std::sync::mpsc::channel();
        let flag = stop.clone();
        // Everything in autorelease pools: a device a listener holds open keeps this thread for as long, and what the
        // HID framework leaves to the thread's pool (on scheduling, and perhaps with each report) would stay until then
        let thread = std::thread::Builder::new().name("hid input".into()).spawn(move || unsafe {
            let run_loop = mac::autoreleased(|| {
                let run_loop = CFRunLoopGetCurrent();
                mac::CFRetain(run_loop);
                CFRunLoopAddSource(run_loop, wake as CFTypeRef, kCFRunLoopDefaultMode);
                IOHIDDeviceScheduleWithRunLoop(device as CFTypeRef, run_loop, kCFRunLoopDefaultMode);
                run_loop
            });
            let _ = sender.send(run_loop as usize);
            // Back after each report or wake-up, to look at the flag
            while !flag.load(Ordering::Acquire) {
                mac::autoreleased(|| CFRunLoopRunInMode(kCFRunLoopDefaultMode, 1.0, 1));
            }
            mac::autoreleased(|| {
                IOHIDDeviceUnscheduleFromRunLoop(device as CFTypeRef, run_loop, kCFRunLoopDefaultMode);
                CFRunLoopRemoveSource(run_loop, wake as CFTypeRef, kCFRunLoopDefaultMode);
            });
        });
        let started = thread.ok().and_then(|thread| receiver.recv().ok().map(|run_loop| (thread, run_loop)));
        match started {
            Some((thread, run_loop)) => Some(Self { run_loop, wake, stop, thread: Some(thread) }),
            None => {
                unsafe { mac::CFRelease(wake as CFTypeRef) };
                None
            }
        }
    }
}

impl Drop for RunLoop {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        unsafe {
            CFRunLoopSourceSignal(self.wake as CFTypeRef);
            CFRunLoopWakeUp(self.run_loop as CFTypeRef);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        unsafe {
            mac::CFRelease(self.wake as CFTypeRef);
            mac::CFRelease(self.run_loop as CFTypeRef);
        }
    }
}

/// CFRunLoopSourceContext, version 0: only `perform` is used.
#[repr(C)]
#[derive(Default)]
struct SourceContext {
    version: isize,
    info: usize,
    retain: usize,
    release: usize,
    copy_description: usize,
    equal: usize,
    hash: usize,
    schedule: usize,
    cancel: usize,
    perform: Option<extern "C" fn(*const c_void)>,
}

/// Read/write handle to one HID collection.
pub struct HidDevice {
    pub info: HidInfo,
    // Dropped in this order: the run loop stops, so no callback comes, before the device closes
    _run_loop: RunLoop,
    handle: Handle,
    inbox: Arc<Inbox>,
}

impl HidDevice {
    /// Opens a collection. In an autorelease pool of its own, as the device's closing is: the HID framework leaves
    /// objects to the thread's pool here, and a listener opens on a thread of its own, outside any poll.
    pub fn open(info: &HidInfo) -> Result<Self> {
        mac::autoreleased(|| Self::open_now(info))
    }

    fn open_now(info: &HidInfo) -> Result<Self> {
        let mut handle = Handle::open(info)?;
        let inbox = Arc::new(Inbox {
            reports: Mutex::new(VecDeque::new()),
            arrived: Condvar::new(),
            ids: handle.uses_report_ids.then(|| handle.collection.input_ids.clone()),
            length: info.input_length,
        });
        let size = property_number(handle.device, "MaxInputReportSize").unwrap_or(0).max(info.input_length as i64 + 1);
        handle.listen(size.max(64) as usize, &inbox);
        let Some(run_loop) = RunLoop::start(handle.device as usize) else {
            return Err(Error::other(format!("Cannot open {}: no thread for its input", info.path)));
        };
        Ok(Self { info: info.clone(), _run_loop: run_loop, handle, inbox })
    }

    /// Only input reports (enough for devices that stream their state).
    pub fn open_read_only(info: &HidInfo) -> Result<Self> {
        Self::open(info)
    }

    /// For devices that only take feature reports.
    pub fn open_sync(info: &HidInfo) -> Result<Self> {
        Self::open(info)
    }

    /// Feature reports on a collection Windows holds exclusively; macOS holds none, so this is an ordinary open.
    pub fn open_features_only(info: &HidInfo) -> Result<Self> {
        Self::open(info)
    }

    pub fn flush(&self) {
        self.inbox.reports.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    /// Fetches an input report over the control pipe (GET_REPORT).
    pub fn get_input_report(&self, report_id: u8) -> Option<Vec<u8>> {
        if self.info.input_length == 0 {
            return None;
        }
        self.handle.get(INPUT, report_id, self.info.input_length)
    }

    pub fn set_feature(&self, report: &[u8]) -> bool {
        self.handle.set(FEATURE, report)
    }

    pub fn get_feature(&self, report_id: u8) -> Option<Vec<u8>> {
        self.get_feature_of(report_id, self.info.feature_length)
    }

    /// Reads a feature report into a buffer of `length` bytes: for a report shorter than the collection's longest
    /// one, on a device that refuses to be asked for more than the report has.
    pub fn get_feature_of(&self, report_id: u8, length: usize) -> Option<Vec<u8>> {
        if self.info.feature_length == 0 || length == 0 {
            return None;
        }
        self.handle.get(FEATURE, report_id, length)
    }

    /// Writes an output report padded to the collection's length; false when it wasn't taken in time.
    pub fn write(&self, report: &[u8], timeout_ms: u32) -> Result<bool> {
        if self.info.output_length == 0 {
            return Ok(false); // the collection takes no output reports
        }
        let mut buf = vec![0u8; self.info.output_length];
        let n = report.len().min(buf.len());
        buf[..n].copy_from_slice(&report[..n]);
        if self.info.path.contains(BLUETOOTH_LE) {
            if let Some(sent) = self.handle.set_value(&buf) {
                return sent;
            }
        }
        let (id, data) = split_id(&buf);
        let sent = Arc::new(Sent::default());
        // The callback's reference: given back by the callback, or kept for good if it never comes
        let context = Arc::into_raw(sent.clone()) as *mut c_void;
        let status = unsafe {
            IOHIDDeviceSetReportWithCallback(
                self.handle.device,
                OUTPUT,
                id as isize,
                data.as_ptr(),
                data.len() as isize,
                timeout_ms as f64 / 1000.0,
                on_sent,
                context,
            )
        };
        if status != IO_RETURN_SUCCESS {
            unsafe { drop(Arc::from_raw(context as *const Sent)) };
            if status == IO_RETURN_UNSUPPORTED {
                // A transport without asynchronous output: sent and waited for
                return Ok(self.handle.set(OUTPUT, &buf));
            }
            return Err(Error::os(status as u32));
        }
        // IOKit answers by the timeout it was given; a little longer for the callback to come round
        let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64 + 250);
        let mut result = sent.result.lock().unwrap_or_else(|e| e.into_inner());
        while result.is_none() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(false);
            }
            result = sent.done.wait_timeout(result, left).unwrap_or_else(|e| e.into_inner()).0;
        }
        taken(result.unwrap_or(IO_RETURN_TIMEOUT))
    }

    /// The next input report, or None on timeout.
    pub fn read(&self, timeout_ms: u32) -> Result<Option<Vec<u8>>> {
        if self.info.input_length == 0 {
            return Ok(None);
        }
        let deadline = Instant::now() + Duration::from_millis(timeout_ms as u64);
        let mut reports = self.inbox.reports.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if let Some(report) = reports.pop_front() {
                return Ok(Some(report));
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            reports = self.inbox.arrived.wait_timeout(reports, left).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
}

/// Whether a written output report was taken: one not taken in time comes back timed out, or aborted by the timeout
/// on some transports.
fn taken(status: i32) -> Result<bool> {
    match status {
        IO_RETURN_SUCCESS => Ok(true),
        IO_RETURN_TIMEOUT | IO_RETURN_ABORTED | USB_TRANSACTION_TIMEOUT => Ok(false),
        code => Err(Error::os(code as u32)),
    }
}

/// The answer to an asynchronous write.
#[derive(Default)]
struct Sent {
    result: Mutex<Option<i32>>,
    done: Condvar,
}

extern "C" fn on_sent(
    context: *mut c_void,
    result: i32,
    _sender: *mut c_void,
    _kind: u32,
    _report_id: u32,
    _report: *mut u8,
    _length: isize,
) {
    let sent = unsafe { Arc::from_raw(context as *const Sent) };
    *sent.result.lock().unwrap_or_else(|e| e.into_inner()) = Some(result);
    sent.done.notify_all();
}

fn property_number(device: CFTypeRef, key: &str) -> Option<i64> {
    let key = Cf::string(key);
    mac::number_of(unsafe { IOHIDDeviceGetProperty(device, key.0) })
}

/// The value of a feature report's field with this usage, and the field's logical range. The descriptor says
/// whether the collection has such a field before anything is opened.
pub fn feature_value(info: &HidInfo, usage_page: u16, usage: u16) -> Option<UsageValue> {
    let (entry_id, index) = parse_path(&info.path)?;
    if info.access_denied {
        return None;
    }
    let field = unsafe {
        let service = Object(IOServiceGetMatchingService(0, IORegistryEntryIDMatching(entry_id)));
        if service.0 == 0 {
            return None;
        }
        let raw = property(service.0, "ReportDescriptor").and_then(|v| mac::data_of(v.0))?;
        let parsed = descriptor::parse(&raw);
        let collection = parsed.collections.get(index)?;
        collection.fields.iter().find(|f| f.kind == Kind::Feature && f.bit_of(usage_page, usage).is_some())?.clone()
    };
    let bit = field.bit_of(usage_page, usage)?;
    let handle = Handle::open(info).ok()?;
    let report = handle.get(FEATURE, field.report_id, info.feature_length.max(1))?;
    let raw = descriptor::value_at(&report, bit, field.size)?;
    Some(UsageValue { raw, min: field.logical_min, max: field.logical_max })
}

const INPUT: u32 = 0;
const OUTPUT: u32 = 1;
const FEATURE: u32 = 2;
/// kIOHIDElementTypeOutput
const ELEMENT_OUTPUT: u32 = 129;

type ReportCallback = extern "C" fn(*mut c_void, i32, *mut c_void, u32, u32, *mut u8, isize);

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> CFTypeRef;
    fn IOServiceGetMatchingServices(main_port: u32, matching: CFTypeRef, iterator: *mut u32) -> i32;
    fn IOServiceGetMatchingService(main_port: u32, matching: CFTypeRef) -> u32;
    fn IORegistryEntryIDMatching(entry_id: u64) -> CFTypeRef;
    fn IOIteratorNext(iterator: u32) -> u32;
    fn IOObjectRelease(object: u32) -> i32;
    fn IOObjectConformsTo(object: u32, class_name: *const c_char) -> u32;
    fn IORegistryEntryGetRegistryEntryID(entry: u32, entry_id: *mut u64) -> i32;
    fn IORegistryEntryCreateCFProperty(entry: u32, key: CFTypeRef, allocator: CFTypeRef, options: u32) -> CFTypeRef;
    fn IORegistryEntrySearchCFProperty(
        entry: u32,
        plane: *const c_char,
        key: CFTypeRef,
        allocator: CFTypeRef,
        options: u32,
    ) -> CFTypeRef;
    fn IORegistryEntryGetParentEntry(entry: u32, plane: *const c_char, parent: *mut u32) -> i32;
    fn IORegistryEntryGetChildIterator(entry: u32, plane: *const c_char, iterator: *mut u32) -> i32;
    fn IOHIDDeviceCreate(allocator: CFTypeRef, service: u32) -> CFTypeRef;
    fn IOHIDDeviceOpen(device: CFTypeRef, options: u32) -> i32;
    fn IOHIDDeviceClose(device: CFTypeRef, options: u32) -> i32;
    fn IOHIDDeviceGetProperty(device: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
    fn IOHIDDeviceGetReport(device: CFTypeRef, kind: u32, report_id: isize, report: *mut u8, length: *mut isize)
        -> i32;
    fn IOHIDDeviceSetReport(device: CFTypeRef, kind: u32, report_id: isize, report: *const u8, length: isize) -> i32;
    fn IOHIDDeviceSetReportWithCallback(
        device: CFTypeRef,
        kind: u32,
        report_id: isize,
        report: *const u8,
        length: isize,
        timeout: f64,
        callback: ReportCallback,
        context: *mut c_void,
    ) -> i32;
    fn IOHIDDeviceCopyMatchingElements(device: CFTypeRef, matching: CFTypeRef, options: u32) -> CFTypeRef;
    fn IOHIDElementGetType(element: CFTypeRef) -> u32;
    fn IOHIDElementGetReportID(element: CFTypeRef) -> u32;
    fn IOHIDElementGetReportSize(element: CFTypeRef) -> u32;
    fn IOHIDElementGetReportCount(element: CFTypeRef) -> u32;
    fn IOHIDValueCreateWithBytes(
        allocator: CFTypeRef,
        element: CFTypeRef,
        timestamp: u64,
        bytes: *const u8,
        length: isize,
    ) -> CFTypeRef;
    fn IOHIDDeviceSetValue(device: CFTypeRef, element: CFTypeRef, value: CFTypeRef) -> i32;
    fn IOHIDDeviceRegisterInputReportCallback(
        device: CFTypeRef,
        report: *mut u8,
        length: isize,
        callback: ReportCallback,
        context: *mut c_void,
    );
    fn IOHIDDeviceScheduleWithRunLoop(device: CFTypeRef, run_loop: CFTypeRef, mode: CFTypeRef);
    fn IOHIDDeviceUnscheduleFromRunLoop(device: CFTypeRef, run_loop: CFTypeRef, mode: CFTypeRef);
    fn IOHIDCheckAccess(request: u32) -> u32;
    fn IOHIDRequestAccess(request: u32) -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFRunLoopDefaultMode: CFTypeRef;
    fn CFRunLoopGetCurrent() -> CFTypeRef;
    fn CFRunLoopRunInMode(mode: CFTypeRef, seconds: f64, return_after_source: u8) -> i32;
    fn CFRunLoopWakeUp(run_loop: CFTypeRef);
    fn CFRunLoopSourceCreate(allocator: CFTypeRef, order: isize, context: *mut SourceContext) -> CFTypeRef;
    fn CFRunLoopAddSource(run_loop: CFTypeRef, source: CFTypeRef, mode: CFTypeRef);
    fn CFRunLoopRemoveSource(run_loop: CFTypeRef, source: CFTypeRef, mode: CFTypeRef);
    fn CFRunLoopSourceSignal(source: CFTypeRef);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hid::{interface_number, parse_ids};

    fn device(transport: Transport, interface: Option<u8>, collections: usize) -> Device {
        Device {
            entry_id: 0x1000_052a1,
            vendor_id: 0x046D,
            product_id: 0xC539,
            vendor_source: 2,
            transport,
            interface,
            product: None,
            descriptor: descriptor::Descriptor {
                collections: vec![Collection::default(); collections],
                uses_report_ids: true,
            },
        }
    }

    /// The paths read back as Windows paths do: IDs, interface, transport, and what the providers group by.
    #[test]
    fn paths_in_the_windows_form() {
        let usb = device(Transport::Usb, Some(2), 3);
        let path = usb.path(1);
        assert_eq!(
            path,
            r"\\?\hid#vid_046d&pid_c539&mi_02&col02#m&1000052a1&0&0001#{4d1e55b2-f16f-11cf-88cb-001111000030}"
        );
        assert_eq!((parse_ids(&path), interface_number(&path)), (Some((0x046D, 0xC539)), 2));
        assert_eq!(parse_path(&path), Some((0x1000_052a1, 1)));
        // The collections of one interface share what the Logitech and ASUS providers group by
        let key = crate::providers::logitech::channel_key;
        assert_eq!(key(&usb.path(0)), key(&usb.path(2)));
        assert_eq!(crate::providers::devices::asus::instance(&usb.path(0)), "m&1000052a1&0");
        let single = device(Transport::Usb, None, 1).path(0);
        assert_eq!((single.contains("&col"), interface_number(&single)), (false, -1));

        let classic = device(Transport::BluetoothClassic, None, 1).path(0);
        let le = device(Transport::BluetoothLe, None, 2).path(1);
        for p in [&classic, &le] {
            let info = HidInfo { path: p.clone(), ..Default::default() };
            assert!(info.is_bluetooth(), "{p}");
            assert_eq!(parse_ids(p), Some((0x046D, 0xC539)), "{p}");
            assert_eq!(parse_path(p).map(|p| p.0), Some(0x1000_052a1), "{p}");
        }
        assert!(!HidInfo { path, ..Default::default() }.is_bluetooth());
    }

    #[test]
    fn transports_by_the_names_macos_gives_them() {
        assert_eq!(transport_of("USB"), Transport::Usb);
        assert_eq!(transport_of("SPI"), Transport::Usb);
        assert_eq!(transport_of("Bluetooth"), Transport::BluetoothClassic);
        assert_eq!(transport_of("Bluetooth Low Energy"), Transport::BluetoothLe);
        assert_eq!(transport_of("BluetoothLowEnergy"), Transport::BluetoothLe);
    }

    /// A Logitech mouse on Bluetooth LE is one device: its mouse and, in a collection of page 0xFF43, HID++ - only
    /// the long report 0x11, in and out. Split as Windows would, the HID++ collection is what the Logitech provider
    /// looks for, on the same channel as the mouse.
    #[test]
    fn a_logitech_mouse_on_bluetooth_le() {
        #[rustfmt::skip]
        let raw = [
            0x05, 0x01, 0x09, 0x02, 0xA1, 0x01, 0x85, 0x02, 0x09, 0x01, 0xA1, 0x00, // mouse, report 2
            0x05, 0x09, 0x19, 0x01, 0x29, 0x10, 0x15, 0x00, 0x25, 0x01, 0x95, 0x10, 0x75, 0x01, 0x81, 0x02,
            0x05, 0x01, 0x16, 0x01, 0xF8, 0x26, 0xFF, 0x07, 0x75, 0x0C, 0x95, 0x02, 0x09, 0x30, 0x09, 0x31, 0x81, 0x06,
            0xC0, 0xC0,
            0x06, 0x43, 0xFF, 0x0A, 0x02, 0x02, 0xA1, 0x01, 0x85, 0x11, 0x75, 0x08, 0x95, 0x13, // HID++, report 0x11
            0x15, 0x00, 0x26, 0xFF, 0x00, 0x09, 0x02, 0x81, 0x00, 0x09, 0x02, 0x91, 0x00, 0xC0,
        ];
        let mouse = Device {
            product_id: 0xB01D,
            descriptor: descriptor::parse(&raw),
            ..device(Transport::BluetoothLe, None, 0)
        };
        let infos: Vec<HidInfo> = (0..2).map(|i| mouse.info(i, false)).collect();
        let hidpp = &infos[1];
        assert_eq!((hidpp.usage_page, hidpp.input_length, hidpp.output_length), (0xFF43, 20, 20));
        assert!(hidpp.path.contains(BLUETOOTH_LE) && hidpp.is_bluetooth(), "{}", hidpp.path);
        assert_eq!(mouse.descriptor.collections[1].input_ids, [0x11]);
        let key = crate::providers::logitech::channel_key;
        assert_eq!(key(&infos[0].path), key(&hidpp.path));
    }

    #[test]
    fn reports_reach_the_collection_they_belong_to() {
        let inbox = |ids: Option<Vec<u8>>| Inbox {
            reports: Mutex::new(VecDeque::new()),
            arrived: Condvar::new(),
            ids,
            length: 8,
        };
        let numbered = inbox(Some(vec![0x10, 0x11]));
        numbered.take(&[0x10, 1, 2]);
        numbered.take(&[0x20, 1, 2]);
        numbered.take(&[0x11, 3]);
        let got: Vec<_> = numbered.reports.lock().unwrap().iter().cloned().collect();
        assert_eq!(got, [vec![0x10, 1, 2, 0, 0, 0, 0, 0], vec![0x11, 3, 0, 0, 0, 0, 0, 0]]);
        // Without report IDs the zero ID goes first, as Windows reads it
        let plain = inbox(None);
        plain.take(&[0xAA, 0xBB]);
        assert_eq!(plain.reports.lock().unwrap()[0], [0, 0xAA, 0xBB, 0, 0, 0, 0, 0]);
        // The oldest go when nobody reads
        for n in 0..40u8 {
            plain.take(&[n]);
        }
        let queue = plain.reports.lock().unwrap();
        assert_eq!((queue.len(), queue[0][1]), (QUEUE, 8));
    }

    #[test]
    fn report_ids_are_sent_as_iokit_takes_them() {
        assert_eq!(split_id(&[0, 1, 2]), (0, &[1u8, 2][..]));
        assert_eq!(split_id(&[0x10, 1, 2]), (0x10, &[0x10u8, 1, 2][..]));
    }

    /// The real thing, on this Mac: a collection is opened, read with a timeout, asked for a feature report and closed,
    /// again and again, without hanging or leaking a thread. `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn this_macs_devices_open_read_and_close() {
        let all = enumerate(|_, _| true);
        let readable = all.iter().filter(|i| !i.access_denied && i.usage_page >= 0xFF00 && i.input_length > 0);
        for info in readable.take(4) {
            for _ in 0..3 {
                let started = Instant::now();
                let dev = HidDevice::open(info).unwrap_or_else(|e| panic!("{info}: {e}"));
                let report = dev.read(150).unwrap();
                dev.flush();
                let feature = (info.feature_length > 0).then(|| dev.get_feature(0)).flatten();
                drop(dev);
                let took = started.elapsed();
                println!(
                    "{info}: read {:?}, feature {:?}, {took:?}",
                    report.map(|r| r.len()),
                    feature.map(|f| f.len())
                );
                assert!(took < Duration::from_secs(3), "{info} took {took:?}");
            }
        }
    }

    /// The real thing, on this Mac: a collection opened and closed again and again leaves nothing in the calling
    /// thread's autorelease pool - a provider's thread has none that is ever emptied (#67: the HID framework's objects
    /// piled up there, some 60 KB each time a receiver was opened) - and keeps no Mach ports (on macOS 15 each new
    /// device object kept two). The pool is the thread's own, so the tests running beside this one don't count.
    /// `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn opening_again_and_again_keeps_no_memory() {
        let all = enumerate(|_, _| true);
        let info = all
            .iter()
            .find(|i| !i.access_denied && i.input_length > 0 && HidDevice::open(i).is_ok())
            .expect("no HID collection this Mac lets a test open")
            .clone();
        let cycle = || {
            let dev = HidDevice::open(&info).unwrap();
            let _ = dev.read(5);
        };
        // Where the thread's pool has got to: a pool pushed and popped at once starts where the last object left is
        let top = || unsafe {
            let token = objc_autoreleasePoolPush();
            objc_autoreleasePoolPop(token);
            token as usize
        };
        let ports = || unsafe {
            let (mut names, mut names_count, mut types, mut types_count) = (0usize, 0u32, 0usize, 0u32);
            mach_port_names(mach_task_self_, &mut names, &mut names_count, &mut types, &mut types_count);
            vm_deallocate(mach_task_self_, names, names_count as usize * 4);
            vm_deallocate(mach_task_self_, types, types_count as usize * 4);
            names_count as i64
        };
        unsafe {
            // A pool under it all, so the thread's pool pages stay where they are while it is measured
            let outer = objc_autoreleasePoolPush();
            (0..10).for_each(|_| cycle());
            let before = (top(), ports());
            (0..100).for_each(|_| cycle());
            let after = (top(), ports());
            objc_autoreleasePoolPop(outer);
            let left = after.0 != before.0;
            let grown = after.1 - before.1;
            println!("{info}: objects left in the pool {left}, {grown} Mach ports more after 100 opens");
            // Other tests' threads open ports too, a few at a time
            assert!(!left && grown < 50, "{info}: objects left in the pool {left}, {grown} ports more");
        }
    }

    /// The real thing, on this Mac, with a collection that sends input reports by itself (a MacBook's lid angle
    /// sensor sends one about every second): a HidDevice closed gets nothing once its device object serves the next
    /// open. 2.4.7 went on calling the closed one's callback, into an inbox that was gone, and crashed after a while
    /// (#67): IOKit can't take a callback off. `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn a_closed_device_gets_no_reports() {
        let found =
            enumerate(|_, _| true).into_iter().filter(|i| !i.access_denied && i.input_length > 0).find_map(|info| {
                let dev = HidDevice::open(&info).ok()?;
                dev.read(1500).ok()??;
                Some((info, dev))
            });
        let (info, first) = found.expect("no HID collection on this Mac sends input reports by itself");
        let inbox = first.inbox.clone();
        drop(first);
        inbox.reports.lock().unwrap().clear();
        let next = HidDevice::open(&info).unwrap();
        for _ in 0..2 {
            assert!(next.read(3000).unwrap().is_some(), "{info}: no reports after opening again");
        }
        let got = inbox.reports.lock().unwrap().len();
        assert_eq!(got, 0, "{info}: the closed device got {got} reports");
    }

    #[link(name = "objc")]
    extern "C" {
        fn objc_autoreleasePoolPush() -> *mut c_void;
        fn objc_autoreleasePoolPop(token: *mut c_void);
    }

    extern "C" {
        static mach_task_self_: u32;
        fn mach_port_names(
            task: u32,
            names: *mut usize,
            count: *mut u32,
            types: *mut usize,
            types_count: *mut u32,
        ) -> i32;
        fn vm_deallocate(task: u32, address: usize, size: usize) -> i32;
    }

    /// The real thing, on this Mac: every HID device is listed with its collections, and none of them is opened.
    #[test]
    fn this_macs_devices() {
        let all = enumerate(|_, _| true);
        for info in &all {
            println!("{info} {}", info.path);
        }
        assert!(all.iter().all(|i| parse_path(&i.path).is_some() && parse_ids(&i.path).is_some()));
    }
}
