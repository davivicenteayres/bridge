macro_rules! shows_only_its_name {
    ($($name:ident),+) => {$(
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(stringify!($name))
            }
        }
    )+};
}

pub mod book;
mod clock;
pub mod codes;
pub mod groups;
pub mod guests;
pub mod letters;
pub mod login;
pub mod meet;
pub mod providers;
pub mod request;
pub mod settings;
mod shelf;
pub mod usage;
pub mod web;
