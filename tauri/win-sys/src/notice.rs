use std::time::{Duration, SystemTime};

use windows::Data::Xml::Dom::XmlDocument;
use windows::Foundation::{DateTime, IReference, PropertyValue, TypedEventHandler};
use windows::UI::Notifications::{
    NotificationSetting, ToastNotification, ToastNotificationManager, ToastNotifier,
};
use windows::core::{HSTRING, IInspectable, Interface};

const FROM_1601_TO_1970: u64 = 11_644_473_600;
const TICKS_IN_A_SECOND: u64 = 10_000_000;
const SHELL: &str = r#"<toast duration="long"><visual><binding template="ToastGeneric"><text/><text/></binding></visual></toast>"#;

pub struct Notices {
    app: HSTRING,
    tag: HSTRING,
    shown: Option<ToastNotification>,
}

fn ends_at(lasts: Duration) -> windows::core::Result<IReference<DateTime>> {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let end = now.unwrap_or_default() + lasts;
    let ticks = (end.as_secs() + FROM_1601_TO_1970) * TICKS_IN_A_SECOND;
    let end = DateTime {
        UniversalTime: i64::try_from(ticks).unwrap_or(i64::MAX),
    };
    PropertyValue::CreateDateTime(end)?.cast()
}

impl Notices {
    pub fn of(app: &str, tag: &str) -> Self {
        Self {
            app: HSTRING::from(app),
            tag: HSTRING::from(tag),
            shown: None,
        }
    }

    fn notifier(&self) -> windows::core::Result<ToastNotifier> {
        ToastNotificationManager::CreateToastNotifierWithId(&self.app)
    }

    pub fn are_on(&self) -> windows::core::Result<bool> {
        Ok(self.notifier()?.Setting()? == NotificationSetting::Enabled)
    }

    pub fn show(
        &mut self,
        title: &str,
        body: &str,
        lasts: Duration,
        on_click: impl Fn() + Send + 'static,
    ) -> windows::core::Result<()> {
        drop(self.take_back());
        let page = XmlDocument::new()?;
        page.LoadXml(&HSTRING::from(SHELL))?;
        let lines = page.GetElementsByTagName(&HSTRING::from("text"))?;
        for (at, text) in [(0, title), (1, body)] {
            let text = page.CreateTextNode(&HSTRING::from(text))?;
            lines.Item(at)?.AppendChild(&text)?;
        }
        let toast = ToastNotification::CreateToastNotification(&page)?;
        toast.SetTag(&self.tag)?;
        toast.SetExpirationTime(&ends_at(lasts)?)?;
        toast.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
            move |_, _| {
                on_click();
                Ok(())
            },
        ))?;
        self.notifier()?.Show(&toast)?;
        self.shown = Some(toast);
        Ok(())
    }

    pub fn take_back(&mut self) -> windows::core::Result<()> {
        let Some(toast) = self.shown.take() else {
            return Ok(());
        };
        let hidden = self.notifier().and_then(|notifier| notifier.Hide(&toast));
        if self.is_kept().is_ok_and(|is_kept| !is_kept) {
            return Ok(());
        }
        hidden
    }

    fn is_kept(&self) -> windows::core::Result<bool> {
        let history = ToastNotificationManager::History()?;
        let all = history.GetHistoryWithId(&self.app)?;
        let is_ours = |one: ToastNotification| one.Tag().is_ok_and(|tag| tag == self.tag);
        Ok(all.into_iter().any(is_ours))
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use windows::UI::Notifications::ToastNotificationManager;
    use windows::core::HSTRING;
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RegDeleteTreeW, RegSetKeyValueW,
    };

    use super::Notices;

    const APP: &str = "com.kiwiinit.bridge.prova-do-aviso";

    struct Registered(Vec<u16>);

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    impl Registered {
        fn now() -> Self {
            let key = wide(&format!("Software\\Classes\\AppUserModelId\\{APP}"));
            let (name, value) = (wide("DisplayName"), wide("Bridge"));
            let size = u32::try_from(value.len() * 2).unwrap();
            // SAFETY: the three texts end in a zero and outlive the call, and the size is the one of the value in bytes.
            let code = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    key.as_ptr(),
                    name.as_ptr(),
                    REG_SZ,
                    value.as_ptr().cast(),
                    size,
                )
            };
            assert_eq!(code, 0);
            Self(key)
        }
    }

    impl Drop for Registered {
        fn drop(&mut self) {
            // SAFETY: the key is the one this test made, and its text ends in a zero.
            unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, self.0.as_ptr()) };
        }
    }

    fn kept() -> u32 {
        let history = ToastNotificationManager::History().unwrap();
        let all = history.GetHistoryWithId(&HSTRING::from(APP)).unwrap();
        all.Size().unwrap()
    }

    fn becomes(count: u32) -> bool {
        (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            kept() == count
        })
    }

    #[test]
    #[ignore = "puts a notice on the screen: only the CI runs it"]
    fn a_notice_stays_until_it_is_taken_back_or_its_time_ends() {
        let registered = Registered::now();
        let mut notices = Notices::of(APP, "a");
        let mut another = Notices::of(APP, "b");
        let tell = |notices: &mut Notices, lasts| {
            let lasts = Duration::from_secs(lasts);
            notices.show("Título", "Corpo & <nada>", lasts, || {})
        };
        tell(&mut notices, 290).unwrap();
        assert!(becomes(1), "it came");
        assert!(notices.are_on().unwrap(), "and Windows knows who notified");
        tell(&mut notices, 290).unwrap();
        assert!(becomes(1), "a second one takes the place of the first");
        notices.take_back().unwrap();
        assert!(becomes(0), "it was taken back");
        tell(&mut notices, 5).unwrap();
        assert!(becomes(1), "it came again");
        assert!(becomes(0), "its time ended, and nobody took it back");
        tell(&mut notices, 5).unwrap();
        assert!(becomes(1), "the one that ended does not stop the next");
        assert!(becomes(0), "which ends too");
        notices.take_back().unwrap();
        tell(&mut notices, 290).unwrap();
        tell(&mut another, 290).unwrap();
        assert!(becomes(2), "each computer has its own");
        notices.take_back().unwrap();
        assert!(becomes(1), "and only its own is taken back");
        another.take_back().unwrap();
        assert!(becomes(0), "none is left");
        drop(registered);
    }
}
