#![allow(dead_code)]

use serde::Deserialize;

use super::models::{
    McpCatalogInstallTemplate, McpCatalogProviderDescriptor, McpCatalogRequirementField,
    McpCatalogSearchQuery, McpCatalogSearchResponse, McpCatalogServerPackage,
    McpCatalogTransportTemplate,
};
use super::provider::{McpCatalogProvider, McpCatalogProviderError};

const OFFICIAL_REGISTRY_PROVIDER_ID: &str = "official_registry_openapi";
const OFFICIAL_REGISTRY_BASE_URL: &str = "https://registry.modelcontextprotocol.io";

pub(crate) struct OfficialRegistryProvider;

impl McpCatalogProvider for OfficialRegistryProvider {
    fn descriptor(&self) -> McpCatalogProviderDescriptor {
        McpCatalogProviderDescriptor {
            provider_id: OFFICIAL_REGISTRY_PROVIDER_ID.to_string(),
            label: "Official MCP Registry".to_string(),
            description:
                "Registry-compatible MCP package discovery over the official MCP Registry OpenAPI."
                    .to_string(),
            official: true,
        }
    }

    fn search(
        &self,
        query: &McpCatalogSearchQuery,
    ) -> Result<McpCatalogSearchResponse, McpCatalogProviderError> {
        if query.limit == 0 {
            return Err(McpCatalogProviderError::InvalidResponse(
                "catalog search limit must be at least 1".to_string(),
            ));
        }

        let mut request = ureq::get(&format!("{OFFICIAL_REGISTRY_BASE_URL}/v0/servers"))
            .query("limit", &query.limit.to_string())
            .query("version", query.version.as_deref().unwrap_or("latest"));
        if let Some(search) = query
            .search
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        {
            request = request.query("search", search.trim());
        }
        if let Some(cursor) = query
            .cursor
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        {
            request = request.query("cursor", cursor.trim());
        }

        let response = request
            .call()
            .map_err(|err| McpCatalogProviderError::Http(err.to_string()))?;
        let body: OfficialRegistryServerListResponse = response
            .into_json()
            .map_err(|err| McpCatalogProviderError::InvalidResponse(err.to_string()))?;

        let next_cursor = body
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.next_cursor.clone());
        let count = body
            .metadata
            .as_ref()
            .map(|metadata| metadata.count)
            .unwrap_or(body.servers.len());

        Ok(McpCatalogSearchResponse {
            packages: body
                .servers
                .into_iter()
                .map(normalize_server_response)
                .collect(),
            next_cursor,
            count,
        })
    }

    fn fetch_package(
        &self,
        package_id: &str,
        version: Option<&str>,
    ) -> Result<McpCatalogServerPackage, McpCatalogProviderError> {
        let server_name = encode_path_component(package_id);
        let version = encode_path_component(version.unwrap_or("latest"));
        let response = ureq::get(&format!(
            "{OFFICIAL_REGISTRY_BASE_URL}/v0/servers/{server_name}/versions/{version}"
        ))
        .query("include_deleted", "false")
        .call()
        .map_err(|err| McpCatalogProviderError::Http(err.to_string()))?;
        let body: OfficialRegistryServerResponse = response
            .into_json()
            .map_err(|err| McpCatalogProviderError::InvalidResponse(err.to_string()))?;

        Ok(normalize_server_response(body))
    }
}

#[derive(Debug, Deserialize)]
struct OfficialRegistryServerListResponse {
    #[serde(default)]
    servers: Vec<OfficialRegistryServerResponse>,
    #[serde(default)]
    metadata: Option<OfficialRegistryMetadata>,
}

#[derive(Debug, Deserialize)]
struct OfficialRegistryMetadata {
    #[serde(default, rename = "nextCursor")]
    next_cursor: Option<String>,
    #[serde(default)]
    count: usize,
}

#[derive(Debug, Deserialize)]
struct OfficialRegistryServerResponse {
    server: OfficialRegistryServerJson,
}

#[derive(Debug, Deserialize)]
struct OfficialRegistryServerJson {
    name: String,
    description: String,
    version: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default, rename = "websiteUrl")]
    website_url: Option<String>,
    #[serde(default)]
    repository: Option<OfficialRegistryRepository>,
    #[serde(default)]
    packages: Option<Vec<OfficialRegistryPackage>>,
    #[serde(default)]
    remotes: Option<Vec<OfficialRegistryTransport>>,
}

#[derive(Debug, Deserialize)]
struct OfficialRegistryRepository {
    url: String,
}

#[derive(Debug, Deserialize)]
struct OfficialRegistryPackage {
    #[serde(rename = "registryType")]
    registry_type: String,
    identifier: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default, rename = "runtimeHint")]
    runtime_hint: Option<String>,
    #[serde(default, rename = "runtimeArguments")]
    runtime_arguments: Option<Vec<OfficialRegistryArgument>>,
    #[serde(default, rename = "packageArguments")]
    package_arguments: Option<Vec<OfficialRegistryArgument>>,
    #[serde(default, rename = "environmentVariables")]
    environment_variables: Option<Vec<OfficialRegistryKeyValueInput>>,
    transport: OfficialRegistryTransport,
}

