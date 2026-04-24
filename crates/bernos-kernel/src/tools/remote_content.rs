use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::error::ToolError;
use super::invocation::ToolContext;
use super::path_guard::display_path;
use crate::workspace::layout::remote_content_session_root;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RemoteContentAcquisitionClass {
    WebHtmlFetch,
    JsonApiFetch,
    DownloadTransfer,
    SearchIngestion,
}

impl RemoteContentAcquisitionClass {
    fn as_str(self) -> &'static str {
        match self {
            Self::WebHtmlFetch => "web-html-fetch",
            Self::JsonApiFetch => "json-api-fetch",
            Self::DownloadTransfer => "download-transfer",
            Self::SearchIngestion => "search-ingestion",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RemoteContentCaptureMode {
    InlineLimited(usize),
    Full,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RemoteContentArtifact {
    pub(crate) stored_path: String,
    pub(crate) bytes_written: usize,
    pub(crate) captured_body: Vec<u8>,
    pub(crate) capture_truncated: bool,
}

pub(crate) fn persist_remote_response_artifact(
    tool_name: &str,
    source_url: &str,
    final_url: &str,
    content_type: Option<&str>,
    acquisition: RemoteContentAcquisitionClass,
    ctx: &ToolContext,
    mut reader: impl Read,
    capture_mode: RemoteContentCaptureMode,
) -> Result<RemoteContentArtifact, ToolError> {
    let directory = remote_content_session_root(ctx.session_id.as_deref(), ctx.pid)
        .map_err(|err| ToolError::Internal(format!("remote artifact root: {err}")))?;
    let artifact_name = build_artifact_name(source_url, final_url, content_type, acquisition);
    let final_path = directory.join(&artifact_name);
    let tmp_path = directory.join(format!("{artifact_name}.tmp"));
    let mut file = File::create(&tmp_path).map_err(|err| {
        ToolError::ExecutionFailed(
            tool_name.into(),
            format!(
                "Failed to create remote artifact '{}': {err}",
                tmp_path.display()
            ),
        )
    })?;

    let mut bytes_written = 0usize;
    let mut captured_body = Vec::new();
    let mut capture_truncated = false;
    let mut buffer = [0u8; 16 * 1024];

    loop {
        let read = reader.read(&mut buffer).map_err(|err| {
            ToolError::ExecutionFailed(tool_name.into(), format!("Read failed: {err}"))
        })?;
        if read == 0 {
            break;
        }

        file.write_all(&buffer[..read]).map_err(|err| {
            ToolError::ExecutionFailed(tool_name.into(), format!("Artifact write failed: {err}"))
        })?;
        bytes_written = bytes_written.saturating_add(read);

        match capture_mode {
            RemoteContentCaptureMode::Full => captured_body.extend_from_slice(&buffer[..read]),
            RemoteContentCaptureMode::InlineLimited(limit) => {
                let remaining = limit.saturating_sub(captured_body.len());
                if remaining == 0 {
                    capture_truncated = true;
                } else {
                    let take = remaining.min(read);
                    captured_body.extend_from_slice(&buffer[..take]);
                    if take < read {
                        capture_truncated = true;
                    }
                }
            }
        }
    }

    drop(file);
    fs::rename(&tmp_path, &final_path).map_err(|err| {
        ToolError::ExecutionFailed(
            tool_name.into(),
            format!(
                "Failed to finalize remote artifact '{}' -> '{}': {err}",
                tmp_path.display(),
                final_path.display()
            ),
        )
    })?;

    let stored_path = display_path(&final_path)
        .map_err(|err| ToolError::Internal(format!("display remote artifact path: {err}")))?;

    Ok(RemoteContentArtifact {
        stored_path,
        bytes_written,
        captured_body,
        capture_truncated,
    })
}

fn build_artifact_name(
    source_url: &str,
    final_url: &str,
    content_type: Option<&str>,
    acquisition: RemoteContentAcquisitionClass,
) -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_else(|_| Duration::from_secs(0))
        .as_millis();
    let stem = sanitize_component(final_url)
        .or_else(|| sanitize_component(source_url))
        .unwrap_or_else(|| "remote-content".to_string());
    let extension = guess_extension(content_type, final_url, source_url);
    format!("{}-{}-{}.{}", acquisition.as_str(), ts, stem, extension)
}

fn guess_extension(content_type: Option<&str>, final_url: &str, source_url: &str) -> &'static str {
    let lower = content_type
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    if lower.contains("html") {
        return "html";
    }
    if lower.contains("json") {
        return "json";
    }
    if lower.contains("xml") {
        return "xml";
    }
    if lower.starts_with("text/") {
        return "txt";
    }

    extension_from_url(final_url)
        .or_else(|| extension_from_url(source_url))
        .unwrap_or("bin")
}

fn extension_from_url(url: &str) -> Option<&'static str> {
    let path = url.split('?').next().unwrap_or(url);
    let extension = Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.trim().to_ascii_lowercase())?;
    match extension.as_str() {
        "html" | "htm" => Some("html"),
        "json" => Some("json"),
        "txt" | "text" | "md" | "markdown" => Some("txt"),
        "xml" => Some("xml"),
        "csv" => Some("csv"),
        "pdf" => Some("pdf"),
        "png" => Some("png"),
        "jpg" | "jpeg" => Some("jpg"),
        _ => None,
    }
}

fn sanitize_component(value: &str) -> Option<String> {
    let mut sanitized = String::new();
    let mut last_dash = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            sanitized.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            sanitized.push('-');
            last_dash = true;
        }
        if sanitized.len() >= 48 {
            break;
        }
    }

    let trimmed = sanitized.trim_matches('-').to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}
