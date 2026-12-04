//! The desktop widgets (Settings > General > Desktop): the Mac's widgets on the Windows desktop - the device to
//! charge next, rings, a list - each a small window of the app's that lies on the desktop, behind every other
//! window, where the user put it.
//!
//! Windows gives an app no place for widgets on the desktop (its own Widgets Board takes packaged, signed apps
//! only, and shows cards, not pictures), so a widget is a window of the app's own: layered, with an alpha of its own
//! for every pixel (round corners over the wallpaper), never taking the focus, and there only when the user adds one.
//!
//! Each is OWNED by the window that holds the desktop's icons, not its child. Since Windows 11 24H2 that window has no
//! surface of its own, and a child of it is made, stands in front of the icons, and is never drawn (tried on 25H2
//! with examples/widget_probe). An owned window is drawn, and goes where its owner goes: "Show desktop" lifts the
//! desktop's window in front of all others and the widgets with it. When that ends the desktop goes back behind the
//! windows and the widgets are left in front of them, so they send themselves back: when another window comes to
//! the front, a few times shortly after (the desktop sinks a moment later than that is said, and windows that come
//! back later slip under them), and once a second for whatever else moved them.
//!
//! An owned window ties its thread's input to its owner's, as a child does: while one of the two threads is busy,
//! the other gets no mouse. So the widgets live on a thread of their own that does nothing else, as the taskbar strip
//! does (strip.rs). The desktop's window goes when Explorer starts again and takes the widgets with it; they are made
//! anew on the new one.

mod draw;
mod place;

pub use draw::{picture, small, Content, Device, Look, Texts};

use crate::loc::t;
use crate::settings::{DesktopWidget, WidgetSize as Size};
use place::Rect;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, GetSysColor, MonitorFromPoint, AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, COLOR_WINDOW,
    COLOR_WINDOWTEXT, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY, SYS_COLOR_INDEX,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Accessibility::{
    SetWinEventHook, UnhookWinEvent, HCF_HIGHCONTRASTON, HIGHCONTRASTW, HWINEVENTHOOK,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW,
    FindWindowExW, FindWindowW, GetClassNameW, GetCursorPos, GetMessageW, GetSystemMetrics, GetTopWindow, GetWindow,
    GetWindowLongPtrW, GetWindowRect, IsWindow, IsWindowVisible, KillTimer, LoadCursorW, PostMessageW, PostQuitMessage,
    RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow, SetTimer, SetWindowPos, SetWindowTextW, ShowWindow,
    SystemParametersInfoW, TrackPopupMenuEx, TranslateMessage, UpdateLayeredWindow, GWL_EXSTYLE, GW_HWNDNEXT,
    HWND_BOTTOM, IDC_ARROW, MA_NOACTIVATE, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG, SM_CXDRAG, SM_CYDRAG,
    SPI_GETHIGHCONTRAST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_SHOWNA,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, TPM_RETURNCMD, TPM_RIGHTBUTTON, ULW_ALPHA, WINEVENT_OUTOFCONTEXT, WM_APP,
    WM_CAPTURECHANGED, WM_DISPLAYCHANGE, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_NULL,
    WM_RBUTTONUP, WM_SETTINGCHANGE, WM_SYSCOLORCHANGE, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const CLASS: PCWSTR = w!("BatteryTrayWidget");
const WATCHER: PCWSTR = w!("BatteryTrayWidgets");
const WM_MOUSELEAVE: u32 = 0x02A3;
const EVENT_SYSTEM_FOREGROUND: u32 = 0x0003;
/// The app has something new for the widgets
const WAKE: u32 = WM_APP + 1;
/// The app is done with them
const END: u32 = WM_APP + 2;

const TICK: usize = 1;
/// After another window came to the front: is a widget in front of other windows now? Asked three times
const SOON: [(usize, u32); 3] = [(2, 60), (3, 250), (4, 700)];

/// How long the widgets' own word on where one stands counts over the app's: the app's answer to a move may still
/// be on its way when an older state of its arrives
const OWN_PLACE: Duration = Duration::from_secs(2);

const MENU_OPEN: u32 = 1;
const MENU_COLOR: u32 = 2;
const MENU_ADD: u32 = 3;
const MENU_REMOVE: u32 = 4;
const MENU_SIZES: [(u32, Size, &str); 3] =
    [(10, Size::Small, "widget.small"), (11, Size::Medium, "widget.medium"), (12, Size::Large, "widget.large")];

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(hwnd: HWND, attribute: u32, value: *const std::ffi::c_void, size: u32) -> i32;
    fn DwmGetWindowAttribute(hwnd: HWND, attribute: u32, value: *mut std::ffi::c_void, size: u32) -> i32;
}

/// Stays as it is while the user peeks at the desktop (Win+,), when the other windows turn to glass
const DWMWA_EXCLUDED_FROM_PEEK: u32 = 12;
/// Kept out of sight by the system though it counts as shown (another virtual desktop, an app put to sleep)
const DWMWA_CLOAKED: u32 = 14;

