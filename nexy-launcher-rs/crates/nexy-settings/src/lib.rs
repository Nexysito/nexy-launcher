//! Persistence layer for NexyLauncher.
//!
//! Stores settings, accounts, servers and instance metadata as JSON files in a
//! single data directory, mirroring the layout used by the original launcher so
//! existing data can be migrated.

pub mod instances;
pub mod paths;
pub mod store;

pub use instances::{
    apply_global_templates, apply_global_templates_to_instances, has_global_templates,
    save_global_templates,
};
pub use paths::{resolve_data_directory, DataPaths};
pub use store::{DataStore, StoreError};

use nexy_core::{Account, Instance, Server, Settings};

/// Aggregated application state loaded from disk.
#[derive(Debug, Clone, Default)]
pub struct LoadedState {
    pub settings: Settings,
    pub accounts: Vec<Account>,
    pub servers: Vec<Server>,
    pub instances: Vec<Instance>,
}
