use core::fmt::{self, Write};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::{SolarError, SolarResult};
use crate::ports::Entropy;

const HEX_LEN: usize = 32;

fn encode(bytes: &[u8; 16]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(HEX_LEN), |mut acc, b| {
            let _ = write!(acc, "{b:02x}");
            acc
        })
}

fn decode(text: &str) -> Option<[u8; 16]> {
    if text.len() != HEX_LEN
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return None;
    }
    let mut out = [0u8; 16];
    for (slot, pair) in out.iter_mut().zip(text.as_bytes().chunks_exact(2)) {
        let digits = core::str::from_utf8(pair).ok()?;
        *slot = u8::from_str_radix(digits, 16).ok()?;
    }
    Some(out)
}

macro_rules! define_id {
    ($name:ident) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name([u8; 16]);

        impl $name {
            #[must_use]
            pub const fn from_bytes(bytes: [u8; 16]) -> Self {
                Self(bytes)
            }

            pub fn generate(entropy: &dyn Entropy) -> SolarResult<Self> {
                let mut bytes = [0u8; 16];
                entropy.fill(&mut bytes)?;
                Ok(Self(bytes))
            }

            pub fn parse(text: &str) -> SolarResult<Self> {
                decode(text)
                    .map(Self)
                    .ok_or(SolarError::invalid("solar.error.id.invalid"))
            }

            #[must_use]
            pub const fn as_bytes(&self) -> &[u8; 16] {
                &self.0
            }

            #[must_use]
            pub fn short(&self) -> String {
                encode(&self.0).chars().take(8).collect()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&encode(&self.0))
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({})", stringify!($name), self)
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.collect_str(self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = String::deserialize(deserializer)?;
                Self::parse(&text).map_err(serde::de::Error::custom)
            }
        }
    };
}

define_id!(ProjectId);
define_id!(ConversationId);
define_id!(MessageId);
define_id!(JobId);
define_id!(PlanId);
