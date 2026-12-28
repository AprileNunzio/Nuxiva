use crate::error::SolarResult;

pub trait Clock: core::fmt::Debug + Send + Sync {
    fn now_ms(&self) -> u64;
}

pub trait Entropy: core::fmt::Debug + Send + Sync {
    fn fill(&self, buf: &mut [u8]) -> SolarResult<()>;
}
