use super::{At, Check, Diagnostic, Example, Profile, Rule, rules::*};
use crate::core::{Content, Dataset, Provenance, ReviewStatus, Role};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Facts {
    pub turns: usize,
    pub characters: usize,
    pub blocks: BTreeMap<String, usize>,
    pub roles: BTreeMap<String, usize>,
    pub origins: BTreeMap<String, usize>,
    pub unapproved: usize,
    pub empty: bool,
    pub unanswered: bool,
    pub invalid_tools: bool,
    pub opaque: bool,
    pub long: bool,
}
impl Facts {
    pub(super) fn note(&mut self, rule: Rule) {
        match rule.code {
            "STR011" => self.empty = true,
            "STR010" => self.opaque = true,
            "DIA003" => self.unanswered = true,
            "SET002" => self.long = true,
            "TOOL001" | "TOOL002" | "TOOL003" | "TOOL004" | "TOOL005" | "TOOL006" | "TOOL007"
            | "TOOL008" | "TOOL009" | "TOOL014" => self.invalid_tools = true,
            _ => {}
        }
    }
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Statistics {
    pub examples: usize,
    pub turns: usize,
    pub characters: usize,
    pub blocks: BTreeMap<String, usize>,
    pub roles: BTreeMap<String, usize>,
    pub origins: BTreeMap<String, usize>,
    pub turn_counts: BTreeMap<String, usize>,
    pub unapproved: usize,
    pub empty: usize,
    pub unanswered: usize,
    pub invalid_tools: usize,
    pub opaque: usize,
    pub long: usize,
    pub duplicate_groups: usize,
    pub duplicate_examples: usize,
}

fn merge(into: &mut BTreeMap<String, usize>, data: BTreeMap<String, usize>) {
    for (name, n) in data {
        *into.entry(name).or_default() += n;
    }
}
impl Statistics {
    pub fn add(&mut self, f: Facts) {
        self.examples += 1;
        self.turns += f.turns;
        self.characters += f.characters;
        self.unapproved += f.unapproved;
        self.empty += usize::from(f.empty);
        self.unanswered += usize::from(f.unanswered);
        self.invalid_tools += usize::from(f.invalid_tools);
        self.opaque += usize::from(f.opaque);
        self.long += usize::from(f.long);
        let bucket = match f.turns {
            0 => "0",
            1 => "1",
            2 => "2",
            3..=5 => "3–5",
            6..=10 => "6–10",
            11..=20 => "11–20",
            _ => "21+",
        };
        *self.turn_counts.entry(bucket.into()).or_default() += 1;
        merge(&mut self.blocks, f.blocks);
        merge(&mut self.roles, f.roles);
        merge(&mut self.origins, f.origins);
    }
}

pub(super) fn observe(c: &mut Check<'_>, e: &Example) {
    let facts = &mut c.result.facts;
    facts.turns = e.turns.len();
    for t in &e.turns {
        let role = match t.role {
            Some(Role::User) => "user",
            Some(Role::Assistant) => "assistant",
            Some(Role::System) => "system",
            Some(Role::Tool) => "tool",
            Some(Role::Other(_)) => "other",
            None => "none",
        };
        *facts.roles.entry(role.into()).or_default() += 1;
        for b in &t.blocks {
            let name = if matches!(b.content, Content::Opaque { .. }) {
                "opaque"
            } else {
                b.content.kind()
            };
            *facts.blocks.entry(name.into()).or_default() += 1;
            if let Content::Thinking(v) = &b.content {
                let origin = match &v.provenance {
                    Some(Provenance::Recorded { .. }) => "recorded",
                    Some(Provenance::Manual { .. }) => "manual",
                    Some(Provenance::Synthetic(g)) => {
                        facts.unapproved += usize::from(g.review_status != ReviewStatus::Approved);
                        "synthetic"
                    }
                    _ => "unknown",
                };
                *facts.origins.entry(origin.into()).or_default() += 1;
            }
        }
    }
    let chars = facts.characters;
    if chars > c.profile.example_limit {
        c.detail(
            SET002,
            At::default(),
            "/turns",
            &format!("Символов {chars}, порог {}.", c.profile.example_limit),
        );
    }
}

/// Whole-corpus count is supplied only for a complete snapshot.
pub fn validate_dataset(d: &Dataset, actual: Option<u64>, profile: &Profile) -> Vec<Diagnostic> {
    if let Err(e) = d.validate() {
        return super::invalid_record(&d.id, None, &e, profile).issues;
    }
    let mut c = Check::new(profile, &d.id, None);
    if d.id.trim().is_empty() {
        c.issue(STR005, At::default(), "/id")
    }
    super::content::metadata(&mut c, At::default(), d.meta.as_ref());
    if let Some(total) = actual {
        if total == 0 {
            c.issue(SET003, At::default(), "/example_count")
        }
        if d.example_count.is_some_and(|n| n != total) {
            c.issue(SET004, At::default(), "/example_count")
        }
    }
    c.result.issues
}

pub fn duplicate(
    dataset: &str,
    id: &str,
    first: &str,
    n: usize,
    profile: &Profile,
) -> Vec<Diagnostic> {
    let mut c = Check::new(profile, dataset, Some(id));
    c.detail(
        SET001,
        At::default(),
        "/turns",
        &format!("В группе {n} записей. Первая запись — {first}."),
    );
    c.result.issues
}
