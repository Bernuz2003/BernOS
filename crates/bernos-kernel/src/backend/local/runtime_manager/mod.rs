pub(crate) mod health;
pub(crate) mod manager;
pub(crate) mod metadata;
pub(crate) mod paths;
pub(crate) mod slot_format;
pub(crate) mod spawn;
pub(crate) mod view;

pub(crate) use health::{
    diagnostic_endpoint, runtime_driver_available, runtime_driver_unavailability_reason,
};
pub(crate) use manager::*;
pub(crate) use slot_format::{build_swap_snapshot_filename, slot_snapshot_incompatibility_detail};
pub(crate) use view::managed_runtime_views;
