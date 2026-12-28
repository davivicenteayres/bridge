use std::io;
use std::ptr;

use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnableMenuItem, GetCursorPos, GetSystemMenu, HMENU, IsZoomed, MF_BYCOMMAND, MF_ENABLED,
    MF_GRAYED, PostMessageW, SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE,
    SetMenuDefaultItem, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_SYSCOMMAND,
};

const fn offered(maximized: bool) -> [(u32, bool); 6] {
    [
        (SC_RESTORE, maximized),
        (SC_MOVE, !maximized),
        (SC_SIZE, !maximized),
        (SC_MINIMIZE, true),
        (SC_MAXIMIZE, !maximized),
        (SC_CLOSE, true),
    ]
}

fn prepared(window: HWND) -> io::Result<HMENU> {
    // SAFETY: GetSystemMenu fails cleanly for a value that names no window; without the revert it only hands out the window's own menu.
    let menu = unsafe { GetSystemMenu(window, 0) };
    if menu.is_null() {
        return Err(io::Error::other("a janela não tem o menu do sistema"));
    }
    // SAFETY: IsZoomed only reads the state of the window, which was live a line above, and answers 0 if it is gone.
    let maximized = unsafe { IsZoomed(window) } != 0;
    for (item, on) in offered(maximized) {
        let state = if on { MF_ENABLED } else { MF_GRAYED };
        // SAFETY: `menu` is the window's system menu, and an item it does not have is a clean failure.
        unsafe { EnableMenuItem(menu, item, MF_BYCOMMAND | state) };
    }
    // SAFETY: the same menu; the last argument says the item is given by command, not by position.
    unsafe { SetMenuDefaultItem(menu, SC_CLOSE, 0) };
    Ok(menu)
}

pub fn open_system_menu(window: isize) -> io::Result<()> {
    let window = window as HWND;
    let menu = prepared(window)?;
    let mut at = POINT { x: 0, y: 0 };
    // SAFETY: `at` is a POINT on this frame.
    if unsafe { GetCursorPos(&mut at) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the menu and the window are live, the caller runs on the window's thread, and the rectangle may be null.
    let chosen = unsafe {
        TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            at.x,
            at.y,
            0,
            window,
            ptr::null(),
        )
    };
    let Ok(command) = WPARAM::try_from(chosen) else {
        return Ok(());
    };
    if command == 0 {
        return Ok(());
    }
    // SAFETY: PostMessageW only queues plain values, and fails cleanly if the window is gone.
    if unsafe { PostMessageW(window, WM_SYSCOMMAND, command, 0 as LPARAM) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetMenuState, WS_OVERLAPPEDWINDOW,
    };

    use super::*;

    struct Hidden(HWND);

    impl Drop for Hidden {
        fn drop(&mut self) {
            // SAFETY: the test window belongs to this thread and is destroyed once.
            unsafe { DestroyWindow(self.0) };
        }
    }

    fn hidden() -> Hidden {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: STATIC is a system class, `class` lives through the call, and a hidden top-level window needs no parent.
        let window = unsafe {
            CreateWindowExW(
                0,
                class.as_ptr(),
                ptr::null(),
                WS_OVERLAPPEDWINDOW,
                100,
                100,
                600,
                400,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        assert!(!window.is_null(), "{}", io::Error::last_os_error());
        Hidden(window)
    }

    #[test]
    fn a_window_that_is_not_maximized_offers_everything_but_restore() -> io::Result<()> {
        let window = hidden();
        let menu = prepared(window.0)?;
        for (item, on) in offered(false) {
            // SAFETY: `menu` belongs to the live test window.
            let state = unsafe { GetMenuState(menu, item, MF_BYCOMMAND) };
            assert_ne!(state, u32::MAX, "{item:#x}");
            assert_eq!(state & MF_GRAYED == 0, on, "{item:#x}");
        }
        assert_eq!(offered(false)[0], (SC_RESTORE, false));
        Ok(())
    }

    #[test]
    fn a_maximized_window_offers_restore_and_neither_move_size_nor_maximize() {
        let off: Vec<u32> = offered(true)
            .into_iter()
            .filter(|(_, on)| !on)
            .map(|(item, _)| item)
            .collect();
        assert_eq!(off, [SC_MOVE, SC_SIZE, SC_MAXIMIZE]);
    }

    #[test]
    fn a_window_that_is_gone_has_no_menu() {
        let window = hidden();
        let gone = window.0;
        drop(window);
        assert!(open_system_menu(gone as isize).is_err());
    }
}
