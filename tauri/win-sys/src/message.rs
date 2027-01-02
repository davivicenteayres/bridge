use std::ptr::null_mut;

use windows_sys::Win32::UI::WindowsAndMessaging::{
    IDYES, MB_DEFBUTTON2, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_YESNO,
    MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MessageBoxW,
};

pub fn show_message(title: &str, text: &str) {
    message_box(title, text, MB_OK | MB_ICONINFORMATION);
}

pub fn says_yes(title: &str, text: &str) -> bool {
    message_box(title, text, MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) == IDYES
}

fn message_box(title: &str, text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let wide = |text: &str| -> Vec<u16> {
        text.encode_utf16()
            .filter(|unit| *unit != 0)
            .chain([0])
            .collect()
    };
    let (title, text) = (wide(title), wide(text));
    // SAFETY: a null owner is allowed, and both texts are NUL-terminated UTF-16 that outlives the call.
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            style | MB_SETFOREGROUND,
        )
    }
}
