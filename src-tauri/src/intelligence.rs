//! Local corpus measurements. Never writes to an example or invokes a provider.
use crate::{
    core::{Content, Example, Provenance, ReviewStatus, Role, Scope},
    validator::{self, Level, Profile},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const CATEGORIES: [&str; 13] = [
    "Mathematics",
    "Programming",
    "General Knowledge",
    "Reasoning",
    "Science",
    "Instruction Following",
    "Summarization",
    "Translation",
    "Tool Usage",
    "Agentic Tasks",
    "Dialogue",
    "Creative Writing",
    "Other",
];
pub const DIMENSIONS: [&str; 8] = [
    "structure",
    "response",
    "context",
    "thinking",
    "tools",
    "density",
    "redundancy",
    "overall",
];
pub const LENGTHS: [&str; 4] = ["0–255", "256–1023", "1024–4095", "4096+"];
pub const TASKS: [&str; 7] = [
    "agent",
    "tool",
    "translation",
    "summary",
    "dialogue",
    "instruction",
    "answer",
];
pub type Counts = BTreeMap<String, u64>;
#[derive(Serialize, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub categories: BTreeMap<String, Vec<String>>,
    pub targets: BTreeMap<String, f64>,
    pub similarity: f64,
    pub weak: u8,
    pub long: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            categories: BTreeMap::new(),
            targets: BTreeMap::new(),
            similarity: 0.72,
            weak: 65,
            long: 8192,
        }
    }
}
impl Settings {
    pub fn names(&self) -> Vec<String> {
        CATEGORIES
            .iter()
            .map(|s| s.to_string())
            .chain(self.categories.keys().cloned())
            .collect()
    }
    pub fn valid(&self) -> bool {
        if self.categories.len() > 40
            || self.weak > 100
            || !(0.3..=1.).contains(&self.similarity)
            || !(1..=8_388_608).contains(&self.long)
        {
            return false;
        }
        let mut names: BTreeSet<String> = CATEGORIES.iter().map(|s| s.to_lowercase()).collect();
        for (name, keywords) in &self.categories {
            if name.trim().is_empty()
                || name.trim() != name
                || name.len() > 128
                || name.contains([':', '\n'])
                || !names.insert(name.to_lowercase())
                || keywords.len() > 64
                || keywords
                    .iter()
                    .any(|k| k.trim().is_empty() || k.len() > 128)
            {
                return false;
            }
        }
        let mut totals = BTreeMap::<&str, f64>::new();
        for (key, v) in &self.targets {
            if !(0.0..=100.).contains(v) {
                return false;
            }
            if matches!(key.as_str(), "complex" | "multi" | "agent" | "thinking") {
                continue;
            }
            let Some((axis, bin)) = key.split_once(':') else {
                return false;
            };
            let known = match axis {
                "category" => self.names().iter().any(|c| c == bin),
                "task" => TASKS.contains(&bin),
                "length" => LENGTHS.contains(&bin),
                _ => false,
            };
            if !known {
                return false;
            }
            *totals.entry(axis).or_default() += v;
        }
        totals.values().all(|v| *v <= 100.0000001)
    }
}
pub fn normalize(text: &str) -> String {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}
fn meta(e: &Example, key: &str) -> Option<String> {
    let text = serde_json::from_str::<String>(e.meta.as_ref()?.get(key)?.as_str()).ok()?;
    (!text.trim().is_empty() && text.len() <= 128).then(|| text.trim().to_owned())
}
fn any(text: &str, parts: &[&str]) -> bool {
    parts.iter().any(|k| text.contains(k))
}
fn classify(
    e: &Example,
    cfg: &Settings,
    user: &str,
    agent: bool,
    calls: usize,
    users: usize,
) -> (String, &'static str) {
    let names = cfg.names();
    for tag in meta(e, "category").into_iter().chain(
        e.tags
            .iter()
            .flatten()
            .map(|s| s.strip_prefix("category:").unwrap_or(s).trim().to_owned()),
    ) {
        if let Some(name) = names
            .iter()
            .find(|k| k.to_lowercase() == tag.to_lowercase())
        {
            return (name.clone(), "label");
        }
    }
    for (name, keywords) in &cfg.categories {
        if keywords
            .iter()
            .any(|word| user.contains(&word.trim().to_lowercase()))
        {
            return (name.clone(), "custom");
        }
    }
    let category = if agent {
        "Agentic Tasks"
    } else if calls > 0 {
        "Tool Usage"
    } else if any(user, &["переведи", "перевод", "translate", "translation"]) {
        "Translation"
    } else if any(
        user,
        &[
            "резюм",
            "кратко излож",
            "суммариз",
            "summari",
            "tl;dr",
            "краткое содержание",
        ],
    ) {
        "Summarization"
    } else if any(
        user,
        &[
            "программ",
            "код на",
            "функци",
            "алгоритм",
            "python",
            "typescript",
            "javascript",
            "rust ",
            "sql ",
            "debug",
            "write code",
            "implement ",
            "function ",
            "```",
        ],
    ) {
        "Programming"
    } else if any(
        user,
        &[
            "математ",
            "реши",
            "вычисл",
            "уравнен",
            "интеграл",
            "производн",
            "calculate",
            "equation",
            "solve ",
            "math ",
            "integral",
            "derivative",
        ],
    ) || (user.chars().any(|c| c.is_ascii_digit())
        && user.contains(['+', '=', '×', '÷', '^', '*']))
    {
        "Mathematics"
    } else if any(
        user,
        &[
            "рассказ",
            "стих",
            "сочини",
            "сказку",
            "poem",
            "story",
            "creative writing",
        ],
    ) {
        "Creative Writing"
    } else if any(
        user,
        &[
            "логик",
            "докажи",
            "обоснуй",
            "почему",
            "reasoning",
            "prove ",
            "deduce",
            "puzzle",
        ],
    ) {
        "Reasoning"
    } else if any(
        user,
        &[
            "наук",
            "физик",
            "химич",
            "биолог",
            "энерги",
            "планет",
            "атом",
            "science",
            "physics",
            "biology",
            "chemistry",
            "gravity",
        ],
    ) {
        "Science"
    } else if any(
        user,
        &[
            "инструкц",
            "формате",
            "перечисли",
            "составь",
            "список",
            "follow ",
            "format ",
            "list ",
            "steps ",
            "json",
        ],
    ) {
        "Instruction Following"
    } else if users > 1 || any(user, &["диалог", "привет", "hello", "dialogue"]) {
        "Dialogue"
    } else if any(
        user,
        &[
            "кто ",
            "что ",
            "когда ",
            "где ",
            "what ",
            "when ",
            "who ",
            "where ",
        ],
    ) {
        "General Knowledge"
    } else {
        "Other"
    };
    (category.into(), "rules")
}
fn script_language(s: &str) -> &'static str {
    let mut latin = 0;
    let mut cyr = 0;
    let mut other = 0;
    for c in s.chars().filter(|c| c.is_alphabetic()) {
        if ('\u{400}'..='\u{52f}').contains(&c) {
            cyr += 1
        } else if c.is_ascii_alphabetic() {
            latin += 1
        } else {
            other += 1
        }
    }
    let n = latin + cyr + other;
    if n == 0 {
        "unknown"
    } else if latin * 5 >= 4 * n {
        "en? (Latin)"
    } else if cyr * 5 >= 4 * n {
        "ru? (Cyrillic)"
    } else if other * 5 >= 4 * n {
        "other"
    } else {
        "mixed"
    }
}
#[derive(Default)]
pub struct Corpus {
    pub turns: u64,
    pub calls: u64,
    pub valid_chains: u64,
    pub tool_examples: u64,
    pub thinking: u64,
    pub thinking_chars: u64,
    pub synthetic_thinking: u64,
    pub approved: u64,
    pub warnings: u64,
    pub errors: u64,
    pub bins: BTreeMap<String, Counts>,
}
impl Corpus {
    pub fn bin(&mut self, axis: &str, k: &str) {
        *self
            .bins
            .entry(axis.into())
            .or_default()
            .entry(k.into())
            .or_default() += 1
    }
}
#[derive(Default)]
pub struct Texts {
    pub user: String,
    pub answer: String,
    pub thinking: String,
    pub dialogue: String,
}
fn append(s: &mut String, t: &str) {
    if !s.is_empty() {
        s.push('\n')
    }
    s.push_str(t)
}
pub struct Analysis {
    pub category: String,
    pub task: &'static str,
    pub complexity: &'static str,
    pub length: &'static str,
    pub multi: bool,
    pub agent: bool,
    pub thinking: bool,
    pub pending: bool,
    pub calls: usize,
    pub evidence: Evidence,
    pub texts: Texts,
}
#[derive(Serialize, Deserialize)]
pub struct Evidence {
    pub method: String,
    pub errors: usize,
    pub warnings: usize,
    pub codes: Vec<String>,
    pub chars: usize,
    pub response: usize,
    pub unanswered: bool,
    pub contexts: usize,
    pub blank_contexts: usize,
    pub thoughts: usize,
    pub blank_thoughts: usize,
    pub unapproved: usize,
    pub tool_issues: usize,
    pub tools: bool,
    pub words: usize,
    pub distinct: usize,
    pub language: String,
    pub topic: String,
}
fn text_origin(text: &crate::core::Text) -> String {
    text.extra
        .get("provenance")
        .and_then(|j| serde_json::from_str::<Value>(j.as_str()).ok())
        .and_then(|v| v["origin"].as_str().map(str::to_owned))
        .unwrap_or_else(|| "unknown".into())
}
pub fn analyze(e: &Example, settings: &Settings, c: &mut Corpus) -> Analysis {
    let checked = validator::validate_example(e, &e.dataset_id, &Profile::default());
    let errors = checked
        .issues
        .iter()
        .filter(|i| i.level == Level::Error)
        .count();
    let warnings = checked
        .issues
        .iter()
        .filter(|i| i.level == Level::Warning)
        .count();
    let tool_issues = checked
        .issues
        .iter()
        .filter(|i| i.code.starts_with("TOOL") && i.code != "TOOL012")
        .count();
    c.errors += errors as u64;
    c.warnings += warnings as u64;
    let mut texts = Texts::default();
    let (
        mut users,
        mut calls,
        mut results,
        mut thoughts,
        mut blank_thoughts,
        mut contexts,
        mut blank_contexts,
        mut chars,
    ) = (0, 0, 0, 0, 0, 0, 0, 0);
    let (mut response, mut waiting, mut pending, mut synthetic, mut original) =
        (0, false, false, false, false);
    let mut call_turns = 0;
    c.turns += e.turns.len() as u64;
    c.bin("turns", &e.turns.len().to_string());
    for t in &e.turns {
        let main = t.scope == Scope::Main;
        if main && t.role == Some(Role::User) {
            users += 1;
            waiting = true;
            response = 0
        }
        let mut length = 0;
        let mut invoked = false;
        let role = t.role.clone().map(String::from).unwrap_or_default();
        for b in &t.blocks {
            let (text, origin) = match &b.content {
                Content::ToolCall(v) => {
                    calls += 1;
                    invoked = true;
                    c.bin("tools", &v.name);
                    continue;
                }
                Content::ToolResult(_) => {
                    results += 1;
                    continue;
                }
                Content::Text(v) => {
                    if t.role == Some(Role::User) {
                        append(&mut texts.user, &v.text)
                    }
                    if t.role == Some(Role::Assistant) {
                        append(&mut texts.answer, &v.text);
                        if main && users > 0 && !v.text.trim().is_empty() {
                            response += v.text.trim().chars().count();
                            waiting = false
                        }
                    }
                    (&v.text, text_origin(v))
                }
                Content::Thinking(v) => {
                    thoughts += 1;
                    c.thinking += 1;
                    c.thinking_chars += v.text.chars().count() as u64;
                    if v.text.trim().is_empty() {
                        blank_thoughts += 1
                    }
                    append(&mut texts.thinking, &v.text);
                    c.bin("channels", v.channel.as_deref().unwrap_or("—"));
                    let origin = match &v.provenance {
                        Some(Provenance::Synthetic(g)) => {
                            c.synthetic_thinking += 1;
                            pending |= g.review_status == ReviewStatus::Pending;
                            c.approved += u64::from(g.review_status == ReviewStatus::Approved);
                            "synthetic"
                        }
                        Some(Provenance::Manual { .. }) => "manual",
                        Some(Provenance::Recorded { .. }) => "recorded",
                        Some(Provenance::Other { origin, .. }) => origin,
                        _ => "unknown",
                    };
                    c.bin("origins", origin);
                    (&v.text, origin.into())
                }
                Content::Context(v) | Content::Summary(v) => {
                    contexts += 1;
                    if v.text.trim().is_empty() {
                        blank_contexts += 1
                    }
                    (&v.text, text_origin(v))
                }
                Content::Opaque { .. } => continue,
            };
            synthetic |= origin == "synthetic";
            original |= matches!(origin.as_str(), "recorded" | "original" | "manual");
            c.bin("blocks", &origin);
            length += text.chars().count();
            if !text.trim().is_empty() {
                append(
                    &mut texts.dialogue,
                    &format!("{:?} {} {} {}", t.scope, role, b.content.kind(), text),
                )
            }
        }
        if invoked && main {
            call_turns += 1
        }
        chars += length;
        c.bin("messages", length_bin(length));
    }
    c.calls += calls as u64;
    let tools = calls + results > 0;
    if tools {
        c.tool_examples += 1;
        if calls > 0 && results == calls && tool_issues == 0 && !checked.facts.invalid_tools {
            c.valid_chains += 1
        }
    }
    let multi = users >= 2;
    let agent = call_turns >= 2;
    let user = texts.user.to_lowercase();
    let (category, method) = classify(e, settings, &user, agent, calls, users);
    let task = if agent {
        "agent"
    } else if calls > 0 {
        "tool"
    } else if any(&user, &["переведи", "translate", "перевод"]) {
        "translation"
    } else if any(&user, &["резюм", "summari", "кратко излож"]) {
        "summary"
    } else if multi {
        "dialogue"
    } else if category == "Instruction Following" {
        "instruction"
    } else {
        "answer"
    };
    let complexity = if agent || users >= 4 || chars >= 4096 {
        "complex"
    } else if multi || calls > 0 || chars >= 1024 {
        "medium"
    } else {
        "simple"
    };
    let language = meta(e, "language")
        .unwrap_or_else(|| script_language(&format!("{} {}", texts.user, texts.answer)).into());
    let topic = meta(e, "topic").unwrap_or_else(|| category.clone());
    let length = length_bin(chars);
    for (axis, bin) in [
        ("category", category.as_str()),
        ("method", method),
        ("task", task),
        ("complexity", complexity),
        ("language", &language),
        ("topic", &topic),
        ("length", length),
        (
            "source",
            match (synthetic, original) {
                (true, true) => "mixed",
                (true, false) => "synthetic",
                (false, true) => "original",
                _ => "unknown",
            },
        ),
    ] {
        c.bin(axis, bin)
    }
    let normalized = normalize(&texts.answer);
    let words = normalized.split_whitespace().count();
    let distinct = normalized.split_whitespace().collect::<BTreeSet<_>>().len();
    let evidence = Evidence {
        method: method.into(),
        errors,
        warnings,
        codes: checked
            .issues
            .into_iter()
            .map(|d| d.code)
            .take(24)
            .collect(),
        chars,
        response,
        unanswered: waiting || users == 0 || checked.facts.unanswered,
        contexts,
        blank_contexts,
        thoughts,
        blank_thoughts,
        unapproved: checked.facts.unapproved,
        tool_issues,
        tools,
        words,
        distinct,
        language,
        topic,
    };
    Analysis {
        category,
        task,
        complexity,
        length,
        multi,
        agent,
        thinking: thoughts > 0,
        pending,
        calls,
        evidence,
        texts,
    }
}
fn length_bin(n: usize) -> &'static str {
    LENGTHS[match n {
        0..=255 => 0,
        256..=1023 => 1,
        1024..=4095 => 2,
        _ => 3,
    }]
}

