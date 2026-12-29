use std::time::Duration;

pub const TELL_EVERY: Duration = Duration::from_mins(10);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub unproven: u32,
    pub strangers: u32,
    pub weak: u32,
    pub late: u32,
    pub full: u32,
}

impl Tally {
    pub fn line(&self) -> Option<String> {
        (*self != Self::default()).then(|| {
            format!(
                "Ligações que não se fizeram: {} sem autenticar, {} de computador fora da lista, {} com cifra fraca, {} por demora, {} por lotação.",
                self.unproven, self.strangers, self.weak, self.late, self.full
            )
        })
    }
}
