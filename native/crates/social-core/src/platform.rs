use serde::{Deserialize, Serialize};

use crate::count::{graphemes, weighted};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    X,
    Bluesky,
    Mastodon,
    Threads,
    Linkedin,
    Instagram,
    Facebook,
    Telegram,
}

pub const ALL: [Platform; 8] = [
    Platform::X,
    Platform::Bluesky,
    Platform::Mastodon,
    Platform::Threads,
    Platform::Linkedin,
    Platform::Instagram,
    Platform::Facebook,
    Platform::Telegram,
];

impl Platform {
    #[must_use]
    pub const fn limit(self) -> usize {
        match self {
            Self::X => 280,
            Self::Bluesky => 300,
            Self::Mastodon | Self::Threads => 500,
            Self::Linkedin => 3000,
            Self::Instagram => 2200,
            Self::Facebook => 63_206,
            Self::Telegram => 4096,
        }
    }

    #[must_use]
    pub const fn threads(self) -> bool {
        matches!(
            self,
            Self::X | Self::Bluesky | Self::Mastodon | Self::Threads
        )
    }

    #[must_use]
    pub const fn hashtags(self) -> usize {
        match self {
            Self::X | Self::Facebook => 2,
            Self::Bluesky | Self::Telegram => 3,
            Self::Mastodon | Self::Linkedin => 5,
            Self::Instagram => 10,
            Self::Threads => 1,
        }
    }

    #[must_use]
    pub const fn slots(self) -> &'static [i64] {
        match self {
            Self::X | Self::Bluesky | Self::Threads => &[540, 750, 1080],
            Self::Mastodon => &[600, 1020],
            Self::Linkedin => &[480, 720],
            Self::Instagram => &[690, 1170],
            Self::Facebook => &[780, 1140],
            Self::Telegram => &[570, 1110],
        }
    }

    #[must_use]
    pub fn length(self, text: &str) -> usize {
        match self {
            Self::X => weighted(text, true),
            Self::Mastodon => weighted(text, false),
            Self::Bluesky => graphemes(text),
            _ => text.chars().count(),
        }
    }
}
