//! Diagnostic checks only. All validators borrow their input and return findings.
mod content;
mod conversation;
mod dataset;
mod provenance;
pub mod rules;
mod structural;
mod tool;

use crate::core::{Block, Example, Turn};
pub use dataset::{Facts, Statistics, duplicate, validate_dataset};
pub use rules::{Level, Preset, Profile, RULES, Rule};
use serde::{Deserialize, Serialize};
pub use structural::{invalid_record, validate_json};
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: String,
    pub category: String,
    pub level: Level,
    pub title: String,
    pub description: String,
    pub suggestion: String,
    pub dataset_id: String,
    pub example_id: Option<String>,
    pub turn_id: Option<String>,
    pub block_id: Option<String>,
    pub pointer: String,
}
#[derive(Default, Debug)]
pub struct Findings {
    pub issues: Vec<Diagnostic>,
    pub facts: Facts,
}

struct Check<'a> {
    profile: &'a Profile,
    dataset: &'a str,
    id: Option<&'a str>,
    result: Findings,
}
#[derive(Clone, Copy, Default)]
struct At<'a> {
    turn: Option<(usize, &'a Turn)>,
    block: Option<(usize, &'a Block)>,
}
impl<'a> At<'a> {
    fn turn(index: usize, turn: &'a Turn) -> Self {
        Self {
            turn: Some((index, turn)),
            block: None,
        }
    }
    fn block(self, index: usize, block: &'a Block) -> Self {
        Self {
            block: Some((index, block)),
            ..self
        }
    }
}
impl<'a> Check<'a> {
    fn new(profile: &'a Profile, dataset: &'a str, id: Option<&'a str>) -> Self {
        Self {
            profile,
            dataset,
            id,
            result: Findings::default(),
        }
    }
    fn issue(&mut self, rule: Rule, at: At<'_>, suffix: &str) {
        self.detail(rule, at, suffix, "")
    }
    fn detail(&mut self, rule: Rule, at: At<'_>, suffix: &str, detail: &str) {
        self.result.facts.note(rule);
        let level = self.profile.level(rule);
        if level == Level::Off {
            return;
        }
        let mut pointer = String::new();
        if let Some((i, _)) = at.turn {
            pointer = format!("/turns/{i}");
        }
        if let Some((j, _)) = at.block {
            pointer.push_str(&format!("/blocks/{j}"));
        }
        pointer.push_str(suffix);
        self.result.issues.push(Diagnostic {
            code: rule.code.into(),
            category: rule.category.into(),
            level,
            title: rule.title.into(),
            description: if detail.is_empty() {
                rule.description.into()
            } else {
                format!("{} {detail}", rule.description)
            },
            suggestion: rule.suggestion.into(),
            dataset_id: self.dataset.into(),
            example_id: self.id.map(str::to_owned),
            turn_id: at.turn.map(|(_, v)| v.id.clone()),
            block_id: at.block.map(|(_, v)| v.id.clone()),
            pointer,
        });
    }
}
pub fn validate_example(e: &Example, expected: &str, profile: &Profile) -> Findings {
    if let Err(error) = e.validate() {
        let mut result = invalid_record(expected, Some(&e.id), &error, profile);
        for issue in &mut result.issues {
            let (i, j) = indices(&issue.pointer);
            if let Some(t) = i.and_then(|i| e.turns.get(i)) {
                issue.turn_id = Some(t.id.clone());
                issue.block_id = j.and_then(|j| t.blocks.get(j)).map(|b| b.id.clone());
            }
        }
        return result;
    }
    let mut c = Check::new(profile, expected, Some(&e.id));
    structural::inspect(&mut c, e);
    content::inspect(&mut c, e);
    conversation::inspect(&mut c, e);
    tool::inspect(&mut c, e);
    provenance::inspect(&mut c, e);
    dataset::observe(&mut c, e);
    c.result
}
/// Count broken call/result links independently of a user's display filters.
pub fn broken_links(e: &Example) -> usize {
    let mut profile = Profile::preset(Preset::Custom);
    profile.rules.insert("TOOL005".into(), Level::Off);
    let mut check = Check::new(&profile, &e.dataset_id, Some(&e.id));
    tool::inspect(&mut check, e);
    check
        .result
        .issues
        .iter()
        .filter(|d| {
            matches!(
                d.code.as_str(),
                "TOOL001" | "TOOL002" | "TOOL006" | "TOOL007" | "TOOL008" | "TOOL009"
            )
        })
        .count()
}
pub(crate) fn indices(pointer: &str) -> (Option<usize>, Option<usize>) {
    let mut path = pointer.split('/').skip(1);
    let i = if path.next() == Some("turns") {
        path.next().and_then(|v| v.parse().ok())
    } else {
        None
    };
    let j = if path.next() == Some("blocks") {
        path.next().and_then(|v| v.parse().ok())
    } else {
        None
    };
    (i, j)
}
