use std::collections::HashMap;

/// Build a map from model name variants to canonical LiteLLM pricing keys.
/// This handles cases where Claude Code reports "claude-opus-4-6" but LiteLLM
/// indexes it as "claude-opus-4-6" (usually matches), or dated variants like
/// "claude-sonnet-4-6-20250514" that need to map to "claude-sonnet-4-6".
pub fn build_alias_map() -> HashMap<String, String> {
    let mut map = HashMap::new();

    // Claude model aliases - map dated versions to base versions
    // Claude 4.6 family
    map.insert("claude-opus-4-6-20260205".into(), "claude-opus-4-6".into());
    map.insert(
        "claude-sonnet-4-6-20260205".into(),
        "claude-sonnet-4-6".into(),
    );

    // Claude 4.5 family
    map.insert("claude-opus-4-5-20251101".into(), "claude-opus-4-5".into());
    map.insert(
        "claude-sonnet-4-5-20250929".into(),
        "claude-sonnet-4-5".into(),
    );
    map.insert(
        "claude-haiku-4-5-20251001".into(),
        "claude-haiku-4-5".into(),
    );

    // Claude 4 family
    map.insert("claude-opus-4-20250514".into(), "claude-opus-4-1".into());
    map.insert("claude-opus-4-1-20250805".into(), "claude-opus-4-1".into());
    map.insert(
        "claude-sonnet-4-20250514".into(),
        "claude-sonnet-4-5".into(),
    );
    map.insert("claude-4-opus-20250514".into(), "claude-opus-4-1".into());
    map.insert(
        "claude-4-sonnet-20250514".into(),
        "claude-sonnet-4-5".into(),
    );

    // Claude 3.x family
    map.insert(
        "claude-3-7-sonnet-20250219".into(),
        "claude-3-7-sonnet-20250219".into(),
    );
    map.insert(
        "claude-3-5-sonnet-20241022".into(),
        "claude-sonnet-4-5".into(),
    );
    map.insert(
        "claude-3-5-haiku-20241022".into(),
        "claude-haiku-4-5".into(),
    );
    map.insert(
        "claude-3-opus-20240229".into(),
        "claude-3-opus-20240229".into(),
    );
    map.insert(
        "claude-3-haiku-20240307".into(),
        "claude-3-haiku-20240307".into(),
    );

    // GPT/Codex aliases
    map.insert("gpt-5-codex".into(), "gpt-5".into());
    map.insert("gpt-4.1".into(), "gpt-4.1".into());
    map.insert("gpt-4.1-mini".into(), "gpt-4.1-mini".into());
    map.insert("gpt-4.1-nano".into(), "gpt-4.1-nano".into());

    map
}

/// Try to resolve a model name to a canonical LiteLLM pricing key.
/// First checks the alias map, then tries the name as-is, then tries
/// stripping date suffixes.
pub fn resolve_model_name(model: &str, alias_map: &HashMap<String, String>) -> String {
    // Direct alias match
    if let Some(canonical) = alias_map.get(model) {
        return canonical.clone();
    }

    // Try as-is (many models match directly)
    // The caller will check if this exists in pricing data

    // Try stripping date suffix (e.g., "claude-opus-4-6-20260205" -> "claude-opus-4-6")
    // Date suffixes are typically 8 digits at the end after a hyphen
    if let Some(pos) = model.rfind('-') {
        let suffix = &model[pos + 1..];
        if suffix.len() == 8 && suffix.chars().all(|c| c.is_ascii_digit()) {
            let base = &model[..pos];
            if let Some(canonical) = alias_map.get(base) {
                return canonical.clone();
            }
            return base.to_string();
        }
    }

    model.to_string()
}
