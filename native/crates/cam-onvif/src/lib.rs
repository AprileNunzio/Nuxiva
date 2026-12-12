#![forbid(unsafe_code)]

pub mod client;
pub mod digest;
pub mod encoder;
pub mod http;
pub mod parse;
pub mod soap;
pub mod time;
pub mod wsse;
pub mod xml;

#[cfg(test)]
mod tests;

pub use client::OnvifClient;
pub use http::{Http, HttpRequest, HttpResponse, StdHttp};
