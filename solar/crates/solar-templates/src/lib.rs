#![forbid(unsafe_code)]

mod builtin_apps;
mod builtin_data;
mod builtin_web;
mod profile;
mod skeleton;

pub use profile::{Command, Profile, SCHEMA_VERSION, parse_profile};
pub use skeleton::{Sink, Skeleton, instantiate};

use solar_domain::SolarResult;

#[derive(Debug, Clone, Copy)]
pub struct Builtin {
    pub manifest: &'static str,
    pub files: &'static [(&'static str, &'static str)],
}

#[must_use]
pub fn builtins() -> Vec<Builtin> {
    let mut all = Vec::new();
    all.extend(builtin_web::ALL);
    all.extend(builtin_data::ALL);
    all.extend(builtin_apps::ALL);
    all
}

pub fn catalog() -> SolarResult<Vec<(Profile, Skeleton)>> {
    builtins()
        .into_iter()
        .map(|b| Ok((parse_profile(b.manifest)?, Skeleton::from_static(b.files))))
        .collect()
}

pub fn find(id: &str) -> SolarResult<(Profile, Skeleton)> {
    catalog()?
        .into_iter()
        .find(|(p, _)| p.id == id)
        .ok_or(solar_domain::SolarError::not_found(
            "solar.error.template.unknown",
        ))
}

#[cfg(test)]
#[allow(
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects
)]
mod tests;
