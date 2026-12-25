use super::{At, Check, Example, Findings, Profile, indices, rules::*};
use crate::core::{Content, CoreError, Dataset, Json};
use serde_json::Value;
use std::sync::LazyLock;

static V1: LazyLock<jsonschema::Validator> = LazyLock::new(|| {
    let schema: Value =
        serde_json::from_str(include_str!("../../../docs/schema/studio-v1.schema.json"))
            .expect("embedded schema");
    jsonschema::draft202012::new(&schema).expect("Studio v1 schema compiles")
});

pub(super) fn inspect(c: &mut Check<'_>, e: &Example) {
    if e.id.trim().is_empty() {
        c.issue(STR005, At::default(), "/id")
    }
    if e.dataset_id.trim().is_empty() {
        c.issue(STR005, At::default(), "/dataset_id")
    }
    if e.dataset_id != c.dataset {
        c.issue(STR007, At::default(), "/dataset_id")
    }
    if e.turns.iter().all(|t| t.blocks.is_empty()) {
        c.issue(STR011, At::default(), "/turns")
    }
    for (i, t) in e.turns.iter().enumerate() {
        let at = At::turn(i, t);
        if t.id.trim().is_empty() {
            c.issue(STR005, at, "/id")
        }
        if t.blocks.is_empty() {
            c.issue(STR012, at, "/blocks")
        }
        for (j, b) in t.blocks.iter().enumerate() {
            let at = at.block(j, b);
            if b.id.trim().is_empty() {
                c.issue(STR005, at, "/id")
            }
            if matches!(b.content, Content::Opaque { .. }) {
                c.issue(STR010, at, "/kind")
            }
        }
    }
}

fn classify(path: &str, reason: &str) -> Rule {
    if reason.contains("surrogate") || reason.contains("unexpected end of hex escape") {
        return TXT006;
    }
    if reason.contains("duplicate object key") {
        return STR001;
    }
    if path.ends_with("/meta") {
        return STR008;
    }
    let key = path.rsplit('/').next().unwrap_or_default();
    if path.contains("/data/provenance") {
        return match key {
            "provider" => PRV004,
            "model_id" => PRV005,
            "source_example_id" => PRV006,
            "generated_at" => PRV007,
            "parameters" => PRV008,
            "review_status" => PRV009,
            _ => PRV003,
        };
    }
    if path.contains("/blocks/") && path.contains("/data") {
        return match key {
            "name" => TOOL003,
            "call_id" => TOOL001,
            "arguments" => TOOL004,
            "output" => TOOL014,
            "schema" => TOOL005,
            _ => STR009,
        };
    }
    if reason == "missing field" {
        return STR003;
    }
    if matches!(key, "id" | "dataset_id") {
        return STR005;
    }
    STR004
}

pub fn invalid_record(
    dataset: &str,
    id: Option<&str>,
    error: &CoreError,
    profile: &Profile,
) -> Findings {
    let (rule, path) = match error {
        CoreError::UnsupportedVersion(_) => (STR002, "/schema_version"),
        CoreError::DuplicateId { path, .. } => (STR006, path.as_str()),
        CoreError::Invalid { path, reason } => (classify(path, reason), path.as_str()),
        _ => (STR013, ""),
    };
    let mut c = Check::new(profile, dataset, id);
    c.issue(rule, At::default(), path);
    c.result
}

fn locate(result: &mut Findings, raw: &Value) {
    for issue in &mut result.issues {
        let (i, j) = indices(&issue.pointer);
        let Some(i) = i else { continue };
        let turn = &raw["turns"][i];
        issue.turn_id = turn["id"].as_str().map(str::to_owned);
        issue.block_id = j
            .and_then(|j| turn["blocks"][j]["id"].as_str())
            .map(str::to_owned);
    }
}

/// Validate untrusted v1 bytes without requiring a successful import or mutating input.
/// When JSON is undecodable, the expected dataset is the only reliable identity.
pub fn validate_json(bytes: &[u8], expected: &str, profile: &Profile) -> Findings {
    let mut c = Check::new(profile, expected, None);
    let s = match std::str::from_utf8(bytes) {
        Err(err) => {
            c.detail(
                TXT006,
                At::default(),
                "",
                &format!("Байт {}.", err.valid_up_to() + 1),
            );
            return c.result;
        }
        Ok(s) => s,
    };
    if let Err(CoreError::Invalid { path, reason }) = Json::parse(s) {
        let rule = match classify(&path, &reason).code {
            "TXT006" => TXT006,
            _ if path.contains("/data/arguments") => TOOL004,
            _ => STR001,
        };
        c.issue(rule, At::default(), &path);
        return c.result;
    }
    let Ok(raw) = serde_json::from_str::<Value>(s) else {
        c.issue(STR001, At::default(), "");
        return c.result;
    };
    let id = raw["id"].as_str();
    let data = if raw["record"] == "dataset" {
        match Dataset::from_json(s) {
            Ok(d) => Findings {
                issues: super::validate_dataset(&d, None, profile),
                ..Default::default()
            },
            Err(err) => return invalid_record(id.unwrap_or(expected), None, &err, profile),
        }
    } else {
        match Example::from_json(s) {
            Ok(e) => super::validate_example(&e, expected, profile),
            Err(err) => {
                let mut result = invalid_record(expected, id, &err, profile);
                if let CoreError::Invalid { path, .. } = &err
                    && path.contains("/data/provenance/")
                {
                    let root = path.rsplit_once('/').unwrap().0;
                    if let Some(v) = raw.pointer(root)
                        && v["origin"] == "synthetic"
                    {
                        let mut missing = Check::new(profile, expected, id);
                        for (key, rule) in super::provenance::missing_fields(v) {
                            missing.issue(rule, At::default(), &format!("{root}/{key}"));
                        }
                        if !missing.result.issues.is_empty() {
                            result = missing.result;
                        }
                    }
                }
                locate(&mut result, &raw);
                return result;
            }
        }
    };
    // Persisted records already satisfy the typed v1 codec. For external bytes,
    // also verify the published schema, independent of the decoder.
    if !V1.is_valid(&raw) {
        let mut bad = Check::new(profile, expected, id);
        bad.issue(STR004, At::default(), "");
        return bad.result;
    }
    data
}
