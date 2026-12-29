use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io;
use std::mem::size_of;
use std::ptr;
use std::rc::Rc;
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, RECT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{GetStockObject, HBRUSH, NULL_BRUSH};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, HTMAXBUTTON, HWND_TOP, IsWindow,
    RegisterClassExW, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, WM_NCDESTROY, WM_NCHITTEST,
    WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WNDCLASSEXW, WS_CHILD,
    WS_CLIPSIBLINGS, WS_VISIBLE,
};

use crate::snap_place::{ButtonPlace, place_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapEvent {
    Enter,
    Leave,
    Press,
    Click,
}

struct Watch {
    on_event: Box<dyn Fn(SnapEvent)>,
    hovering: Cell<bool>,
    pressing: Cell<bool>,
}

thread_local! {
    static WATCHES: RefCell<HashMap<isize, Rc<Watch>>> = RefCell::new(HashMap::new());
}

static REGISTERED: OnceLock<bool> = OnceLock::new();

fn class_name() -> Vec<u16> {
    "BridgeSnapOverlay\0".encode_utf16().collect()
}

fn watch_of(window: HWND) -> Option<Rc<Watch>> {
    WATCHES.with(|watches| watches.borrow().get(&(window as isize)).cloned())
}

fn forget(window: HWND) {
    WATCHES.with(|watches| watches.borrow_mut().remove(&(window as isize)));
}

fn track_leave(window: HWND) {
    let mut track = TRACKMOUSEEVENT {
        cbSize: u32::try_from(size_of::<TRACKMOUSEEVENT>()).unwrap_or(0),
        dwFlags: TME_LEAVE | TME_NONCLIENT,
        hwndTrack: window,
        dwHoverTime: 0,
    };
    // SAFETY: `track` is a TRACKMOUSEEVENT on this frame with cbSize set, naming the overlay that is handling a message now.
    unsafe { TrackMouseEvent(&mut track) };
}

fn heard(window: HWND, message: u32) -> Option<LRESULT> {
    if message == WM_NCHITTEST {
        return Some(HTMAXBUTTON as LRESULT);
    }
    if message == WM_NCDESTROY {
        forget(window);
        return None;
    }
    let watch = watch_of(window)?;
    let event = match message {
        WM_NCMOUSEMOVE => {
            if watch.hovering.replace(true) {
                return Some(0);
            }
            track_leave(window);
            SnapEvent::Enter
        }
        WM_NCMOUSELEAVE => {
            watch.pressing.set(false);
            if !watch.hovering.replace(false) {
                return Some(0);
            }
            SnapEvent::Leave
        }
        WM_NCLBUTTONDOWN => {
            watch.pressing.set(true);
            SnapEvent::Press
        }
        WM_NCLBUTTONUP => {
            if !watch.pressing.replace(false) {
                return Some(0);
            }
            SnapEvent::Click
        }
        _ => return None,
    };
    (watch.on_event)(event);
    Some(0)
}

unsafe extern "system" fn overlay_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if let Some(answer) = heard(window, message) {
        return answer;
    }
    // SAFETY: Windows called this procedure with these four values for one of our overlays, and they go on unchanged to the default procedure.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn registered() -> io::Result<()> {
    let ok = *REGISTERED.get_or_init(|| {
        let class = class_name();
        // SAFETY: a null name asks for the module of this process, which lives as long as the process.
        let instance = unsafe { GetModuleHandleW(ptr::null()) };
        // SAFETY: NULL_BRUSH is a stock object that is never freed.
        let brush = unsafe { GetStockObject(NULL_BRUSH) } as HBRUSH;
        let description = WNDCLASSEXW {
            cbSize: u32::try_from(size_of::<WNDCLASSEXW>()).unwrap_or(0),
            lpfnWndProc: Some(overlay_proc),
            hInstance: instance,
            hbrBackground: brush,
            lpszClassName: class.as_ptr(),
            ..WNDCLASSEXW::default()
        };
        // SAFETY: `description` is a WNDCLASSEXW on this frame with cbSize set; Windows copies the class name, which `class` keeps alive during the call.
        let atom = unsafe { RegisterClassExW(&description) };
        // SAFETY: GetLastError only reads this thread's last error.
        atom != 0 || unsafe { GetLastError() } == ERROR_CLASS_ALREADY_EXISTS
    });
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(
            "o Windows não registrou a classe do botão de maximizar",
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapOverlay {
    window: isize,
    parent: isize,
    place: ButtonPlace,
}

pub fn attach_snap_overlay(
    parent: isize,
    place: ButtonPlace,
    on_event: impl Fn(SnapEvent) + 'static,
) -> io::Result<SnapOverlay> {
    let owner = parent as HWND;
    // SAFETY: IsWindow accepts any value and only says whether it names a live window.
    if unsafe { IsWindow(owner) } == 0 {
        return Err(io::Error::from(io::ErrorKind::NotFound));
    }
    registered()?;
    let class = class_name();
    // SAFETY: a null name asks for the module of this process, which lives as long as the process.
    let instance = unsafe { GetModuleHandleW(ptr::null()) };
    // SAFETY: the class is registered above, `class` lives through the call, the title may be null, and `owner` names a live window that becomes the parent.
    let window = unsafe {
        CreateWindowExW(
            0,
            class.as_ptr(),
            ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            0,
            0,
            0,
            0,
            owner,
            ptr::null_mut(),
            instance,
            ptr::null(),
        )
    };
    if window.is_null() {
        return Err(io::Error::last_os_error());
    }
    WATCHES.with(|watches| {
        watches.borrow_mut().insert(
            window as isize,
            Rc::new(Watch {
                on_event: Box::new(on_event),
                hovering: Cell::new(false),
                pressing: Cell::new(false),
            }),
        )
    });
    let overlay = SnapOverlay {
        window: window as isize,
        parent,
        place,
    };
    overlay.fit()?;
    Ok(overlay)
}

impl SnapOverlay {
    pub const fn handle(&self) -> isize {
        self.window
    }

    pub fn fit(&self) -> io::Result<()> {
        let parent = self.parent as HWND;
        let mut client = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: `client` is a RECT on this frame; GetClientRect fails cleanly if the parent is gone.
        if unsafe { GetClientRect(parent, &mut client) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: GetDpiForWindow only reads the window's DPI, and answers 0 for a value that names no window.
        let dpi = unsafe { GetDpiForWindow(parent) };
        let spot = place_button(client.right - client.left, dpi, self.place);
        // SAFETY: SetWindowPos fails cleanly if the overlay is gone; HWND_TOP puts it above the page's own windows, without taking the focus.
        let moved = unsafe {
            SetWindowPos(
                self.window as HWND,
                HWND_TOP,
                spot.x,
                spot.y,
                spot.width,
                spot.height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        };
        if moved == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn remove(self) {
        let window = self.window as HWND;
        // SAFETY: DestroyWindow fails cleanly for a window that is already gone; the overlay belongs to this thread, which created it.
        unsafe { DestroyWindow(window) };
        forget(window);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CWP_ALL, ChildWindowFromPointEx, SWP_NOMOVE, SWP_NOZORDER, SendMessageW,
        WS_OVERLAPPEDWINDOW,
    };

    use super::*;
    use crate::snap_place::{MAXIMIZE_BUTTON, Spot};

    struct Parent(HWND);

    impl Drop for Parent {
        fn drop(&mut self) {
            // SAFETY: the test window belongs to this thread and is destroyed once; a window already gone fails cleanly.
            unsafe { DestroyWindow(self.0) };
        }
    }

    fn hidden_parent(width: i32, height: i32) -> Parent {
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
                width,
                height,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        assert!(!window.is_null(), "{}", io::Error::last_os_error());
        Parent(window)
    }

    fn spot_in(parent: HWND) -> Spot {
        let mut client = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: `client` is a RECT on this frame and `parent` is the live test window.
        assert_ne!(unsafe { GetClientRect(parent, &mut client) }, 0);
        // SAFETY: `parent` is the live test window.
        let dpi = unsafe { GetDpiForWindow(parent) };
        place_button(client.right, dpi, MAXIMIZE_BUTTON)
    }

    fn under(parent: HWND, x: i32, y: i32) -> isize {
        // SAFETY: `parent` is the live test window and the point is plain values in its client area.
        unsafe { ChildWindowFromPointEx(parent, POINT { x, y }, CWP_ALL) as isize }
    }

    fn send(overlay: &SnapOverlay, message: u32) -> LRESULT {
        // SAFETY: the overlay is live on this thread, and SendMessageW calls its procedure here with plain values.
        unsafe { SendMessageW(overlay.handle() as HWND, message, HTMAXBUTTON as WPARAM, 0) }
    }

    #[test]
    fn over_the_maximize_button_windows_hears_the_maximize_button_and_nowhere_else()
    -> io::Result<()> {
        let parent = hidden_parent(900, 600);
        let overlay = attach_snap_overlay(parent.0 as isize, MAXIMIZE_BUTTON, |_| {})?;
        let spot = spot_in(parent.0);
        let middle = (spot.x + spot.width / 2, spot.height / 2);
        assert_eq!(under(parent.0, middle.0, middle.1), overlay.handle());
        assert_eq!(under(parent.0, spot.x, 0), overlay.handle());
        assert_eq!(
            under(parent.0, spot.x + spot.width - 1, spot.height - 1),
            overlay.handle()
        );
        assert_eq!(under(parent.0, spot.x - 1, middle.1), parent.0 as isize);
        assert_eq!(
            under(parent.0, spot.x + spot.width, middle.1),
            parent.0 as isize
        );
        assert_eq!(under(parent.0, middle.0, spot.height), parent.0 as isize);
        assert_eq!(under(parent.0, 10, 10), parent.0 as isize);
        assert_eq!(send(&overlay, WM_NCHITTEST), HTMAXBUTTON as LRESULT);
        overlay.remove();
        Ok(())
    }

    #[test]
    fn the_button_follows_the_right_edge_when_the_window_changes_size() -> io::Result<()> {
        let parent = hidden_parent(900, 600);
        let overlay = attach_snap_overlay(parent.0 as isize, MAXIMIZE_BUTTON, |_| {})?;
        let before = spot_in(parent.0);
        // SAFETY: `parent` is the live test window; only its size changes, without moving it or taking the focus.
        let resized = unsafe {
            SetWindowPos(
                parent.0,
                ptr::null_mut(),
                0,
                0,
                1300,
                700,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        };
        assert_ne!(resized, 0);
        overlay.fit()?;
        let after = spot_in(parent.0);
        assert!(after.x > before.x, "{before:?} {after:?}");
        assert_eq!(
            under(parent.0, after.x + after.width / 2, after.height / 2),
            overlay.handle()
        );
        assert_eq!(
            under(parent.0, before.x + before.width / 2, before.height / 2),
            parent.0 as isize
        );
        overlay.remove();
        Ok(())
    }

    #[test]
    fn the_app_hears_enter_press_click_and_leave_and_a_release_alone_is_no_click() -> io::Result<()>
    {
        let parent = hidden_parent(900, 600);
        let heard = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&heard);
        let overlay = attach_snap_overlay(parent.0 as isize, MAXIMIZE_BUTTON, move |event| {
            log.borrow_mut().push(event);
        })?;
        assert_eq!(send(&overlay, WM_NCLBUTTONUP), 0);
        assert_eq!(send(&overlay, WM_NCMOUSEMOVE), 0);
        assert_eq!(send(&overlay, WM_NCMOUSEMOVE), 0);
        assert_eq!(send(&overlay, WM_NCLBUTTONDOWN), 0);
        assert_eq!(send(&overlay, WM_NCLBUTTONUP), 0);
        assert_eq!(send(&overlay, WM_NCLBUTTONDOWN), 0);
        assert_eq!(send(&overlay, WM_NCMOUSELEAVE), 0);
        assert_eq!(send(&overlay, WM_NCLBUTTONUP), 0);
        assert_eq!(
            *heard.borrow(),
            [
                SnapEvent::Enter,
                SnapEvent::Press,
                SnapEvent::Click,
                SnapEvent::Press,
                SnapEvent::Leave
            ]
        );
        overlay.remove();
        Ok(())
    }

    #[test]
    fn the_overlay_goes_with_its_window_and_forgets_the_app() -> io::Result<()> {
        let parent = hidden_parent(900, 600);
        let overlay = attach_snap_overlay(parent.0 as isize, MAXIMIZE_BUTTON, |_| {})?;
        let window = overlay.handle() as HWND;
        assert!(watch_of(window).is_some());
        drop(parent);
        // SAFETY: IsWindow accepts any value and only says whether it names a live window.
        assert_eq!(unsafe { IsWindow(window) }, 0);
        assert!(watch_of(window).is_none());
        assert!(attach_snap_overlay(window as isize, MAXIMIZE_BUTTON, |_| {}).is_err());
        Ok(())
    }
}
