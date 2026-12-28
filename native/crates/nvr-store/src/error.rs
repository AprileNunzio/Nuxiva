#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoreError {
    Crypto,
    Chain,
    KeyErased,
    Day,
    TooLarge,
}

impl StoreError {
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Crypto => "nvr.store.crypto",
            Self::Chain => "nvr.store.chain",
            Self::KeyErased => "nvr.store.key_erased",
            Self::Day => "nvr.store.day",
            Self::TooLarge => "nvr.store.too_large",
        }
    }
}

pub type StoreResult<T> = Result<T, StoreError>;
