//! On Windows the Bridge draws its own title bar (T11306): no system strip over the glass, like the
//! Mac, where the window buttons sit on the content. The page drags the window by the empty parts
//! of the tabs row and draws three buttons, and all of it calls the app, never the page's window
//! API: the capabilities stay empty. The drag is the system's own, started by the app: the CSS
//! `app-region` did the same, but every sheet that opened or closed held a frame (T11793).

use crate::computer::Computer;

/// Marks the page before it paints, so it knows to draw the three window buttons. It runs before
/// the HTML is parsed, when `document.documentElement` may not exist yet: then it marks the root
/// as soon as the document has one, like `first-paint.js`.
pub const OWN_FRAME_SCRIPT: &str = include_str!("frame/own-frame.js");

pub const fn draws_own_frame(computer: Computer) -> bool {
    matches!(computer, Computer::Windows)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowAction {
    Minimize,
    Maximize,
    Close,
    Drag,
    Menu,
}

impl WindowAction {
    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "minimizar" => Some(Self::Minimize),
            "maximizar" => Some(Self::Maximize),
            "fechar" => Some(Self::Close),
            "arrastar" => Some(Self::Drag),
            "menu" => Some(Self::Menu),
            _ => None,
        }
    }
}

/// What the three buttons and the tabs row can do to the window. Closing is `close`, the same request as the
/// system's X: it goes through `CloseRequested`, so the Bridge keeps living in the tray.
pub trait WindowControl {
    fn minimize(&self) -> Result<(), String>;
    fn maximize(&self) -> Result<(), String>;
    fn unmaximize(&self) -> Result<(), String>;
    fn close(&self) -> Result<(), String>;
    fn is_maximized(&self) -> Result<bool, String>;
    fn drag(&self) -> Result<(), String>;
    fn system_menu(&self) -> Result<(), String>;
}

pub fn menu_missing_line(why: &str) -> String {
    format!("O menu da janela não abriu no clique direito da linha das abas: {why}")
}

pub fn snap_missing_line(why: &str) -> String {
    format!(
        "O botão de maximizar ficou sem os snap layouts do Windows 11 (o resto da barra segue igual): {why}"
    )
}

/// Does what the bar asked and says whether the window is maximized now.
pub fn act(window: &impl WindowControl, action: WindowAction) -> Result<bool, String> {
    match action {
        WindowAction::Minimize => window.minimize()?,
        WindowAction::Maximize => {
            if window.is_maximized()? {
                window.unmaximize()?;
            } else {
                window.maximize()?;
            }
        }
        WindowAction::Close => {
            window.close()?;
            return Ok(false);
        }
        WindowAction::Drag => window.drag()?,
        WindowAction::Menu => window.system_menu()?,
    }
    window.is_maximized()
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_menu_that_did_not_open_says_where_it_was_asked() {
        assert_eq!(
            menu_missing_line("a janela não tem o menu do sistema"),
            "O menu da janela não abriu no clique direito da linha das abas: a janela não tem o menu do sistema"
        );
    }

    #[test]
    fn a_missing_snap_overlay_says_what_is_lost_and_what_still_works() {
        assert_eq!(
            snap_missing_line("Acesso negado. (os error 5)"),
            "O botão de maximizar ficou sem os snap layouts do Windows 11 (o resto da barra segue igual): Acesso negado. (os error 5)"
        );
    }
    use std::cell::{Cell, RefCell};

    use super::*;

    #[derive(Default)]
    struct Fake {
        maximized: Cell<bool>,
        calls: RefCell<Vec<&'static str>>,
    }

    impl WindowControl for Fake {
        fn minimize(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("minimize");
            Ok(())
        }
        fn maximize(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("maximize");
            self.maximized.set(true);
            Ok(())
        }
        fn unmaximize(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("unmaximize");
            self.maximized.set(false);
            Ok(())
        }
        fn close(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("close");
            Ok(())
        }
        fn is_maximized(&self) -> Result<bool, String> {
            Ok(self.maximized.get())
        }
        fn drag(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("drag");
            Ok(())
        }
        fn system_menu(&self) -> Result<(), String> {
            self.calls.borrow_mut().push("system_menu");
            Ok(())
        }
    }

    #[test]
    fn only_windows_draws_its_own_title_bar() {
        assert!(draws_own_frame(Computer::Windows));
        assert!(!draws_own_frame(Computer::Mac));
        assert!(OWN_FRAME_SCRIPT.contains("root.dataset.frame = \"own\""));
        assert!(OWN_FRAME_SCRIPT.contains("readystatechange"));
    }

    #[test]
    fn only_the_five_words_are_an_action() {
        assert_eq!(
            WindowAction::from_word("minimizar"),
            Some(WindowAction::Minimize)
        );
        assert_eq!(
            WindowAction::from_word("maximizar"),
            Some(WindowAction::Maximize)
        );
        assert_eq!(WindowAction::from_word("fechar"), Some(WindowAction::Close));
        assert_eq!(
            WindowAction::from_word("arrastar"),
            Some(WindowAction::Drag)
        );
        assert_eq!(WindowAction::from_word("menu"), Some(WindowAction::Menu));
        assert_eq!(WindowAction::from_word("destruir"), None);
        assert_eq!(WindowAction::from_word("Fechar"), None);
    }

    #[test]
    fn maximize_toggles_and_says_the_new_state() -> Result<(), String> {
        let window = Fake::default();
        assert!(act(&window, WindowAction::Maximize)?);
        assert!(!act(&window, WindowAction::Maximize)?);
        assert_eq!(*window.calls.borrow(), ["maximize", "unmaximize"]);
        Ok(())
    }

    #[test]
    fn minimize_keeps_the_maximized_state() -> Result<(), String> {
        let window = Fake::default();
        window.maximized.set(true);
        assert!(act(&window, WindowAction::Minimize)?);
        assert_eq!(*window.calls.borrow(), ["minimize"]);
        Ok(())
    }

    #[test]
    fn the_tabs_row_starts_one_drag_or_opens_the_menu_and_leaves_the_size_alone()
    -> Result<(), String> {
        let window = Fake::default();
        window.maximized.set(true);
        assert!(act(&window, WindowAction::Drag)?);
        assert!(act(&window, WindowAction::Menu)?);
        assert_eq!(*window.calls.borrow(), ["drag", "system_menu"]);
        Ok(())
    }

    #[test]
    fn close_is_the_same_request_as_the_system_x() -> Result<(), String> {
        let window = Fake::default();
        assert!(!act(&window, WindowAction::Close)?);
        assert_eq!(*window.calls.borrow(), ["close"]);
        Ok(())
    }
}