/// What the user did with a widget. Said on the widgets' thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// A click: the app opens its window
    Open,
    /// "Add a widget…" in a widget's menu: the app opens its window on the widgets' page
    Add,
    /// Put somewhere: dragged there, or given its first place
    Moved {
        index: usize,
        x: i32,
        y: i32,
    },
    Colorful {
        index: usize,
        on: bool,
    },
    Sized {
        index: usize,
        size: Size,
    },
    Removed {
        index: usize,
    },
}

struct Update {
    widgets: Vec<DesktopWidget>,
    content: Content,
    summary: String,
}

/// The widgets on the desktop, for as long as this is kept.
pub struct Widgets {
    watcher: isize,
    updates: Sender<Update>,
}

impl Widgets {
    /// Starts the widgets' thread. None when its window couldn't be made.
    pub fn new(on_action: impl Fn(Action) + Send + 'static) -> Option<Self> {
        let (updates, queue) = channel();
        let (made, watcher) = channel();
        let spawned = std::thread::Builder::new().name("widgets".into()).spawn(move || run(on_action, queue, made));
        if let Err(e) = spawned {
            crate::log::write(&format!("desktop widgets: no thread for them: {e}"));
            return None;
        }
        let watcher = watcher.recv().ok().flatten()?;
        Some(Widgets { watcher, updates })
    }

