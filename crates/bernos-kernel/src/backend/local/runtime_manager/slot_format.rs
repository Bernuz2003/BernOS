use std::path::Path;

const SLOT_FORMAT_SCHEMA_VERSION: &str = "llamacpp-slot-v1";

pub(crate) fn current_slot_format_tag() -> String {
    let config = &crate::config::kernel_config().external_llamacpp;
    format!(
        "{}__k-{}__v-{}",
        SLOT_FORMAT_SCHEMA_VERSION,
        sanitize_slot_format_component(&config.cache_type_k),
        sanitize_slot_format_component(&config.cache_type_v)
    )
}

pub(crate) fn build_swap_snapshot_filename(pid: u64, slot_id: u64, timestamp_ns: u128) -> String {
    format!(
        "pid_{}_slot_{}_{}__{}.swap",
        pid,
        slot_id,
        timestamp_ns,
        current_slot_format_tag()
    )
}

pub(crate) fn slot_snapshot_incompatibility_detail(path: &Path) -> Option<String> {
    let is_swap_snapshot = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("swap"));
    if !is_swap_snapshot {
        return None;
    }

    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let expected_tag = current_slot_format_tag();
    if filename.contains(expected_tag.as_str()) {
        return None;
    }

    Some(format!(
        "Snapshot '{}' is incompatible with the current llama.cpp slot format '{}'. Clear stale resident slot snapshots or regenerate them under the current KV cache configuration.",
        path.display(),
        expected_tag
    ))
}

fn sanitize_slot_format_component(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "unset".to_string();
    }

    trimmed
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn swap_snapshot_filename_embeds_current_slot_format_tag() {
        let filename = build_swap_snapshot_filename(9, 7, 123);
        assert!(filename.ends_with(".swap"));
        assert!(filename.contains("pid_9_slot_7_123"));
        assert!(filename.contains(current_slot_format_tag().as_str()));
    }

    #[test]
    fn slot_snapshot_compatibility_flags_stale_suffixes() {
        let stale =
            Path::new("workspace/swap/pid_1_slot_7_123__llamacpp-slot-v0__k-f16__v-f16.swap");
        let detail = slot_snapshot_incompatibility_detail(stale).expect("stale suffix must fail");
        assert!(detail.contains("incompatible"));

        let current = format!(
            "workspace/swap/pid_1_slot_7_123__{}.swap",
            current_slot_format_tag()
        );
        assert_eq!(
            slot_snapshot_incompatibility_detail(Path::new(&current)),
            None
        );
    }
}
