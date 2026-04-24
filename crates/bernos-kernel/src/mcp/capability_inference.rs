use crate::config::McpTransportConfig;

pub(crate) fn infer_capability_categories_from_server_metadata(
    server_name: &str,
    title: Option<&str>,
    description: Option<&str>,
) -> Vec<String> {
    let haystack = format!(
        "{} {} {}",
        semantic_identifier_fragment(server_name),
        title.unwrap_or_default(),
        description.unwrap_or_default(),
    )
    .to_ascii_lowercase();
    infer_capability_categories_from_haystack(&haystack)
}

pub(crate) fn infer_capability_categories_for_managed_server(
    server_id: &str,
    display_name: &str,
    tool_prefix: Option<&str>,
    transport: &McpTransportConfig,
    exposed_tools: &[String],
) -> Vec<String> {
    let mut fragments = vec![
        semantic_identifier_fragment(server_id).to_string(),
        display_name.to_string(),
        transport.kind().to_string(),
    ];
    if let Some(tool_prefix) = tool_prefix.filter(|value| !value.trim().is_empty()) {
        fragments.push(tool_prefix.to_string());
    }
    match transport {
        McpTransportConfig::Stdio { command, args, .. } => {
            fragments.push(command.clone());
            fragments.extend(args.iter().cloned());
        }
    }
    fragments.extend(exposed_tools.iter().cloned());
    let haystack = fragments.join(" ").to_ascii_lowercase();
    infer_capability_categories_from_haystack(&haystack)
}

fn semantic_identifier_fragment(raw: &str) -> &str {
    raw.rsplit('/').next().unwrap_or(raw)
}

fn infer_capability_categories_from_haystack(haystack: &str) -> Vec<String> {
    let mut categories = Vec::new();
    push_category_if(
        &mut categories,
        haystack,
        &["github", "gitlab", "repository", "repo", "bitbucket"],
        "repository_hosting",
    );
    push_category_if(
        &mut categories,
        haystack,
        &["issue", "ticket", "jira"],
        "issue_tracker",
    );
    push_category_if(
        &mut categories,
        haystack,
        &["browser", "playwright", "puppeteer"],
        "browser_automation",
    );
    push_category_if(
        &mut categories,
        haystack,
        &["database", "postgres", "mysql", "sqlite", "mongodb", "sql"],
        "database_access",
    );
    push_category_if(
        &mut categories,
        haystack,
        &["docs", "document", "notion", "confluence"],
        "document_store",
    );
    push_category_if(
        &mut categories,
        haystack,
        &["filesystem", "file system", "files"],
        "filesystem_extension",
    );
    push_category_if(
        &mut categories,
        haystack,
        &["web", "search", "crawl"],
        "web_research",
    );
    push_category_if(
        &mut categories,
        haystack,
        &["cloud", "docker", "kubernetes", "terraform", "devops"],
        "cloud_devops",
    );
    push_category_if(
        &mut categories,
        haystack,
        &["package", "npm", "pypi", "registry", "crates.io"],
        "package_registry",
    );
    push_category_if(
        &mut categories,
        haystack,
        &["slack", "discord", "email", "message", "chat"],
        "communication",
    );
    categories
}

fn push_category_if(
    categories: &mut Vec<String>,
    haystack: &str,
    keywords: &[&str],
    category: &str,
) {
    if keywords.iter().any(|keyword| haystack.contains(keyword))
        && !categories.iter().any(|existing| existing == category)
    {
        categories.push(category.to_string());
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::config::McpTransportConfig;

    use super::{
        infer_capability_categories_for_managed_server,
        infer_capability_categories_from_server_metadata,
    };

    #[test]
    fn infers_filesystem_extension_for_managed_filesystem_server() {
        let categories = infer_capability_categories_for_managed_server(
            "filesystem",
            "Filesystem MCP",
            Some("fs"),
            &McpTransportConfig::Stdio {
                command: "npx".to_string(),
                args: vec![
                    "-y".to_string(),
                    "@modelcontextprotocol/server-filesystem".to_string(),
                ],
                cwd: None,
                env: BTreeMap::new(),
                timeout_ms: 1_000,
            },
            &[],
        );

        assert_eq!(categories, vec!["filesystem_extension".to_string()]);
    }

    #[test]
    fn strips_reverse_dns_noise_before_registry_inference() {
        let categories = infer_capability_categories_from_server_metadata(
            "io.github.Digital-Defiance/mcp-filesystem",
            None,
            Some("Advanced filesystem operations for AI agents"),
        );

        assert_eq!(categories, vec!["filesystem_extension".to_string()]);
    }
}
