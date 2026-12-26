use super::{At, Check, Example, rules::*};
use crate::core::{Content, Provenance, ReviewStatus, Timestamp};
use serde_json::Value;

pub(super) fn inspect(c: &mut Check<'_>, e: &Example) {
    for (i, t) in e.turns.iter().enumerate() {
        for (j, b) in t.blocks.iter().enumerate() {
            let Content::Thinking(v) = &b.content else {
                continue;
            };
            let at = At::turn(i, t).block(j, b);
            if v.channel.as_deref().is_none_or(|s| s.trim().is_empty()) {
                c.issue(PRV012, at, "/data/channel");
            }
            let p = "/data/provenance";
            match &v.provenance {
                None => c.issue(PRV001, at, p),
                Some(Provenance::Other { origin, .. }) => c.issue(
                    if origin.trim().is_empty() {
                        PRV003
                    } else {
                        PRV002
                    },
                    at,
                    "/data/provenance/origin",
                ),
                Some(Provenance::Recorded { extra }) => {
                    if extra.contains_key("review_status") {
                        c.issue(PRV013, at, p)
                    }
                }
                Some(Provenance::Manual { extra }) => {
                    if [
                        "provider",
                        "model_id",
                        "generated_at",
                        "source_example_id",
                        "parameters",
                        "review_status",
                    ]
                    .iter()
                    .any(|k| extra.contains_key(*k))
                    {
                        c.issue(PRV013, at, p)
                    }
                }
                Some(Provenance::Synthetic(g)) => {
                    for (key, s, rule) in [
                        ("provider", &g.provider, PRV004),
                        ("model_id", &g.model_id, PRV005),
                        ("source_example_id", &g.source_example_id, PRV006),
                    ] {
                        if s.trim().is_empty() {
                            c.issue(rule, at, &format!("{p}/{key}"))
                        }
                    }
                    if g.parameters.is_empty() {
                        c.issue(PRV014, at, "/data/provenance/parameters")
                    }
                    match g.review_status {
                        ReviewStatus::Pending => {
                            c.issue(PRV010, at, "/data/provenance/review_status")
                        }
                        ReviewStatus::Rejected => {
                            c.issue(PRV011, at, "/data/provenance/review_status")
                        }
                        ReviewStatus::Approved => {}
                    }
                }
            }
        }
    }
}

/// Report all missing synthetic attributes even when v1 decoding stops at the first one.
pub(super) fn missing_fields(v: &Value) -> Vec<(&'static str, Rule)> {
    let mut problems = Vec::new();
    for (key, rule) in [
        ("provider", PRV004),
        ("model_id", PRV005),
        ("source_example_id", PRV006),
    ] {
        if v[key].as_str().is_none_or(|s| s.trim().is_empty()) {
            problems.push((key, rule))
        }
    }
    if v["generated_at"]
        .as_str()
        .is_none_or(|s| Timestamp::try_from(s.to_owned()).is_err())
    {
        problems.push(("generated_at", PRV007))
    }
    if !v["parameters"].is_object() {
        problems.push(("parameters", PRV008))
    }
    if !matches!(
        v["review_status"].as_str(),
        Some("pending" | "approved" | "rejected")
    ) {
        problems.push(("review_status", PRV009))
    }
    problems
}
