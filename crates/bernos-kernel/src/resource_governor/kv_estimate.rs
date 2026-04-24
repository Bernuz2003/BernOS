use crate::model_catalog::{ModelMetadata, ResolvedModelTarget};
use crate::prompting::PromptFamily;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct KvGeometry {
    pub(crate) layer_count: u64,
    pub(crate) kv_head_count: u64,
    pub(crate) key_length: u64,
    pub(crate) value_length: u64,
}

impl KvGeometry {
    fn bytes_per_token(self, cache_type_k: &str, cache_type_v: &str) -> u64 {
        let per_head_k = quantized_bytes(self.key_length, kv_cache_type_ratio(cache_type_k));
        let per_head_v = quantized_bytes(self.value_length, kv_cache_type_ratio(cache_type_v));
        self.layer_count
            .saturating_mul(self.kv_head_count)
            .saturating_mul(per_head_k.saturating_add(per_head_v))
    }
}

pub(crate) fn estimate_kv_cache_bytes(target: &ResolvedModelTarget) -> Option<u64> {
    let metadata = target.metadata()?;
    let context_window_tokens = metadata.max_context_tokens?;
    let geometry = explicit_kv_geometry(metadata)
        .or_else(|| infer_kv_geometry(target.family(), &target.logical_model_id()))?;
    Some(
        geometry
            .bytes_per_token(
                &crate::config::kernel_config()
                    .external_llamacpp
                    .cache_type_k,
                &crate::config::kernel_config()
                    .external_llamacpp
                    .cache_type_v,
            )
            .saturating_mul(context_window_tokens as u64),
    )
}

fn explicit_kv_geometry(metadata: &ModelMetadata) -> Option<KvGeometry> {
    Some(KvGeometry {
        layer_count: metadata.attention_layer_count? as u64,
        kv_head_count: metadata.attention_head_count_kv? as u64,
        key_length: metadata.attention_key_length? as u64,
        value_length: metadata
            .attention_value_length
            .or(metadata.attention_key_length)? as u64,
    })
}

fn infer_kv_geometry(family: PromptFamily, logical_model_id: &str) -> Option<KvGeometry> {
    let scale_b = infer_parameter_scale_billions(logical_model_id);
    match family {
        PromptFamily::Llama => {
            if scale_b <= 8 {
                Some(KvGeometry {
                    layer_count: 32,
                    kv_head_count: 8,
                    key_length: 128,
                    value_length: 128,
                })
            } else if scale_b <= 70 {
                Some(KvGeometry {
                    layer_count: 80,
                    kv_head_count: 8,
                    key_length: 128,
                    value_length: 128,
                })
            } else {
                None
            }
        }
        PromptFamily::Qwen => {
            if scale_b <= 14 {
                Some(KvGeometry {
                    layer_count: 48,
                    kv_head_count: 8,
                    key_length: 128,
                    value_length: 128,
                })
            } else if scale_b <= 32 {
                Some(KvGeometry {
                    layer_count: 64,
                    kv_head_count: 8,
                    key_length: 128,
                    value_length: 128,
                })
            } else if scale_b <= 72 {
                Some(KvGeometry {
                    layer_count: 80,
                    kv_head_count: 8,
                    key_length: 128,
                    value_length: 128,
                })
            } else {
                None
            }
        }
        PromptFamily::Mistral => {
            if scale_b <= 12 {
                Some(KvGeometry {
                    layer_count: 32,
                    kv_head_count: 8,
                    key_length: 128,
                    value_length: 128,
                })
            } else if scale_b <= 24 {
                Some(KvGeometry {
                    layer_count: 56,
                    kv_head_count: 8,
                    key_length: 128,
                    value_length: 128,
                })
            } else {
                None
            }
        }
        PromptFamily::Unknown => None,
    }
}

fn infer_parameter_scale_billions(label: &str) -> u64 {
    let lowered = label.trim().to_ascii_lowercase();
    let mut best = 0_u64;
    let mut current = String::new();

    for ch in lowered.chars() {
        if ch.is_ascii_digit() {
            current.push(ch);
            continue;
        }
        if ch == 'b' && !current.is_empty() {
            best = best.max(current.parse::<u64>().unwrap_or(0));
        }
        current.clear();
    }

    best.max(1)
}

fn kv_cache_type_ratio(cache_type: &str) -> (u64, u64) {
    match cache_type.trim().to_ascii_lowercase().as_str() {
        "f32" => (4, 1),
        "f16" | "bf16" => (2, 1),
        "q8_0" => (34, 32),
        "q4_0" | "iq4_nl" => (18, 32),
        "q4_1" => (20, 32),
        "q5_0" => (22, 32),
        "q5_1" => (24, 32),
        _ => (4, 1),
    }
}

fn quantized_bytes(elements: u64, ratio: (u64, u64)) -> u64 {
    let (num, den) = ratio;
    elements.saturating_mul(num).saturating_add(den - 1) / den
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::resolve_driver_for_model;
    use crate::model_catalog::ResolvedModelTarget;

    #[test]
    fn explicit_metadata_geometry_uses_runtime_cache_types() {
        let target = ResolvedModelTarget::local(
            Some("qwen-explicit".to_string()),
            "explicit.gguf".into(),
            PromptFamily::Qwen,
            None,
            Some(ModelMetadata {
                max_context_tokens: Some(4096),
                attention_layer_count: Some(48),
                attention_head_count_kv: Some(8),
                attention_key_length: Some(128),
                attention_value_length: Some(128),
                ..ModelMetadata::default()
            }),
            resolve_driver_for_model(PromptFamily::Qwen, None, Some("external-llamacpp"))
                .expect("resolve driver"),
        );

        let bytes = estimate_kv_cache_bytes(&target).expect("explicit estimate");
        assert!(bytes > 0);
    }

    #[test]
    fn heuristic_geometry_recognizes_family_scale_patterns() {
        let llama = infer_kv_geometry(PromptFamily::Llama, "Meta-Llama-3.1-8B-Instruct");
        assert_eq!(
            llama,
            Some(KvGeometry {
                layer_count: 32,
                kv_head_count: 8,
                key_length: 128,
                value_length: 128,
            })
        );

        let qwen = infer_kv_geometry(PromptFamily::Qwen, "Qwen2.5-14B-Instruct");
        assert_eq!(
            qwen,
            Some(KvGeometry {
                layer_count: 48,
                kv_head_count: 8,
                key_length: 128,
                value_length: 128,
            })
        );
    }

    #[test]
    fn quantized_cache_ratios_match_ggml_block_layouts() {
        assert_eq!(quantized_bytes(32, kv_cache_type_ratio("q4_0")), 18);
        assert_eq!(quantized_bytes(32, kv_cache_type_ratio("q8_0")), 34);
    }
}