    /// The widgets the settings name, what they show, and what a screen reader is told of them.
    pub fn set(&self, widgets: &[DesktopWidget], content: Content, summary: &str) {
        let update = Update { widgets: widgets.to_vec(), content, summary: summary.to_string() };
        if self.updates.send(update).is_ok() {
            unsafe {
                let _ = PostMessageW(Some(HWND(self.watcher as *mut _)), WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

impl Drop for Widgets {
    fn drop(&mut self) {
        unsafe {
            let _ = PostMessageW(Some(HWND(self.watcher as *mut _)), END, WPARAM(0), LPARAM(0));
        }
    }
}

struct Item {
    widget: DesktopWidget,
    hwnd: HWND,
    scale: f32,
    hover: bool,
    /// What its window shows now: the look, the scale, which contents and colors
    drawn: Option<(Look, f32, u64)>,
    /// When the user last put it somewhere
    put: Option<Instant>,
    /// Where it stands for the time being, while the place the settings have for it is on no screen (a screen
    /// switched off, a game's other resolution). The settings keep its place: it goes back when the screen does.
    aside: Option<(i32, i32)>,
}

impl Item {
    fn new(widget: DesktopWidget) -> Self {
        Item { widget, hwnd: HWND::default(), scale: 1.0, hover: false, drawn: None, put: None, aside: None }
    }
}

struct Press {
    index: usize,
    /// Where the pointer was on the screen, and the widget
    pointer: POINT,
    origin: (i32, i32),
    dragged: bool,
}

struct State {
    watcher: HWND,
    /// The window that holds the desktop's icons, which owns the widgets
    host: HWND,
    items: Vec<Item>,
    content: Content,
    /// Counts the contents and the system's colors: a widget drawn for an older count is drawn again
    version: u64,
    contrast: Option<(draw::Rgb, draw::Rgb)>,
    summary: String,
    press: Option<Press>,
    on_action: Rc<dyn Fn(Action)>,
    updates: Receiver<Update>,
    hook: HWINEVENTHOOK,
    /// Explorer's word that its taskbar is there again
    taskbar_created: u32,
    /// A widget couldn't be made: said once
    refused: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// The state, unless a call from inside one of its own (moving a window sends it messages) has it already.
fn with<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_mut().map(f)))
}

fn run(on_action: impl Fn(Action) + 'static, updates: Receiver<Update>, made: Sender<Option<isize>>) {
    unsafe {
        let watcher = GetModuleHandleW(None).ok().and_then(|instance| {
            for (name, cursor) in
                [(CLASS, LoadCursorW(None, IDC_ARROW).unwrap_or_default()), (WATCHER, Default::default())]
            {
                let class = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(window_proc),
                    hInstance: instance.into(),
                    hCursor: cursor,
                    lpszClassName: name,
                    ..Default::default()
                };
                // Fails the second time, with the class already there
                RegisterClassExW(&class);
            }
            // A window of the desktop, never shown: the timers, the app's wake-ups and the system's news (another
            // scale, other colors, Explorer back) come to it, and a widget's menu is opened as its menu, so that no
            // widget comes to the front for it
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                WATCHER,
                w!("BatteryTray"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
            .ok()
        });
        let Some(watcher) = watcher else {
            let _ = made.send(None);
            return;
        };
        let hook = SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(on_foreground),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        let state = State {
            watcher,
            host: HWND::default(),
            items: Vec::new(),
            content: Content::default(),
            version: 0,
            contrast: contrast_colors(),
            summary: String::new(),
            press: None,
            on_action: Rc::new(on_action),
            updates,
            hook,
            taskbar_created: RegisterWindowMessageW(w!("TaskbarCreated")),
            refused: false,
        };
        STATE.with(|s| *s.borrow_mut() = Some(state));
        SetTimer(Some(watcher), TICK, 1000, None);
        let _ = made.send(Some(watcher.0 as isize));
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

/// Another window came to the front: the moment "Show desktop" ends, among others.
unsafe extern "system" fn on_foreground(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    with(|state| {
        state.keep_behind();
        for (timer, after) in SOON {
            SetTimer(Some(state.watcher), timer, after, None);
        }
    });
}

/// A contrast theme's own colors: its window and its text.
unsafe fn contrast_colors() -> Option<(draw::Rgb, draw::Rgb)> {
    let mut info = HIGHCONTRASTW { cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    let asked = SystemParametersInfoW(
        SPI_GETHIGHCONTRAST,
        info.cbSize,
        Some(&mut info as *mut HIGHCONTRASTW as *mut std::ffi::c_void),
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
    );
    if asked.is_err() || info.dwFlags.0 & HCF_HIGHCONTRASTON.0 == 0 {
        return None;
    }
    let color = |index: SYS_COLOR_INDEX| {
        let c = GetSysColor(index);
        (c as u8, (c >> 8) as u8, (c >> 16) as u8)
    };
    Some((color(COLOR_WINDOW), color(COLOR_WINDOWTEXT)))
}

/// The window that holds the desktop's icons. Since Windows 11 24H2 that is Progman; before, it is Progman until the
/// desktop was "raised" once, and a WorkerW from then on.
unsafe fn desktop_host() -> Option<HWND> {
    let icons = |host: HWND| FindWindowExW(Some(host), None, w!("SHELLDLL_DefView"), PCWSTR::null()).is_ok();
    if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null()) {
        if icons(progman) {
            return Some(progman);
        }
    }
    let mut worker: Option<HWND> = None;
    loop {
        let next = FindWindowExW(None, worker, w!("WorkerW"), PCWSTR::null()).ok()?;
        if icons(next) {
            return Some(next);
        }
        worker = Some(next);
    }
}

/// The screen's shown windows from the front one to the back one.
unsafe fn shown_windows() -> Vec<HWND> {
    let mut shown = Vec::new();
    let mut next = GetTopWindow(None).ok();
    while let Some(window) = next.filter(|w| !w.is_invalid()) {
        if IsWindowVisible(window).as_bool() {
            shown.push(window);
        }
        next = GetWindow(window, GW_HWNDNEXT).ok();
    }
    shown
}

unsafe fn rect_of(hwnd: HWND) -> Rect {
    let mut rect = RECT::default();
    let _ = GetWindowRect(hwnd, &mut rect);
    Rect { x: rect.left, y: rect.top, w: rect.right - rect.left, h: rect.bottom - rect.top }
}

/// A screen: its work area (without the taskbar) and its scale.
struct Screen {
    work: Rect,
    scale: f32,
}

unsafe fn screen(monitor: HMONITOR) -> Option<Screen> {
    if monitor.is_invalid() {
        return None;
    }
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(monitor, &mut info).as_bool() {
        return None;
    }
    let (mut dpi, mut other) = (96u32, 96u32);
    let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut other);
    let work = info.rcWork;
    Some(Screen {
        work: Rect { x: work.left, y: work.top, w: work.right - work.left, h: work.bottom - work.top },
        scale: dpi.max(96) as f32 / 96.0,
    })
}

/// The screen a point is on, if any.
unsafe fn screen_at((x, y): (i32, i32)) -> Option<Screen> {
    screen(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL))
}

unsafe fn primary_screen() -> Option<Screen> {
    screen(MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY))
}

/// A widget's size in pixels at a scale.
fn size_at(size: Size, scale: f32) -> (i32, i32) {
    let (w, h) = draw::extent(size);
    ((w * scale).round() as i32, (h * scale).round() as i32)
}

/// Other apps' windows that live on the desktop as the widgets do (a Rainmeter skin, another app's widget): shown
/// tool windows that aren't kept on top and cover less than half the screen. A new widget isn't put under one of
/// them.
unsafe fn dwellers(ours: &[HWND], host: HWND, work: Rect) -> Vec<Rect> {
    let mut found = Vec::new();
    for window in shown_windows() {
        if window == host || ours.contains(&window) {
            continue;
        }
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
        if style & WS_EX_TOOLWINDOW.0 == 0 || style & WS_EX_TOPMOST.0 != 0 {
            continue;
        }
        let mut cloaked = 0u32;
        let asked = DwmGetWindowAttribute(window, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
        if asked == 0 && cloaked != 0 {
            continue;
        }
        // One that covers half the screen or more is no widget: an overlay that is see-through all over (a
        // graphics driver's), which would leave no place free
        let rect = rect_of(window);
        let small = (rect.w as i64 * rect.h as i64) < (work.w as i64 * work.h as i64) / 2;
        if rect.w >= 40 && rect.h >= 40 && small && rect.meets(&work) {
            found.push(rect);
        }
    }
    found
}

impl State {
    fn index_of(&self, hwnd: HWND) -> Option<usize> {
        self.items.iter().position(|i| i.hwnd == hwnd)
    }

    fn say(&self, action: Action) {
        (self.on_action)(action);
    }

    /// The app's newest word: which widgets, and what they show.
    unsafe fn take(&mut self) {
        let mut newest = None;
        while let Ok(update) = self.updates.try_recv() {
            newest = Some(update);
        }
        let Some(update) = newest else { return };
        if update.content != self.content {
            self.content = update.content;
            self.version += 1;
        }
        self.summary = update.summary;
        // A widget that is the same at its place in the list keeps its window: one more on the desktop doesn't make
        // the others blink
        let pressed = self.press.as_ref().map(|p| p.index);
        let mut pressed_gone = false;
        let mut old = std::mem::take(&mut self.items).into_iter();
        for (index, widget) in update.widgets.into_iter().enumerate() {
            match old.next() {
                Some(mut item) if item.widget.kind == widget.kind && item.widget.size == widget.size => {
                    // Where the user has just put it, or is dragging it, counts over what the app still has
                    let own = pressed == Some(index) || item.put.is_some_and(|at| at.elapsed() < OWN_PLACE);
                    let place = (item.widget.x, item.widget.y);
                    item.widget = widget;
                    if own {
                        (item.widget.x, item.widget.y) = place;
                    }
                    self.items.push(item);
                }
                other => {
                    if let Some(item) = other {
                        pressed_gone |= pressed == Some(index);
                        if !item.hwnd.is_invalid() {
                            let _ = DestroyWindow(item.hwnd);
                        }
                    }
                    self.items.push(Item::new(widget));
                }
            }
        }
        for item in old {
            if !item.hwnd.is_invalid() {
                let _ = DestroyWindow(item.hwnd);
            }
        }
        if pressed.is_some_and(|index| pressed_gone || index >= self.items.len()) {
            self.press = None;
            let _ = ReleaseCapture();
        }
        self.settle();
    }

    /// The windows go, the widgets stay: they are made anew on the desktop's window as it is now.
    unsafe fn unmake(&mut self) {
        if self.press.take().is_some() {
            let _ = ReleaseCapture();
        }
        for item in &mut self.items {
            if !item.hwnd.is_invalid() {
                let _ = DestroyWindow(item.hwnd);
            }
            item.hwnd = HWND::default();
            item.drawn = None;
            item.hover = false;
        }
    }

    /// The icons are in another window than the one that owns the widgets: before Windows 11 24H2 they move from
    /// Progman to a WorkerW when the desktop is first "raised", and Progman stays. The widgets follow the icons, or
    /// they would be sent behind the window that draws the wallpaper.
    unsafe fn follow_desktop(&mut self) {
        if self.host.is_invalid() || self.items.is_empty() {
            return;
        }
        if let Some(host) = desktop_host().filter(|host| *host != self.host) {
            self.unmake();
            self.host = host;
        }
    }

    /// The widgets' windows go.
    unsafe fn clear(&mut self) {
        if self.press.take().is_some() {
            let _ = ReleaseCapture();
        }
        for item in self.items.drain(..) {
            if !item.hwnd.is_invalid() {
                let _ = DestroyWindow(item.hwnd);
            }
        }
    }

    /// Every widget where it belongs: on the desktop's window as it is now, at its place (a free one for a widget
    /// that has none, or whose place is on no screen any more), at its screen's scale, showing what there is to show.
    unsafe fn settle(&mut self) {
        if self.items.is_empty() {
            return;
        }
        if self.host.is_invalid() || !IsWindow(Some(self.host)).as_bool() {
            // Explorer started again (or isn't there yet): the old desktop took the widgets' windows with it
            self.host = desktop_host().unwrap_or_default();
        }
        if self.host.is_invalid() {
            return;
        }
        for index in 0..self.items.len() {
            if !self.items[index].hwnd.is_invalid() && !IsWindow(Some(self.items[index].hwnd)).as_bool() {
                self.items[index].hwnd = HWND::default();
                self.items[index].drawn = None;
            }
            // Under the pointer's drag it is where the pointer has it: it is put when the button is let go
            let dragged = self.press.as_ref().is_some_and(|p| p.index == index && p.dragged);
            if dragged && !self.items[index].hwnd.is_invalid() {
                self.show(index, None);
                continue;
            }
            let size = self.items[index].widget.size;
            // Its screen: the one its middle is on, as large as it is now (`released` goes by the same)
            let grown = self.items[index].scale;
            let screen_of = |(x, y): (i32, i32)| {
                let (w, h) = size_at(size, grown);
                screen_at((x + w / 2, y + h / 2)).map(|screen| (x, y, screen.scale))
            };
            let saved = self.items[index].widget.x.zip(self.items[index].widget.y);
            let (x, y, scale) = match saved.and_then(screen_of) {
                Some(placed) => {
                    self.items[index].aside = None;
                    placed
                }
                // No place yet, or a place that is on no screen now: a free one on the primary screen. The first
                // is the widget's from now on; the second only until its own is on a screen again.
                None => match self.items[index].aside.and_then(screen_of) {
                    Some(aside) => aside,
                    None => {
                        let Some(screen) = primary_screen() else { continue };
                        let mut taken: Vec<Rect> = self
                            .items
                            .iter()
                            .enumerate()
                            .filter(|(other, item)| *other != index && !item.hwnd.is_invalid())
                            .map(|(_, item)| rect_of(item.hwnd))
                            .collect();
                        let ours: Vec<HWND> = self.items.iter().map(|i| i.hwnd).collect();
                        taken.extend(dwellers(&ours, self.host, screen.work));
                        let (x, y) = place::free_place(size_at(size, screen.scale), &taken, screen.work, screen.scale);
                        if saved.is_some() {
                            self.items[index].aside = Some((x, y));
                        } else {
                            (self.items[index].widget.x, self.items[index].widget.y) = (Some(x), Some(y));
                            self.items[index].put = Some(Instant::now());
                            self.say(Action::Moved { index, x, y });
                        }
                        (x, y, screen.scale)
                    }
                },
            };
            self.items[index].scale = scale;
            if self.items[index].hwnd.is_invalid() && !self.make(index, x, y) {
                continue;
            }
            self.show(index, Some((x, y)));
        }
        self.keep_behind();
    }

    /// A widget's window on the desktop, still unseen. False when it couldn't be made.
    unsafe fn make(&mut self, index: usize, x: i32, y: i32) -> bool {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let (w, h) = size_at(self.items[index].widget.size, self.items[index].scale);
        let made = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            w!("BatteryTray"),
            WS_POPUP,
            x,
            y,
            w,
            h,
            Some(self.host),
            None,
            Some(instance.into()),
            None,
        );
        match made {
            Ok(hwnd) => {
                let yes = 1i32;
                DwmSetWindowAttribute(hwnd, DWMWA_EXCLUDED_FROM_PEEK, &yes as *const i32 as *const _, 4);
                self.items[index].hwnd = hwnd;
                self.items[index].drawn = None;
                true
            }
            Err(e) => {
                if !self.refused {
                    self.refused = true;
                    crate::log::write(&format!("desktop widgets: no window on the desktop: {e}"));
                }
                false
            }
        }
    }

    /// A widget drawn as it is now and given to its window, when that shows something else; moved to a place when
    /// one is told. A window that comes into sight for the first time is sent behind the others.
    unsafe fn show(&mut self, index: usize, at: Option<(i32, i32)>) {
        let (version, contrast) = (self.version, self.contrast);
        let item = &mut self.items[index];
        if item.hwnd.is_invalid() {
            return;
        }
        let look =
            Look { kind: item.widget.kind, size: item.widget.size, colorful: item.widget.colorful, hover: item.hover };
        let (w, h) = size_at(item.widget.size, item.scale);
        if let Some((x, y)) = at {
            let now = rect_of(item.hwnd);
            if (now.x, now.y, now.w, now.h) != (x, y, w, h) {
                let _ = SetWindowPos(item.hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
        let wanted = (look, item.scale, version);
        if item.drawn == Some(wanted) {
            return;
        }
        let Some(drawn) = draw::draw(look, &self.content, item.scale, contrast) else { return };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let (size, from) = (SIZE { cx: drawn.w, cy: drawn.h }, POINT::default());
        let put = UpdateLayeredWindow(
            item.hwnd,
            None,
            None,
            Some(&size),
            Some(drawn.dc),
            Some(&from),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        if put.is_err() {
            return;
        }
        let first = item.drawn.is_none();
        item.drawn = Some(wanted);
        let _ = SetWindowTextW(item.hwnd, PCWSTR(crate::win::wide(&self.summary).as_ptr()));
        if first {
            // Shown first: a window that comes into sight is put in front of the others, wherever it was before
            let _ = ShowWindow(item.hwnd, SW_SHOWNA);
            let _ = SetWindowPos(item.hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    /// The widgets stay right in front of the desktop's window. One that has another app's window between itself and
    /// the desktop is sent back - unless the desktop is lifted in front of the windows ("Show desktop"): then the
    /// widgets are where they belong.
    unsafe fn keep_behind(&mut self) {
        if self.items.is_empty() || self.host.is_invalid() {
            return;
        }
        let shown = shown_windows();
        let Some(desktop) = shown.iter().position(|w| *w == self.host) else { return };
        if desktop + 1 != shown.len() {
            return;
        }
        let ours: Vec<HWND> = self.items.iter().map(|i| i.hwnd).collect();
        for item in &self.items {
            let Some(own) = shown.iter().position(|w| *w == item.hwnd) else { continue };
            if shown[own + 1..desktop].iter().any(|w| !ours.contains(w)) {
                let _ =
                    SetWindowPos(item.hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
        }
    }

    /// The system's colors, a screen or its scale changed: everything is looked at again.
    unsafe fn refit(&mut self) {
        let contrast = contrast_colors();
        if contrast != self.contrast {
            self.contrast = contrast;
            self.version += 1;
        }
        self.settle();
    }

    unsafe fn pointer_moved(&mut self, hwnd: HWND) {
        let Some(index) = self.index_of(hwnd) else { return };
        if !self.items[index].hover {
            self.items[index].hover = true;
            let mut track = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut track);
            self.show(index, None);
        }
        let mut now = POINT::default();
        let _ = GetCursorPos(&mut now);
        let Some(press) = &mut self.press else { return };
        if press.index != index {
            return;
        }
        let (dx, dy) = (now.x - press.pointer.x, now.y - press.pointer.y);
        if !press.dragged && (dx.abs() > GetSystemMetrics(SM_CXDRAG) || dy.abs() > GetSystemMetrics(SM_CYDRAG)) {
            press.dragged = true;
        }
        if !press.dragged {
            return;
        }
        // Where the pointer takes it, drawn to the screen's edges and to the other widgets on the way
        let own = rect_of(hwnd);
        let moving = Rect { x: press.origin.0 + dx, y: press.origin.1 + dy, ..own };
        let (x, y) = match screen_at((now.x, now.y)) {
            Some(screen) => {
                let others: Vec<Rect> = self
                    .items
                    .iter()
                    .enumerate()
                    .filter(|(other, item)| *other != index && !item.hwnd.is_invalid())
                    .map(|(_, item)| rect_of(item.hwnd))
                    .collect();
                place::snap(moving, &others, screen.work, screen.scale)
            }
            None => (moving.x, moving.y),
        };
        let _ = SetWindowPos(hwnd, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
    }

    unsafe fn pressed(&mut self, hwnd: HWND) {
        let Some(index) = self.index_of(hwnd) else { return };
        let mut pointer = POINT::default();
        let _ = GetCursorPos(&mut pointer);
        let place = rect_of(hwnd);
        self.press = Some(Press { index, pointer, origin: (place.x, place.y), dragged: false });
        SetCapture(hwnd);
    }

    /// The button is up, or the mouse was taken away (Alt+Tab, another window's capture): a drag ends where the
    /// widget is, a press without one is a click when the button was let go over it.
    unsafe fn released(&mut self, click: bool) {
        let Some(press) = self.press.take() else { return };
        let _ = ReleaseCapture();
        let index = press.index;
        if index >= self.items.len() {
            return;
        }
        if press.dragged {
            let place = rect_of(self.items[index].hwnd);
            (self.items[index].widget.x, self.items[index].widget.y) = (Some(place.x), Some(place.y));
            self.items[index].put = Some(Instant::now());
            self.items[index].aside = None;
            // Another screen may have another scale
            if let Some(screen) = screen_at(place.middle()) {
                self.items[index].scale = screen.scale;
            }
            self.show(index, Some((place.x, place.y)));
            self.say(Action::Moved { index, x: place.x, y: place.y });
        } else if click {
            self.say(Action::Open);
        }
    }

    /// What was chosen in a widget's menu: done here at once, and said to the app, which keeps it.
    unsafe fn chosen(&mut self, index: usize, chosen: u32) {
        if index >= self.items.len() {
            return;
        }
        match chosen {
            MENU_OPEN => self.say(Action::Open),
            MENU_ADD => self.say(Action::Add),
            MENU_COLOR => {
                let on = !self.items[index].widget.colorful;
                self.items[index].widget.colorful = on;
                self.show(index, None);
                self.say(Action::Colorful { index, on });
            }
            MENU_REMOVE => {
                let item = self.items.remove(index);
                let _ = DestroyWindow(item.hwnd);
                self.say(Action::Removed { index });
            }
            other => {
                let Some(&(_, size, _)) = MENU_SIZES.iter().find(|s| s.0 == other) else { return };
                if size == self.items[index].widget.size {
                    return;
                }
                self.items[index].widget.size = size;
                self.say(Action::Sized { index, size });
                // Grown past its screen's edge: moved back inside
                let place = rect_of(self.items[index].hwnd);
                let (w, h) = size_at(size, self.items[index].scale);
                if let Some(screen) = screen_at(place.middle()) {
                    let (x, y) = place::kept_inside(Rect { w, h, ..place }, screen.work);
                    if (x, y) != (place.x, place.y) {
                        (self.items[index].widget.x, self.items[index].widget.y) = (Some(x), Some(y));
                        self.items[index].put = Some(Instant::now());
                        self.say(Action::Moved { index, x, y });
                    }
                    self.show(index, Some((x, y)));
                } else {
                    self.show(index, Some((place.x, place.y)));
                }
            }
        }
    }

    unsafe fn end(&mut self) {
        self.clear();
        let _ = KillTimer(Some(self.watcher), TICK);
        if !self.hook.is_invalid() {
            let _ = UnhookWinEvent(self.hook);
        }
        let _ = DestroyWindow(self.watcher);
        PostQuitMessage(0);
    }
}

/// A widget's menu at the pointer, opened as the watcher's (src/tray.rs shows the tray icon's the same way): what
/// was chosen, 0 for nothing. The state is let go while it is open.
unsafe fn menu(watcher: HWND, widget: &DesktopWidget) -> u32 {
    let Ok(menu) = CreatePopupMenu() else { return 0 };
    let row = |menu, flags, id: u32, key: &str| {
        let text = crate::win::wide(&t(key));
        let _ = AppendMenuW(menu, flags, id as usize, PCWSTR(text.as_ptr()));
    };
    let checked = |on: bool| if on { MF_STRING | MF_CHECKED } else { MF_STRING };
    row(menu, MF_STRING, MENU_OPEN, "widget.menu.open");
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    if widget.kind.sizes().len() > 1 {
        if let Ok(sizes) = CreatePopupMenu() {
            for (id, size, key) in MENU_SIZES {
                row(sizes, checked(size == widget.size), id, key);
            }
            let text = crate::win::wide(&t("widget.menu.size"));
            let _ = AppendMenuW(menu, MF_POPUP, sizes.0 as usize, PCWSTR(text.as_ptr()));
        }
    }
    row(menu, checked(widget.colorful), MENU_COLOR, "widget.menu.color");
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
    row(menu, MF_STRING, MENU_ADD, "widget.menu.add");
    row(menu, MF_STRING, MENU_REMOVE, "widget.menu.remove");
    let mut at = POINT::default();
    let _ = GetCursorPos(&mut at);
    // Without this the menu stays open when clicking elsewhere
    let _ = SetForegroundWindow(watcher);
    let chosen = TrackPopupMenuEx(menu, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, at.x, at.y, watcher, None);
    let _ = PostMessageW(Some(watcher), WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
    chosen.0 as u32
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            with(|state| state.pointer_moved(hwnd));
        }
        WM_MOUSELEAVE => {
            with(|state| {
                if let Some(index) = state.index_of(hwnd) {
                    state.items[index].hover = false;
                    state.show(index, None);
                }
            });
        }
        WM_LBUTTONDOWN => {
            with(|state| state.pressed(hwnd));
        }
        WM_LBUTTONUP => {
            with(|state| state.released(true));
        }
        WM_CAPTURECHANGED => {
            with(|state| state.released(false));
        }
        WM_RBUTTONUP => {
            let asked = with(|state| {
                let index = state.index_of(hwnd)?;
                Some((index, state.watcher, state.items[index].widget.clone()))
            });
            if let Some(Some((index, watcher, widget))) = asked {
                let chosen = menu(watcher, &widget);
                with(|state| {
                    // The same widget still: the app may have changed them while the menu was open
                    if state.items.get(index).is_some_and(|i| i.hwnd == hwnd) {
                        state.chosen(index, chosen);
                    }
                    state.keep_behind();
                });
            }
        }
        WAKE => {
            with(|state| state.take());
        }
        END => {
            let ended = with(|state| state.end());
            if ended.is_some() {
                STATE.with(|s| s.borrow_mut().take());
            }
        }
        WM_TIMER => {
            with(|state| match wparam.0 {
                TICK => {
                    state.follow_desktop();
                    // A widget's window gone with Explorer, or never made: made now; then their place
                    let gone = state.items.iter().any(|i| i.hwnd.is_invalid() || !IsWindow(Some(i.hwnd)).as_bool());
                    if gone {
                        state.settle();
                    } else {
                        state.keep_behind();
                    }
                }
                soon => {
                    let _ = KillTimer(Some(state.watcher), soon);
                    state.keep_behind();
                }
            });
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_SYSCOLORCHANGE => {
            with(|state| {
                if hwnd == state.watcher {
                    state.refit();
                }
            });
        }
        _ => {
            // Explorer is back with a new desktop
            let back = with(|state| msg == state.taskbar_created && hwnd == state.watcher).unwrap_or(false);
            if back {
                with(|state| {
                    state.host = HWND::default();
                    state.settle();
                });
            }
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

fn texts() -> Texts {
    Texts {
        charging: t("state.charging"),
        empty_title: t("widget.empty.title"),
        empty_hint: t("widget.empty.hint"),
        none_online: t("none.online"),
    }
}

/// What the widgets show for the app's devices (view::widget_view), in its language: under a device that is off,
/// why and since when, as the Mac's widgets say it (macos/Widget/Feed.swift: detail).
pub fn content(view: &crate::view::WidgetView, light: bool, now: chrono::DateTime<chrono::Local>) -> Content {
    let devices = view
        .devices
        .iter()
        .map(|d| {
            let ago = match d.seen {
                Some(seen) if !d.connected => crate::view::ago(seen, now),
                _ => String::new(),
            };
            let detail = match (ago.is_empty(), d.detail.is_empty()) {
                (true, _) => d.detail.clone(),
                (false, true) => ago.clone(),
                (false, false) => format!("{} · {ago}", d.detail),
            };
            Device {
                glyph: crate::main_view::glyph(d.kind),
                name: d.name.clone(),
                level: d.level_text.clone(),
                fill: d.fill,
                estimate: d.estimate,
                power: d.power,
                indeterminate: d.indeterminate,
                tone: d.tone,
                connected: d.connected,
                detail,
                ago,
            }
        })
        .collect();
    Content { devices, next: view.next, four: view.four.clone(), six: view.six.clone(), light, texts: texts() }
}

/// The devices of the app's pictures: what the settings' small pictures of the widgets show while the app has seen
/// no device of the user's (the Mac's widget gallery does the same, Feed.swift: sample).
pub fn sample(light: bool) -> Content {
    use crate::reading::DeviceKind;
    use crate::view::Tone;
    let device = |kind, name: &str, level: i32, tone: Tone, detail: String| Device {
        glyph: crate::main_view::glyph(kind),
        name: name.into(),
        level: format!("{level}%"),
        fill: level as f32 / 100.0,
        estimate: false,
        power: false,
        indeterminate: false,
        tone,
        connected: tone != Tone::Offline,
        detail,
        ago: String::new(),
    };
    let off = |kind, name: &str, level: i32, hours: i32| {
        let ago = crate::loc::tf("ago.hours", &[&hours]);
        Device {
            detail: format!("{} · {ago}", t("state.offline")),
            ago,
            ..device(kind, name, level, Tone::Offline, String::new())
        }
    };
    let charging = format!("{} · Bluetooth", t("state.charging"));
    let devices = vec![
        device(DeviceKind::Headset, "Razer Barracuda X", 37, Tone::Good, "Bluetooth".into()),
        Device { power: true, ..device(DeviceKind::Mouse, "Attack Shark R3", 62, Tone::Charge, charging) },
        Device {
            level: "≈15%".into(),
            estimate: true,
            ..device(DeviceKind::Keyboard, "Rainy 75", 15, Tone::Warn, "Bluetooth".into())
        },
        device(DeviceKind::Headset, "AirPods Pro", 8, Tone::Bad, "Bluetooth".into()),
        off(DeviceKind::Gamepad, "Xbox Wireless Controller", 80, 2),
        off(DeviceKind::Keyboard, "Logitech MX Keys", 64, 5),
    ];
    Content { devices, next: Some(3), four: vec![0, 1, 2, 3], six: (0..6).collect(), light, texts: texts() }
}

/// The desktop's window by its class, for the log.
pub fn desktop_class() -> String {
    unsafe {
        let Some(host) = desktop_host() else { return "-".into() };
        let mut name = [0u16; 64];
        let n = GetClassNameW(host, &mut name).max(0) as usize;
        String::from_utf16_lossy(&name[..n])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::{DeviceKind, DeviceReading};
    use crate::rows::DeviceRow;
    use crate::settings::AppSettings;
    use crate::view::{widget_view, Tone};

    #[test]
    fn a_device_that_is_off_says_why_and_since_when() {
        let now = chrono::Local::now();
        let on = DeviceReading {
            online: true,
            level: Some(37),
            ..DeviceReading::new("a", "Headset", DeviceKind::Headset, "2.4 GHz")
        };
        let seen = DeviceReading {
            online: true,
            level: Some(80),
            time: now - chrono::Duration::hours(2),
            ..DeviceReading::new("b", "Pad", DeviceKind::Gamepad, "Bluetooth")
        };
        let off = DeviceReading { online: false, ..seen.clone() };
        let rows = [
            DeviceRow { id: "a".into(), current: Some(on.clone()), last: Some(on), name: "Headset".into() },
            DeviceRow { id: "b".into(), current: Some(off), last: Some(seen), name: "Pad".into() },
        ];
        let shown = content(&widget_view(&rows, &AppSettings::default()), true, now);
        assert!(shown.light);
        assert_eq!((shown.next, &shown.four[..]), (Some(0), &[0, 1][..]));
        let [headset, pad] = &shown.devices[..] else { panic!("two devices") };
        // On the air: how it is connected, and nothing about when
        assert_eq!((headset.level.as_str(), headset.detail.as_str(), headset.ago.as_str()), ("37%", "2.4 GHz", ""));
        assert_eq!((headset.glyph, headset.connected, headset.tone), ("\u{E7F6}", true, Tone::Good));
        // Off: its last level, why, and how long ago that level was read
        assert_eq!((pad.level.as_str(), pad.connected, pad.tone), ("80%", false, Tone::Offline));
        assert_eq!((pad.detail.as_str(), pad.ago.as_str()), ("Not connected · 2 h ago", "2 h ago"));
    }

    #[test]
    fn the_sample_devices_fill_every_widget() {
        let shown = sample(false);
        assert_eq!((shown.devices.len(), shown.four.len(), shown.six.len()), (6, 4, 6));
        assert_eq!(shown.next.map(|i| shown.devices[i].tone), Some(Tone::Bad));
        assert!(shown.devices[4].ago.contains('2') && !shown.devices[4].connected);
    }
}