impl Evidence {
    pub fn values(&self, repeated: bool) -> [Option<u32>; 8] {
        let mut a = [
            Some(100u32.saturating_sub((self.errors * 30 + self.warnings * 5).min(100) as u32)),
            Some(if self.unanswered || self.response == 0 {
                0
            } else {
                100
            }),
            (self.contexts > 0)
                .then(|| 100 - 100 * self.blank_contexts as u32 / self.contexts as u32),
            (self.thoughts > 0).then(|| {
                100u32.saturating_sub(
                    ((80 * self.blank_thoughts + 20 * self.unapproved) / self.thoughts) as u32,
                )
            }),
            self.tools
                .then(|| 100u32.saturating_sub((self.tool_issues * 35).min(100) as u32)),
            (self.words > 0).then(|| ((100 * self.distinct) / self.words) as u32),
            Some(if repeated { 0 } else { 100 }),
            None,
        ];
        a[7] = Some(a.iter().flatten().sum::<u32>() / a.iter().flatten().count() as u32);
        a
    }
    pub fn scores(&self, repeated: bool, created: &str) -> Value {
        let values = self.values(repeated);
        let reasons = [
            format!(
                "M4 · ошибок {}, предупреждений {}. Штрафы 30 и 5.",
                self.errors, self.warnings
            ),
            format!(
                "Текст ответа после User · {} симв. Незавершённый диалог или нет User · {}.",
                self.response,
                if self.unanswered { "да" } else { "нет" }
            ),
            format!(
                "Пустых Context и Summary {} из {}.",
                self.blank_contexts, self.contexts
            ),
            format!(
                "Блоков {}, пустых {}, синтетических без одобрения {}. Проверка заполненности и статуса.",
                self.thoughts, self.blank_thoughts, self.unapproved
            ),
            format!("Замечания M4 о цепочках вызовов · {}.", self.tool_issues),
            format!(
                "Уникальных слов в ответах {} из {}. Лексическая оценка.",
                self.distinct, self.words
            ),
            if repeated {
                "Есть точное совпадение диалога или нормализованного ответа."
            } else {
                "Не найдено точного совпадения диалога или нормализованного ответа."
            }
            .to_owned(),
            format!(
                "Среднее {} применимых показателей с округлением вниз.",
                values.iter().flatten().count() - 1
            ),
        ];
        Value::Array((0..8).map(|n|json!({"dimension":DIMENSIONS[n],"score":values[n],"confidence":null,"explanation":reasons[n],"source":match n{0|4=>"M4 General",6=>"M3 + normalized",7=>"mean",_=>"local rules"},"timestamp":created})).collect())
    }
}
