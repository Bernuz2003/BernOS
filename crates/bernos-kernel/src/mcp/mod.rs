pub(crate) mod bridge;
pub(crate) mod capability_inference;
pub(crate) mod catalog;
pub(crate) mod client;
pub(crate) mod discovery_probe;
pub(crate) mod http_bridge;
pub(crate) mod jsonrpc;
pub(crate) mod models;
pub(crate) mod registry;
pub(crate) mod roots;
pub(crate) mod runtime_manager;
pub(crate) mod status;
pub(crate) mod view;

#[cfg(test)]
#[path = "tests/support.rs"]
pub(crate) mod test_support;
