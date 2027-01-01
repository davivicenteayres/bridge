pub mod login_page {
    use crate::language::{self, Language};

    #[must_use]
    pub fn language() -> &'static str {
        match language::now() {
            Language::Pt => "pt-BR",
            Language::En => "en",
        }
    }
    #[must_use]
    pub fn done() -> &'static str {
        match language::now() {
            Language::Pt => "Pronto, você entrou.",
            Language::En => "Done, you're signed in.",
        }
    }
    #[must_use]
    pub fn may_close() -> &'static str {
        match language::now() {
            Language::Pt => "Já pode fechar esta página.",
            Language::En => "You can close this page.",
        }
    }
    #[must_use]
    pub fn not_done() -> &'static str {
        match language::now() {
            Language::Pt => "O login não terminou.",
            Language::En => "Sign-in didn't finish.",
        }
    }
    #[must_use]
    pub fn try_again() -> &'static str {
        match language::now() {
            Language::Pt => "Volte à Bridge e tente de novo.",
            Language::En => "Go back to Bridge and try again.",
        }
    }
    #[must_use]
    pub fn unsure() -> &'static str {
        match language::now() {
            Language::Pt => "Volte à Bridge para ver se o login terminou.",
            Language::En => "Go back to Bridge to see whether sign-in finished.",
        }
    }
    #[must_use]
    pub fn deleted() -> &'static str {
        match language::now() {
            Language::Pt => "Pronto, a conta foi apagada.",
            Language::En => "Done, the account was deleted.",
        }
    }
    #[must_use]
    pub fn not_deleted() -> &'static str {
        match language::now() {
            Language::Pt => "A conta não foi apagada.",
            Language::En => "The account wasn't deleted.",
        }
    }
    #[must_use]
    pub fn unsure_deleted() -> &'static str {
        match language::now() {
            Language::Pt => "Volte à Bridge para ver se a conta foi apagada.",
            Language::En => "Go back to Bridge to see whether the account was deleted.",
        }
    }
}
