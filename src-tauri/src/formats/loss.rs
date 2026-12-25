use super::{Kind, Profile};
use crate::core::{Content, Example, Role, Scope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Strategy {
    Strict,
    Extended,
    Simplify,
}
#[derive(Clone, Debug, Serialize)]
pub struct Finding {
    pub level: &'static str,
    pub count: u64,
    pub example: String,
    pub pointer: String,
    pub explanation: &'static str,
}
#[derive(Default, Debug, Serialize)]
pub struct LossReport {
    pub preserved: u64,
    pub converted: u64,
    pub unsupported: u64,
    pub risk: u64,
    pub issues: BTreeMap<&'static str, Finding>,
}
impl LossReport {
    pub fn blocked(&self) -> bool {
        self.issues.values().any(|f| f.level == "error")
    }
    pub fn authorize(&self, confirmed: bool) -> super::Result<()> {
        if self.blocked() {
            return Err(super::Field("incompatible"));
        }
        if self.risk > 0 && !confirmed {
            return Err(super::Field("confirmLoss"));
        }
        Ok(())
    }
    pub fn merge(&mut self, other: Self) {
        self.preserved += other.preserved;
        self.converted += other.converted;
        self.unsupported += other.unsupported;
        self.risk += other.risk;
        for (code, f) in other.issues {
            self.note(
                code,
                f.level,
                &f.example,
                &f.pointer,
                f.explanation,
                f.count,
            );
        }
    }
    pub(crate) fn note(
        &mut self,
        code: &'static str,
        level: &'static str,
        id: &str,
        path: &str,
        why: &'static str,
        n: u64,
    ) {
        if n == 0 {
            return;
        }
        let finding = self.issues.entry(code).or_insert_with(|| Finding {
            level,
            count: 0,
            example: id.chars().take(160).collect(),
            pointer: path.to_owned(),
            explanation: why,
        });
        if level == "error" && finding.level != "error"
            || level == "warning" && finding.level == "info"
        {
            finding.level = level;
            finding.example = id.chars().take(160).collect();
            finding.pointer = path.to_owned();
            finding.explanation = why;
        }
        finding.count += n;
    }
    pub(crate) fn gap(
        &mut self,
        mode: Strategy,
        id: &str,
        path: &str,
        code: &'static str,
        why: &'static str,
        n: u64,
    ) {
        let level = if mode == Strategy::Extended {
            "info"
        } else if mode == Strategy::Strict && !matches!(code, "IDS" | "HEADER" | "DATES") {
            "error"
        } else {
            "warning"
        };
        self.unsupported += n;
        if mode != Strategy::Extended {
            self.risk += n;
        }
        self.note(code, level, id, path, why, n);
    }
    pub fn header(&mut self, d: &crate::core::Dataset, kind: Kind, mode: Strategy) {
        let fields = 4
            + d.extra.len() as u64
            + [
                d.description.is_some(),
                d.created_at.is_some(),
                d.updated_at.is_some(),
                d.meta.is_some(),
                d.tags.is_some(),
                d.example_count.is_some(),
            ]
            .into_iter()
            .filter(|v| *v)
            .count() as u64;
        if kind == Kind::Native {
            self.preserved += fields;
            return;
        }
        self.gap(
            mode,
            &d.id,
            "",
            "HEADER",
            "У целевой схемы нет записи заголовка корпуса.",
            fields,
        );
        if d.example_count == Some(0) {
            self.note(
                "EMPTY",
                "error",
                &d.id,
                "",
                "Для пустого корпуса выберите Native Studio v1.",
                1,
            )
        }
    }
}
pub(super) fn analyze(p: &Profile, e: &Example, mode: Strategy) -> LossReport {
    let mut r = LossReport::default();
    let native = p.kind == Kind::Native;
    let prompt = p.kind == Kind::Prompt;
    let id = e.id.as_str();
    let mut count = 4
        + e.meta.as_ref().map_or(0, |m| m.len() as u64)
        + u64::from(e.tags.is_some())
        + e.extra.len() as u64;
    let dates = u64::from(e.created_at.is_some()) + u64::from(e.updated_at.is_some());
    count += dates;
    if !native {
        r.gap(
            mode,
            id,
            "",
            "DATES",
            "Временные метки Studio отсутствуют в целевой схеме.",
            dates,
        );
        r.gap(
            mode,
            id,
            "/dataset_id",
            "IDS",
            "Внешний формат не задаёт внутренние идентификаторы корпуса, ходов и блоков.",
            1,
        );
        r.converted += 2;
        if prompt
            && (e.turns.len() != 2
                || e.turns[0].role != Some(Role::User)
                || e.turns[1].role != Some(Role::Assistant)
                || e.turns.iter().any(|t| {
                    t.blocks.len() != 1 || !matches!(t.blocks[0].content, Content::Text(_))
                }))
        {
            r.gap(
                mode,id,"/turns","PAIR",
                "Для строковой пары нужны один User и один Assistant с одним текстовым блоком каждый. Упрощение сериализует составные сообщения.",
                1,
            );
        }
        let links = crate::validator::broken_links(e);
        r.gap(
            mode,
            id,
            "/turns",
            "LINKS",
            "У вызовов и результатов нарушены связи по call_id.",
            links as u64,
        );
    }
    for (i, t) in e.turns.iter().enumerate() {
        let path = format!("/turns/{i}");
        count += 3 + t.extra.len() as u64 + u64::from(t.meta.is_some());
        if !native {
            r.converted += 1;
            r.gap(
                mode,
                id,
                &path,
                "IDS",
                "Идентификаторы ходов и блоков не входят во внешнюю схему.",
                1 + t.blocks.len() as u64,
            );
            if t.scope == Scope::History {
                r.gap(
                    mode,
                    id,
                    &path,
                    "HISTORY",
                    "История станет частью основного диалога.",
                    1,
                )
            }
            if matches!(&t.role, None | Some(Role::Other(_))) {
                r.gap(
                    mode,
                    id,
                    &path,
                    "ROLE",
                    "Роль не входит в стандартное сопоставление.",
                    1,
                )
            }
            if t.blocks.is_empty() {
                r.gap(mode, id, &path, "EMPTY_TURN", "У хода нет содержимого.", 1)
            }
            if prompt {
                r.gap(
                    mode,
                    id,
                    &path,
                    "META",
                    "У строковой пары нет полей метаданных хода.",
                    t.extra.len() as u64 + u64::from(t.meta.is_some()),
                )
            }
        }
        let mut last_rank = 0;
        let mut seen = [false; 4];
        for (j, b) in t.blocks.iter().enumerate() {
            count += 4 + u64::from(b.meta.is_some()) + b.extra.len() as u64;
            if native {
                continue;
            }
            let at = format!("{path}/blocks/{j}");
            r.converted += 1;
            let rank = match &b.content {
                Content::Text(v) => {
                    r.gap(
                        mode,
                        id,
                        &at,
                        "META",
                        "Дополнительные атрибуты текста требуют расширения.",
                        v.extra.len() as u64,
                    );
                    1
                }
                Content::Thinking(v) => {
                    if prompt
                        || v.provenance.is_some()
                        || !v.extra.is_empty()
                        || v.channel.is_some()
                        || seen[0]
                    {
                        r.gap(
                            mode,
                            id,
                            &at,
                            "THINKING",
                            "Канал, происхождение или границы рассуждения могут измениться.",
                            1,
                        )
                    }
                    0
                }
                Content::ToolCall(v) => {
                    if v.name.trim().is_empty() || !v.arguments.as_str().starts_with('{') {
                        r.gap(
                            mode,
                            id,
                            &at,
                            "ARGUMENTS",
                            "Для внешнего Tool Call нужны имя и объект аргументов.",
                            1,
                        );
                    }
                    if prompt
                        || v.schema.is_some()
                        || !v.extra.is_empty()
                        || t.role != Some(Role::Assistant)
                    {
                        r.gap(
                            mode,
                            id,
                            &at,
                            "CALL",
                            "Схема, роль или поля Tool Call выходят за базовый контракт.",
                            1,
                        )
                    }
                    2
                }
                Content::ToolResult(v) => {
                    if prompt
                        || !v.extra.is_empty()
                        || t.role != Some(Role::Tool)
                        || t.blocks.len() != 1
                    {
                        r.gap(
                            mode,
                            id,
                            &at,
                            "RESULT",
                            "Tool Result требует отдельного сообщения с привязкой к вызову.",
                            1,
                        )
                    }
                    3
                }
                Content::Summary(_) | Content::Context(_) => {
                    r.gap(
                        mode,
                        id,
                        &at,
                        "CONTEXT",
                        "Контекст и сводка не имеют отдельного типа в целевой схеме.",
                        1,
                    );
                    1
                }
                Content::Opaque { .. } => {
                    r.gap(
                        mode,
                        id,
                        &at,
                        "OPAQUE",
                        "Для неизвестного блока нет стандартного представления.",
                        1,
                    );
                    1
                }
            };
            r.gap(
                mode,
                id,
                &at,
                "META",
                "У блока есть собственные метаданные или расширения.",
                u64::from(b.meta.is_some()) + b.extra.len() as u64,
            );
            if rank < last_rank || (rank == 1 && seen[1]) {
                r.gap(
                    mode,
                    id,
                    &at,
                    "ORDER",
                    "Порядок или границы блоков будут изменены.",
                    1,
                )
            }
            seen[rank] = true;
            last_rank = rank;
        }
    }
    r.preserved = count.saturating_sub(r.unsupported + r.converted);
    if !native {
        r.note(
            "MAP",
            "info",
            id,
            "/turns",
            "Роли и блоки сопоставлены с внешними полями.",
            r.converted,
        )
    }
    r
}
