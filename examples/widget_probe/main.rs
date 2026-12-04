//! The Windows app's desktop widgets, which only exist on Windows (macOS has WidgetKit): see imp.rs.

#[cfg(windows)]
mod imp;

fn main() {
    #[cfg(windows)]
    imp::main();
    #[cfg(not(windows))]
    eprintln!("widget_probe works with the Windows desktop; it runs on Windows");
}