#[derive(Debug, Deserialize)]
struct OfficialRegistryTransport {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Debug, Deserialize)]
struct OfficialRegistryArgument {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    value: Option<String>,
    #[serde(default)]
    default: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OfficialRegistryKeyValueInput {
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default, rename = "isRequired")]
    is_required: Option<bool>,
    #[serde(default, rename = "isSecret")]
    is_secret: Option<bool>,
}

fn normalize_server_response(response: OfficialRegistryServerResponse) -> McpCatalogServerPackage {
    let server = response.server;
    let display_name = server.title.clone().unwrap_or_else(|| server.name.clone());
    let recommended_capability_categories = infer_capability_categories(&server);
    let canonical_source_url = format!(
        "{OFFICIAL_REGISTRY_BASE_URL}/v0/servers/{}/versions/{}",
        encode_path_component(&server.name),
        encode_path_component(&server.version)
    );
    let readme_url = server.website_url.clone().or_else(|| {
        server
            .repository
            .as_ref()
            .map(|repository| repository.url.clone())
    });
    let install_spec = server
        .packages
        .as_ref()
        .and_then(|packages| derive_install_template(packages, readme_url.clone()));
    let (env_requirements, auth_requirements) = split_requirement_fields(
        server
            .packages
            .as_ref()
            .map(|packages| collect_environment_inputs(packages))
            .unwrap_or_default(),
    );
    let transport_kind = install_spec
        .as_ref()
        .map(|template| template.transport.kind.clone())
        .or_else(|| {
            server
                .remotes
                .as_ref()
                .and_then(|remotes| remotes.first().map(|transport| transport.kind.clone()))
        })
        .unwrap_or_else(|| "unknown".to_string());

    McpCatalogServerPackage {
        provider_id: OFFICIAL_REGISTRY_PROVIDER_ID.to_string(),
        package_id: server.name.clone(),
        canonical_source_url,
        display_name,
        description: Some(server.description.clone()),
        transport_kind,
        install_template: install_spec,
        env_requirements,
        auth_requirements,
        declared_tools: Vec::new(),
        declared_resources: Vec::new(),
        declared_prompts: Vec::new(),
        recommended_capability_categories,
    }
}

fn derive_install_template(
    packages: &[OfficialRegistryPackage],
    readme_url: Option<String>,
) -> Option<McpCatalogInstallTemplate> {
    let package = packages
        .iter()
        .find(|package| package.transport.kind.eq_ignore_ascii_case("stdio"))?;
    let (command, mut args) = match package.runtime_hint.as_deref() {
        Some(runtime_hint) if !runtime_hint.trim().is_empty() => (
            runtime_hint.trim().to_string(),
            render_arguments(package.runtime_arguments.as_deref().unwrap_or_default()),
        ),
        _ if package.registry_type.eq_ignore_ascii_case("npm") => (
            "npx".to_string(),
            vec![
                "-y".to_string(),
                format!(
                    "{}@{}",
                    package.identifier,
                    package.version.as_deref().unwrap_or("latest")
                ),
            ],
        ),
        _ if package.registry_type.eq_ignore_ascii_case("pypi") => {
            let package_spec = match package.version.as_deref() {
                Some(version) if version != "latest" => {
                    format!("{}=={}", package.identifier, version)
                }
                _ => package.identifier.clone(),
            };
            ("uvx".to_string(), vec![package_spec])
        }
        _ => return None,
    };

    args.extend(render_arguments(
        package.package_arguments.as_deref().unwrap_or_default(),
    ));

    Some(McpCatalogInstallTemplate {
        transport: McpCatalogTransportTemplate {
            kind: package.transport.kind.clone(),
            command: Some(command),
            args,
            cwd: None,
            env: Default::default(),
        },
        readme_url,
    })
}

fn render_arguments(arguments: &[OfficialRegistryArgument]) -> Vec<String> {
    let mut rendered = Vec::new();
    for argument in arguments {
        match argument.kind.as_str() {
            "named" => {
                if let Some(name) = argument.name.as_ref() {
                    rendered.push(name.clone());
                    if let Some(value) = argument.value.as_ref().or(argument.default.as_ref()) {
                        rendered.push(value.clone());
                    }
                }
            }
            "positional" => {
                if let Some(value) = argument.value.as_ref().or(argument.default.as_ref()) {
                    rendered.push(value.clone());
                }
            }
            _ => {}
        }
    }
    rendered
}

