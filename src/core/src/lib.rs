//! RV Timeline core library.
//!
//! [`run::run_timeline`] builds a timeline from case runs. Follow the readers for source time
//! semantics and the engine for ordering and display. An unknown time zone stays unknown.
//! The front-ends render the [`events::Event`] stream.

pub mod analyzer;
pub mod audit;
pub mod case;
pub mod casepath;
pub mod engine;
pub mod env;
pub mod events;
pub mod hash;
pub mod i18n;
pub mod input;
pub mod model;
pub mod outputs;
pub mod readers;
pub mod report;
pub mod review;
pub mod run;
pub mod time;
pub mod trust;
pub mod update;
pub mod verify;

pub use case::CaseRole;
pub use events::Event;
pub use hash::HashAlgo;
pub use run::{RunConfig, RunSummary, run};

pub const TOOL_NAME: &str = "rv-timeline";
/// Product version = version.txt (bumped by release-please). The crate versions in Cargo.toml stay fixed so a
/// release never changes Cargo.lock (CI builds with --locked).
pub const TOOL_VERSION: &str = env!("RV_VERSION");

/// This tool uses the analysis role in a shared case. RV HashInv owns evidence registration.
/// See docs/case-folder.md for the distinction between intake and analysis.
pub const CASE_ROLE: CaseRole = CaseRole::Analysis;
