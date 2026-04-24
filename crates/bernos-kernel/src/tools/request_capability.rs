use bernos_kernel_macros::bernos_tool;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::error::ToolError;
use super::invocation::ToolContext;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RequestCapabilityInput {
    #[serde(default)]
    capability: Option<String>,
    #[serde(default)]
    capabilities: Vec<String>,
    reason: String,
}

#[derive(Debug, Clone, Serialize, JsonSchema, PartialEq, Eq)]
struct RequestCapabilityOutput {
    output: String,
    status: String,
    requested_categories: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NormalizedRequestCapability {
    pub(crate) categories: Vec<String>,
    pub(crate) reason: String,
}

pub(crate) fn normalize_request_capability(
    input: RequestCapabilityInput,
) -> Result<NormalizedRequestCapability, ToolError> {
    let mut categories = Vec::new();
    if let Some(category) = input.capability {
        let trimmed = category.trim();
        if !trimmed.is_empty() {
            categories.push(trimmed.to_string());
        }
    }
    for category in input.capabilities {
        let trimmed = category.trim();
        if !trimmed.is_empty() && !categories.iter().any(|existing| existing == trimmed) {
            categories.push(trimmed.to_string());
        }
    }
    if categories.is_empty() {
        return Err(ToolError::InvalidInput(
            "request_capability".into(),
            "provide 'capability' or at least one entry in 'capabilities'".into(),
        ));
    }

    let reason = input.reason.trim();
    if reason.is_empty() {
        return Err(ToolError::InvalidInput(
            "request_capability".into(),
            "field 'reason' cannot be empty".into(),
        ));
    }

    Ok(NormalizedRequestCapability {
        categories,
        reason: reason.to_string(),
    })
}

#[bernos_tool(
    name = "request_capability",
    description = "Request additional abstract capability categories, such as repository_hosting, issue_tracker, web_research, or browser_automation, for the current chat session. The kernel will park the process and require explicit human approval before expanding tool access.",
    input_example = serde_json::json!({"capability": "repository_hosting", "reason": "Need repository and PR access to continue."}),
    capabilities = ["mcp", "approval", "capability_expansion"],
    allowed_callers = [AgentText, AgentSupervisor, Programmatic]
)]
fn request_capability(
    input: RequestCapabilityInput,
    _ctx: &ToolContext,
) -> Result<RequestCapabilityOutput, ToolError> {
    let normalized = normalize_request_capability(input)?;
    Ok(RequestCapabilityOutput {
        output: format!(
            "Capability expansion requested: {}",
            normalized.categories.join(", ")
        ),
        status: "pending_human_input".to_string(),
        requested_categories: normalized.categories,
    })
}

#[cfg(test)]
mod tests {
    use super::{normalize_request_capability, RequestCapabilityInput};

    #[test]
    fn merges_single_and_plural_category_fields() {
        let normalized = normalize_request_capability(RequestCapabilityInput {
            capability: Some(" repository_hosting ".to_string()),
            capabilities: vec![
                "issue_tracker".to_string(),
                "repository_hosting".to_string(),
            ],
            reason: " Need Git access ".to_string(),
        })
        .expect("normalized");

        assert_eq!(
            normalized.categories,
            vec![
                "repository_hosting".to_string(),
                "issue_tracker".to_string()
            ]
        );
        assert_eq!(normalized.reason, "Need Git access");
    }
}