fn collect_environment_inputs(
    packages: &[OfficialRegistryPackage],
) -> Vec<OfficialRegistryKeyValueInput> {
    let mut inputs = Vec::new();
    for package in packages {
        for input in package.environment_variables.iter().flatten() {
            if inputs
                .iter()
                .any(|existing: &OfficialRegistryKeyValueInput| existing.name == input.name)
            {
                continue;
            }
            inputs.push(OfficialRegistryKeyValueInput {
                name: input.name.clone(),
                description: input.description.clone(),
                is_required: input.is_required,
                is_secret: input.is_secret,
            });
        }
    }
    inputs
}

fn split_requirement_fields(
    inputs: Vec<OfficialRegistryKeyValueInput>,
) -> (
    Vec<McpCatalogRequirementField>,
    Vec<McpCatalogRequirementField>,
) {
    let mut env_requirements = Vec::new();
    let mut auth_requirements = Vec::new();

    for input in inputs {
        let field = McpCatalogRequirementField {
            key: input.name,
            description: input.description,
            required: input.is_required.unwrap_or(true),
        };
        if input.is_secret.unwrap_or(false) {
            auth_requirements.push(field);
        } else {
            env_requirements.push(field);
        }
    }

    (env_requirements, auth_requirements)
}

fn infer_capability_categories(server: &OfficialRegistryServerJson) -> Vec<String> {
    crate::mcp::capability_inference::infer_capability_categories_from_server_metadata(
        &server.name,
        server.title.as_deref(),
        Some(server.description.as_str()),
    )
}

fn encode_path_component(raw: &str) -> String {
    let mut encoded = String::new();
    for byte in raw.as_bytes() {
        let ch = *byte as char;
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~') {
            encoded.push(ch);
        } else {
            encoded.push('%');
            encoded.push_str(&format!("{byte:02X}"));
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::{normalize_server_response, OfficialRegistryServerResponse};

    #[test]
    fn normalizes_stdio_package_from_official_registry_response() {
        let response: OfficialRegistryServerResponse =
            serde_json::from_str(FILESYSTEM_RESPONSE).expect("parse sample response");
        let normalized = normalize_server_response(response);

        assert_eq!(normalized.provider_id, "official_registry_openapi");
        assert_eq!(
            normalized.package_id,
            "io.github.Digital-Defiance/mcp-filesystem"
        );
        assert_eq!(normalized.transport_kind, "stdio");
        assert!(normalized.install_template.is_some());
        assert_eq!(
            normalized
                .env_requirements
                .first()
                .map(|field| field.key.as_str()),
            Some("WORKSPACE_ROOT")
        );
        assert_eq!(
            normalized.recommended_capability_categories,
            vec!["filesystem_extension".to_string()]
        );
    }

    #[test]
    fn normalizes_remote_only_package_without_forcing_install_template() {
        let response: OfficialRegistryServerResponse =
            serde_json::from_str(REMOTE_RESPONSE).expect("parse remote response");
        let normalized = normalize_server_response(response);

        assert_eq!(normalized.transport_kind, "streamable-http");
        assert!(normalized.install_template.is_none());
        assert!(normalized
            .canonical_source_url
            .contains("ac.tandem%2Fdocs-mcp/versions/0.3.0"));
    }

    #[test]
    fn ignores_reverse_dns_namespace_when_inferring_categories() {
        let response: OfficialRegistryServerResponse =
            serde_json::from_str(FILESYSTEM_RESPONSE).expect("parse sample response");
        let normalized = normalize_server_response(response);

        assert!(!normalized
            .recommended_capability_categories
            .iter()
            .any(|category| category == "repository_hosting"));
    }

    const FILESYSTEM_RESPONSE: &str = r#"{
        "server":{
            "$schema":"https://static.modelcontextprotocol.io/schemas/2025-12-11/server.schema.json",
            "name":"io.github.Digital-Defiance/mcp-filesystem",
            "description":"Advanced filesystem operations with strict security boundaries for AI agents",
            "repository":{"url":"https://github.com/Digital-Defiance/ai-capabilities-suite","source":"github"},
            "version":"0.1.9",
            "packages":[
                {
                    "registryType":"npm",
                    "identifier":"@ai-capabilities-suite/mcp-filesystem",
                    "version":"0.1.9",
                    "transport":{"type":"stdio"},
                    "environmentVariables":[
                        {
                            "description":"Absolute path to workspace directory (all operations confined here)",
                            "isRequired":true,
                            "format":"string",
                            "name":"WORKSPACE_ROOT"
                        }
                    ]
                }
            ]
        }
    }"#;

    const REMOTE_RESPONSE: &str = r#"{
        "server":{
            "$schema":"https://static.modelcontextprotocol.io/schemas/2025-12-11/server.schema.json",
            "name":"ac.tandem/docs-mcp",
            "description":"Remote MCP server for Tandem docs, install guides, SDKs, workflows, and agent setup help.",
            "repository":{"url":"https://github.com/frumu-ai/tandem","source":"github"},
            "version":"0.3.0",
            "remotes":[{"type":"streamable-http","url":"https://tandem.ac/mcp"}]
        }
    }"#;
}
