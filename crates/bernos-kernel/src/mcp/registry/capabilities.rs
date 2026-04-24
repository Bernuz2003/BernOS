use crate::config::McpTransportConfig;
use crate::mcp::registry::models::CapabilityBinding;

pub(crate) fn normalize_capability_category(raw: &str) -> Option<&'static str> {
    let normalized = raw.trim().to_ascii_lowercase().replace('-', "_");
    match normalized.as_str() {
        "repository_hosting" | "repo_hosting" | "repository" | "git_hosting" | "code_hosting" => {
            Some("repository_hosting")
        }
        "issue_tracker" | "issues" | "issue_tracking" => Some("issue_tracker"),
        "web_research" | "web" | "search" | "research" => Some("web_research"),
        "browser_automation" | "browser" | "browser_tools" => Some("browser_automation"),
        "database_access" | "database" | "db_access" | "sql" => Some("database_access"),
        "document_store" | "documents" | "docs" | "knowledge_base" => Some("document_store"),
        "filesystem_extension" | "filesystem" | "fs" | "files" => Some("filesystem_extension"),
        "cloud_devops" | "cloud" | "devops" | "infra" => Some("cloud_devops"),
        "package_registry" | "packages" | "registry" => Some("package_registry"),
        "communication" | "chat" | "email" | "messaging" => Some("communication"),
        _ => None,
    }
}

pub(crate) fn normalized_capability_bindings(
    categories: &[String],
    preview_label: Option<&str>,
) -> Vec<CapabilityBinding> {
    let mut bindings = Vec::new();
    for category in categories {
        let Some(canonical) = normalize_capability_category(category) else {
            continue;
        };
        if bindings
            .iter()
            .any(|binding: &CapabilityBinding| binding.category == canonical)
        {
            continue;
        }
        bindings.push(CapabilityBinding {
            category: canonical.to_string(),
            preview_label: preview_label.map(str::to_string),
            tool_subset: Vec::new(),
        });
    }
    bindings
}

pub(crate) fn resolved_capability_bindings(
    explicit_categories: &[String],
    preview_label: Option<&str>,
    server_id: &str,
    display_name: &str,
    tool_prefix: Option<&str>,
    transport: &McpTransportConfig,
    exposed_tools: &[String],
) -> Vec<CapabilityBinding> {
    if !explicit_categories.is_empty() {
        return normalized_capability_bindings(explicit_categories, preview_label);
    }

    let inferred = crate::mcp::capability_inference::infer_capability_categories_for_managed_server(
        server_id,
        display_name,
        tool_prefix,
        transport,
        exposed_tools,
    );
    normalized_capability_bindings(&inferred, preview_label)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::config::McpTransportConfig;

    use super::{
        normalize_capability_category, normalized_capability_bindings, resolved_capability_bindings,
    };

    #[test]
    fn normalizes_supported_category_aliases_to_kernel_owned_keys() {
        assert_eq!(
            normalize_capability_category("repo-hosting"),
            Some("repository_hosting")
        );
        assert_eq!(
            normalize_capability_category("issues"),
            Some("issue_tracker")
        );
        assert_eq!(
            normalize_capability_category("filesystem"),
            Some("filesystem_extension")
        );
        assert_eq!(normalize_capability_category("unknown"), None);
    }

    #[test]
    fn deduplicates_bindings_after_normalization() {
        let bindings = normalized_capability_bindings(
            &[
                "repo-hosting".to_string(),
                "repository_hosting".to_string(),
                "issues".to_string(),
            ],
            Some("GitHub"),
        );

        assert_eq!(bindings.len(), 2);
        assert_eq!(bindings[0].category, "repository_hosting");
        assert_eq!(bindings[1].category, "issue_tracker");
        assert_eq!(bindings[0].preview_label.as_deref(), Some("GitHub"));
    }

    #[test]
    fn infers_bindings_when_explicit_categories_are_missing() {
        let bindings = resolved_capability_bindings(
            &[],
            Some("Filesystem MCP"),
            "filesystem",
            "Filesystem MCP",
            Some("fs"),
            &McpTransportConfig::Stdio {
                command: "npx".to_string(),
                args: vec!["@modelcontextprotocol/server-filesystem".to_string()],
                cwd: None,
                env: BTreeMap::new(),
                timeout_ms: 1_000,
            },
            &[],
        );

        assert_eq!(bindings.len(), 1);
        assert_eq!(bindings[0].category, "filesystem_extension");
    }
}
