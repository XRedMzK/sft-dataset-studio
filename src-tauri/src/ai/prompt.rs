use super::{Provider, sensitive};
use crate::core::{Content, Example, Provenance, Role, Scope};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Task {
    Thinking,
    Refinement,
    Context,
    Summary,
    Instruction,
    Answer,
    Custom,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Prompt {
    pub id: String,
    pub version: u32,
    pub name: String,
    pub task: Task,
    pub system: String,
    pub body: String,
}

pub fn builtins() -> Vec<Prompt> {
    let pair =
        "User:\n{{user}}\nAssistant:\n{{assistant}}\nContext:\n{{context}}\nHistory:\n{{history}}";
    [
        (
            "thinking", Task::Thinking, "Thinking Extraction",
            "Напиши только краткое синтетическое объяснение готового ответа. Объясни основания решения по предоставленным данным. Не имитируй внутренние рассуждения, не добавляй ответ или теги.",
            pair,
        ),
        (
            "refinement", Task::Refinement, "Thinking Refinement",
            "Отредактируй синтетическое объяснение с учётом готового ответа. Верни только новое объяснение без тегов и внутренних рассуждений.",
            "User:\n{{user}}\nAssistant:\n{{assistant}}\nContext:\n{{context}}\nHistory:\n{{history}}\nОбъяснение:\n{{thinking}}",
        ),
        (
            "summary", Task::Summary, "Summary Generation",
            "Верни только краткое резюме переданной истории диалога.",
            "{{history}}",
        ),
        (
            "context", Task::Context, "Context Generation",
            "Составь дополнительный контекст к примеру. Верни только текст контекста.",
            pair,
        ),
        (
            "instruction", Task::Instruction, "Instruction Generation",
            "Сформулируй дополнительную инструкцию по контексту. Верни только инструкцию.",
            "{{context}}",
        ),
        (
            "answer", Task::Answer, "Answer Regeneration",
            "Напиши только альтернативный ответ на последнее сообщение пользователя.",
            "System:\n{{system}}\nHistory:\n{{history}}\nContext:\n{{context}}\nSummary:\n{{summary}}\nUser:\n{{user}}",
        ),
        (
            "custom", Task::Custom, "Custom Prompt",
            "Верни текст дополнительного контекста без разметки.",
            "{{user}}",
        ),
    ].into_iter().map(|(id,task,name,system,body)|Prompt {
        id:id.into(),version:1,name:name.into(),task,system:system.into(),body:body.into()
    }).collect()
}

#[derive(Default, Serialize, Deserialize)]
pub struct Source {
    pub user: String,
    pub assistant: String,
    pub thinking: Vec<Existing>,
    pub target: Option<String>,
}
#[derive(Serialize, Deserialize)]
pub struct Existing {
    pub id: String,
    pub origin: String,
    pub text: String,
}
#[derive(Default)]
pub struct Fields {
    pub source: Source,
    system: String,
    context: String,
    history: String,
    summary: String,
}

fn append(dst: &mut String, text: &str) {
    if !dst.is_empty() {
        dst.push('\n')
    }
    dst.push_str(text)
}
impl Fields {
    pub fn read(e: &Example) -> Self {
        let mut f = Fields::default();
        let user = e
            .turns
            .iter()
            .rposition(|t| t.scope == Scope::Main && t.role == Some(Role::User));
        let answer = e
            .turns
            .iter()
            .enumerate()
            .rfind(|(i, t)| {
                user.is_some_and(|u| *i > u)
                    && t.scope == Scope::Main
                    && t.role == Some(Role::Assistant)
                    && t.blocks
                        .iter()
                        .any(|b| matches!(&b.content,Content::Text(v) if !v.text.trim().is_empty()))
            })
            .map(|(i, _)| i);
        for (i, t) in e.turns.iter().enumerate() {
            let history = t.scope == Scope::History
                || (user.is_some_and(|u| i < u) && t.role != Some(Role::System));
            if answer == Some(i) {
                f.source.target = Some(t.id.clone())
            }
            for b in &t.blocks {
                match &b.content {
                    Content::Text(v)
                        if history
                            && matches!(
                                t.role,
                                Some(Role::User | Role::Assistant | Role::System)
                            ) =>
                    {
                        let role = String::from(t.role.clone().unwrap());
                        append(&mut f.history, &format!("{role}: {}", v.text))
                    }
                    Content::Text(v) if Some(i) == user => append(&mut f.source.user, &v.text),
                    Content::Text(v) if Some(i) == answer => {
                        append(&mut f.source.assistant, &v.text)
                    }
                    Content::Text(v) if t.role == Some(Role::System) => {
                        append(&mut f.system, &v.text)
                    }
                    Content::Context(v) if t.scope == Scope::Main => {
                        append(&mut f.context, &v.text)
                    }
                    Content::Summary(v) if t.scope == Scope::Main => {
                        append(&mut f.summary, &v.text)
                    }
                    Content::Thinking(v) if Some(i) == answer => {
                        let origin = match &v.provenance {
                            Some(Provenance::Synthetic(_)) => "synthetic",
                            Some(Provenance::Recorded { .. }) => "recorded",
                            Some(Provenance::Manual { .. }) => "manual",
                            _ => "unknown",
                        };
                        f.source.thinking.push(Existing {
                            id: b.id.clone(),
                            origin: origin.into(),
                            text: v.text.clone(),
                        })
                    }
                    _ => {}
                }
            }
        }
        f
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Include {
    pub history: bool,
    pub context: bool,
    pub summary: bool,
    pub system: bool,
    pub block: Option<String>,
}
pub struct Request {
    pub fields: BTreeSet<String>,
    pub body: Value,
}
const VARIABLES: [&str; 7] = [
    "system",
    "user",
    "assistant",
    "context",
    "history",
    "summary",
    "thinking",
];
// Single pass. Braces inside dataset values are always literal.
fn expand(
    template: &str,
    values: &BTreeMap<&str, &str>,
    used: &mut BTreeSet<String>,
) -> Result<String, &'static str> {
    let mut result = String::new();
    let mut rest = template;
    while let Some((head, tail)) = rest.split_once("{{") {
        let (key, next) = tail.split_once("}}").ok_or("prompt")?;
        if !VARIABLES.contains(&key) || head.contains("}}") {
            return Err("prompt");
        }
        result.push_str(head);
        if let Some(value) = values.get(key)
            && !value.is_empty()
        {
            used.insert(key.to_owned());
            result.push_str(value);
        }
        if result.len() > 8 * 1024 * 1024 {
            return Err("line_limit");
        }
        rest = next;
    }
    if rest.contains("}}") {
        return Err("prompt");
    }
    result.push_str(rest);
    Ok(result)
}
impl Prompt {
    pub fn validate(&self) -> Result<(), &'static str> {
        let mut keys = BTreeSet::new();
        let vars = VARIABLES.map(|k| (k, "x")).into_iter().collect();
        for s in [&self.name, &self.system, &self.body] {
            if s.trim().is_empty() || s.len() > 32_768 || sensitive(s, None) {
                return Err("prompt");
            }
        }
        if self.name.len() > 160 {
            return Err("prompt");
        }
        expand(&self.system, &vars, &mut keys)?;
        expand(&self.body, &vars, &mut keys)?;
        let required: &[&str] = match self.task {
            Task::Thinking => &["user", "assistant"],
            Task::Refinement => &["user", "assistant", "thinking"],
            Task::Summary => &["history"],
            Task::Instruction => &["context"],
            Task::Answer => &["user"],
            _ => &[],
        };
        if !required.iter().all(|k| keys.contains(*k))
            || (self.task != Task::Refinement && keys.contains("thinking"))
        {
            return Err("prompt");
        }
        Ok(())
    }
    pub fn render(
        &self,
        provider: &Provider,
        f: &Fields,
        include: &Include,
        draft: Option<&str>,
    ) -> Result<Request, &'static str> {
        let mut vars = BTreeMap::from([
            ("user", f.source.user.as_str()),
            ("assistant", &f.source.assistant),
        ]);
        for (k, v, enabled) in [
            ("system", &f.system, include.system),
            ("context", &f.context, include.context),
            ("history", &f.history, include.history),
            ("summary", &f.summary, include.summary),
        ] {
            if enabled {
                vars.insert(k, v);
            }
        }
        if self.task == Task::Refinement {
            let text = draft
                .or_else(|| {
                    f.source
                        .thinking
                        .iter()
                        .rev()
                        .find(|t| {
                            t.origin == "synthetic"
                                && include.block.as_ref().is_none_or(|id| t.id == *id)
                        })
                        .map(|t| t.text.as_str())
                })
                .ok_or("noSynthetic")?;
            if text.trim().is_empty() {
                return Err("noSynthetic");
            }
            vars.insert("thinking", text);
        }
        let missing = match self.task {
            Task::Thinking | Task::Refinement => {
                f.source.user.trim().is_empty() || f.source.assistant.trim().is_empty()
            }
            Task::Summary => !include.history || f.history.trim().is_empty(),
            Task::Instruction => !include.context || f.context.trim().is_empty(),
            Task::Answer => f.source.user.trim().is_empty(),
            _ => false,
        };
        if missing {
            return Err("missingInput");
        }
        let mut fields = BTreeSet::new();
        let system = expand(&self.system, &vars, &mut fields)?;
        let user = expand(&self.body, &vars, &mut fields)?;
        if user.trim().is_empty() || system.trim().is_empty() {
            return Err("missingInput");
        }
        if sensitive(&system, None) || sensitive(&user, None) {
            return Err("secret");
        }
        Ok(Request {
            fields,
            body: provider.body(&system, &user),
        })
    }
}
