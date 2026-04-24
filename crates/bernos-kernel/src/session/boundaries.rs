use serde::{Deserialize, Serialize};

use crate::tools::invocation::{
    FilesystemBoundaryPolicy, ProcessPathGrant, ProcessPermissionPolicy, WebBoundaryPolicy,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct SessionBoundarySelection {
    #[serde(default)]
    pub(crate) filesystem_boundary: FilesystemBoundaryPolicy,
    #[serde(default)]
    pub(crate) web_boundary: WebBoundaryPolicy,
    #[serde(default)]
    pub(crate) path_grants: Vec<ProcessPathGrant>,
}

impl Default for SessionBoundarySelection {
    fn default() -> Self {
        Self {
            filesystem_boundary: FilesystemBoundaryPolicy::default(),
            web_boundary: WebBoundaryPolicy::default(),
            path_grants: Vec::new(),
        }
    }
}

impl SessionBoundarySelection {
    pub(crate) fn from_permission_policy(policy: &ProcessPermissionPolicy) -> Self {
        Self {
            filesystem_boundary: policy.filesystem_boundary.clone(),
            web_boundary: policy.web_boundary.clone(),
            path_grants: policy.path_grants.clone(),
        }
    }
}
