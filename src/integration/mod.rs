//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local.
//! The core ([`crate::VatChecker`], [`crate::VatNumber`]) never depends on it.

mod command;
mod config;
mod provider;
mod rule;

pub use config::VatConfig;
pub use provider::VatServiceProvider;
pub use rule::{Outage, VatNumberRule};
