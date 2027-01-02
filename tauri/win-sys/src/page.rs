use std::io;
use std::ptr;

use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const OPENED: isize = 32;

pub fn open_page(url: &str) -> io::Result<()> {
    if !url.starts_with("https://") || url.contains('\0') {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    open(url)
}

pub fn open_notice_settings() -> io::Result<()> {
    open("ms-settings:notifications")
}

fn open(url: &str) -> io::Result<()> {
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let (verb, page) = (wide("open"), wide(url));
    // SAFETY: both strings end in a zero and outlive the call; the window, arguments and folder may be null.
    let answer = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            verb.as_ptr(),
            page.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if answer as isize > OPENED {
        return Ok(());
    }
    Err(io::Error::last_os_error())
}

#[cfg(test)]
mod tests {
    use super::open_page;

    #[test]
    fn only_a_web_page_is_opened() {
        for other in [
            "",
            "calc.exe",
            "http://ours.example",
            "file:///C:/",
            "https://a\0b",
        ] {
            assert!(open_page(other).is_err(), "{other}");
        }
    }
}
