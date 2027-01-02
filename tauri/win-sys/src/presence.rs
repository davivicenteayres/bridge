use windows::Security::Credentials::UI::{
    UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
use windows::core::{HSTRING, factory};
use windows_future::IAsyncOperation;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Confirmed,
    Canceled,
    Failed,
    Missing,
}

const fn answer(said: UserConsentVerificationResult) -> Presence {
    match said {
        UserConsentVerificationResult::Verified => Presence::Confirmed,
        UserConsentVerificationResult::Canceled => Presence::Canceled,
        UserConsentVerificationResult::DeviceNotPresent
        | UserConsentVerificationResult::NotConfiguredForUser
        | UserConsentVerificationResult::DisabledByPolicy => Presence::Missing,
        _ => Presence::Failed,
    }
}

const fn is_missing(said: UserConsentVerifierAvailability) -> bool {
    matches!(
        said,
        UserConsentVerifierAvailability::DeviceNotPresent
            | UserConsentVerifierAvailability::NotConfiguredForUser
            | UserConsentVerifierAvailability::DisabledByPolicy
    )
}

pub fn presence_is_missing() -> bool {
    UserConsentVerifier::CheckAvailabilityAsync()
        .and_then(|asked| asked.join())
        .is_ok_and(is_missing)
}

fn asks(window: isize, reason: &str) -> windows::core::Result<UserConsentVerificationResult> {
    let verifier = factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
    let owner = HWND(window as *mut _);
    // SAFETY: the system checks the window handle and refuses one that is gone; the text lives until the call returns.
    let asked: IAsyncOperation<UserConsentVerificationResult> =
        unsafe { verifier.RequestVerificationForWindowAsync(owner, &HSTRING::from(reason)) }?;
    asked.join()
}

pub fn confirm_presence(window: isize, reason: &str) -> Presence {
    if presence_is_missing() {
        return Presence::Missing;
    }
    asks(window, reason).map_or(Presence::Failed, answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_windows_with_no_hello_goes_on_without_it() {
        use UserConsentVerificationResult as Said;
        let all = [
            (Said::Verified, Presence::Confirmed),
            (Said::Canceled, Presence::Canceled),
            (Said::DeviceNotPresent, Presence::Missing),
            (Said::NotConfiguredForUser, Presence::Missing),
            (Said::DisabledByPolicy, Presence::Missing),
            (Said::DeviceBusy, Presence::Failed),
            (Said::RetriesExhausted, Presence::Failed),
            (UserConsentVerificationResult(99), Presence::Failed),
        ];
        for (said, wants) in all {
            assert_eq!(answer(said), wants, "{said:?}");
        }
        assert!(!is_missing(UserConsentVerifierAvailability::Available));
        assert!(!is_missing(UserConsentVerifierAvailability::DeviceBusy));
    }
}
