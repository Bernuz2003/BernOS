use std::fs;
use std::path::{Path, PathBuf};

use crate::config::{McpServerConfig, McpTransportConfig, McpTrustLevel};
use crate::storage::StorageService;
use crate::transport::Client;

pub(crate) fn unique_temp_dir(prefix: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("system time")
        .as_nanos();
    std::env::temp_dir().join(format!("{prefix}-{unique}"))
}

pub(crate) fn open_storage(path: &Path) -> StorageService {
    StorageService::open(path).expect("open storage")
}

pub(crate) fn write_server_script(dir: &Path, name: &str, contents: &str) -> PathBuf {
    let script_path = dir.join(name);
    fs::write(&script_path, contents).expect("write fake server");
    make_executable(&script_path);
    script_path
}

pub(crate) fn discovery_only_stdio_server_script(server_name: &str) -> String {
    format!(
        r#"#!/bin/sh
while IFS= read -r line; do
  case "$line" in
    *'"method":"initialize"'*)
      printf '%s\n' '{{"jsonrpc":"2.0","id":1,"result":{{"protocolVersion":"2025-11-25","capabilities":{{"tools":{{"listChanged":true}},"prompts":{{"listChanged":false}},"resources":{{"listChanged":false}}}},"serverInfo":{{"name":"{server_name}","version":"1.0.0"}}}}}}'
      ;;
    *'"method":"notifications/initialized"'*)
      ;;
    *'"method":"tools/list"'*)
      printf '%s\n' '{{"jsonrpc":"2.0","id":2,"result":{{"tools":[{{"name":"echo","description":"Echo via fake MCP","inputSchema":{{"type":"object","required":["message"],"properties":{{"message":{{"type":"string"}}}},"additionalProperties":false}},"outputSchema":{{"type":"object","required":["echo"],"properties":{{"echo":{{"type":"string"}}}},"additionalProperties":false}},"annotations":{{"readOnlyHint":true,"idempotentHint":true}}}}]}}}}'
      ;;
    *'"method":"prompts/list"'*)
      printf '%s\n' '{{"jsonrpc":"2.0","id":3,"result":{{"prompts":[]}}}}'
      ;;
    *'"method":"resources/list"'*)
      printf '%s\n' '{{"jsonrpc":"2.0","id":4,"result":{{"resources":[]}}}}'
      ;;
  esac
done
"#,
        server_name = server_name
    )
}

pub(crate) fn stdio_server_config(id: &str, script_path: &Path, cwd: &Path) -> McpServerConfig {
    McpServerConfig {
        id: id.to_string(),
        label: Some(format!("{id} MCP")),
        enabled: true,
        capability_categories: Vec::new(),
        tool_prefix: Some(id.to_string()),
        exposed_tools: vec!["echo".to_string()],
        default_allowlisted: false,
        approval_required: false,
        roots_enabled: true,
        trust_level: McpTrustLevel::Trusted,
        transport: McpTransportConfig::Stdio {
            command: script_path.to_string_lossy().to_string(),
            args: Vec::new(),
            cwd: Some(cwd.to_path_buf()),
            env: Default::default(),
            timeout_ms: 5_000,
        },
    }
}

pub(crate) fn test_client() -> Client {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind listener");
    let addr = listener.local_addr().expect("listener addr");
    let join = std::thread::spawn(move || {
        let (stream, _) = listener.accept().expect("accept client");
        stream
    });

    let client_stream = std::net::TcpStream::connect(addr).expect("connect listener");
    let _server_stream = join.join().expect("join accept thread");
    Client::new(mio::net::TcpStream::from_std(client_stream), true)
}

fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let mut permissions = fs::metadata(path).expect("metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).expect("chmod +x");
    }
}
