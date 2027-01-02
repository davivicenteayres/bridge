use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Power::{
    GetSystemPowerStatus, PowerCreateRequest, PowerRequestSystemRequired, PowerSetRequest,
    SYSTEM_POWER_STATUS,
};
use windows_sys::Win32::System::SystemServices::POWER_REQUEST_CONTEXT_VERSION;
use windows_sys::Win32::System::Threading::{
    POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
};

const ON_BATTERY: u8 = 0;
const HAS_NO_BATTERY: u8 = 128;
const NOT_KNOWN: u8 = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerSource {
    NoBattery,
    PluggedIn,
    OnBattery,
}

pub struct StaysAwake {
    _request: OwnedHandle,
}

impl StaysAwake {
    pub fn new(reason: &str) -> io::Result<Self> {
        let mut words: Vec<u16> = reason.encode_utf16().chain([0]).collect();
        let context = REASON_CONTEXT {
            Version: POWER_REQUEST_CONTEXT_VERSION,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 {
                SimpleReasonString: words.as_mut_ptr(),
            },
        };
        // SAFETY: `context` and the zero-ended `words` it points to outlive the call, which copies them.
        let request = unsafe { PowerCreateRequest(&raw const context) };
        if request.is_null() || request == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the call just gave this handle, and nobody else closes it.
        let request = unsafe { OwnedHandle::from_raw_handle(request) };
        // SAFETY: the handle is open, and the kind is one the system knows.
        let is_set =
            unsafe { PowerSetRequest(request.as_raw_handle(), PowerRequestSystemRequired) };
        if is_set == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { _request: request })
    }
}

pub fn power_source() -> PowerSource {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is a whole structure on this frame, and the call only writes it.
    let is_read = unsafe { GetSystemPowerStatus(&raw mut status) };
    if is_read == 0 || status.BatteryFlag == NOT_KNOWN || status.BatteryFlag & HAS_NO_BATTERY != 0 {
        PowerSource::NoBattery
    } else if status.ACLineStatus == ON_BATTERY {
        PowerSource::OnBattery
    } else {
        PowerSource::PluggedIn
    }
}
