//! The system clipboard, for the thread that uses it.

use std::cell::RefCell;

use arboard::Clipboard;

thread_local! {
    // kept alive for the whole run, on Wayland the copied text lives in this object
    static CLIPBOARD: RefCell<Option<Clipboard>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut Clipboard) -> Option<T>) -> Option<T> {
    CLIPBOARD.with(|c| {
        let mut c = c.borrow_mut();
        if c.is_none() {
            *c = Clipboard::new().ok();
        }
        f(c.as_mut()?)
    })
}

/// The text on the clipboard.
pub fn get() -> Option<String> {
    with(|c| c.get_text().ok())
}

/// Puts text on the clipboard. False if there is no clipboard to use.
///
/// ```no_run
/// # use yoru::clipboard;
/// if clipboard::set("copied") {
///     println!("{:?}", clipboard::get());
/// }
/// ```
pub fn set(text: &str) -> bool {
    with(|c| c.set_text(text.to_string()).ok()).is_some()
}

/// A picture from the clipboard as width, height and RGBA bytes.
#[cfg(feature = "clipboard-image")]
pub fn get_image() -> Option<(u32, u32, Vec<u8>)> {
    with(|c| c.get_image().ok()).map(|i| (i.width as u32, i.height as u32, i.bytes.into_owned()))
}

/// Puts an RGBA picture on the clipboard. `rgba` must be `width * height * 4` bytes.
#[cfg(feature = "clipboard-image")]
pub fn set_image(width: u32, height: u32, rgba: &[u8]) -> bool {
    if rgba.len() != width as usize * height as usize * 4 {
        return false;
    }
    with(|c| {
        c.set_image(arboard::ImageData {
            width: width as usize,
            height: height as usize,
            bytes: rgba.into(),
        })
        .ok()
    })
    .is_some()
}
