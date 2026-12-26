use super::{Result, SqliteStore, StoreError};
use crate::{
    core::{Example, Timestamp},
    templates::{BUILTINS, builtin},
};
use rusqlite::params;
use serde::Serialize;
use uuid::Uuid;

#[derive(Serialize, Debug)]
pub struct Template {
    pub id: String,
    pub name: String,
    pub revision: Option<String>,
}
#[derive(Serialize, Debug)]
pub struct TemplateBody {
    pub template: Template,
    pub json: String,
}

fn template(row: &rusqlite::Row<'_>) -> rusqlite::Result<Template> {
    Ok(Template {
        id: row.get(0)?,
        name: row.get(1)?,
        revision: row.get(2)?,
    })
}
impl SqliteStore {
    pub fn templates(&self) -> Result<Vec<Template>> {
        let mut all = BUILTINS
            .into_iter()
            .map(|(id, name)| Template {
                id: id.into(),
                name: name.into(),
                revision: None,
            })
            .collect::<Vec<_>>();
        let mut query = self
            .db
            .prepare("SELECT id,name,revision FROM templates ORDER BY name,id")?;
        for r in query.query_map([], template)? {
            all.push(r?)
        }
        Ok(all)
    }
    pub fn template(&self, id: &str) -> Result<TemplateBody> {
        if let Some((_, name)) = BUILTINS.iter().find(|(k, _)| *k == id) {
            return Ok(TemplateBody {
                template: Template {
                    id: id.into(),
                    name: (*name).into(),
                    revision: None,
                },
                json: builtin(id)
                    .ok_or(StoreError::Invalid("template"))?
                    .to_json()?,
            });
        }
        Ok(self.db.query_row(
            "SELECT id,name,revision,body FROM templates WHERE id=?1",
            [id],
            |r| {
                Ok(TemplateBody {
                    template: template(r)?,
                    json: r.get(3)?,
                })
            },
        )?)
    }
    pub fn save_template(
        &mut self,
        expected: Option<(&str, &str)>,
        name: &str,
        json: &str,
    ) -> Result<String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(StoreError::Invalid("name"));
        }
        let mut e = Example::from_json(json)?;
        let id = expected
            .map(|(i, _)| i.to_owned())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        e.id = id.clone();
        e.dataset_id = "template".into();
        e.created_at = None;
        e.updated_at = None;
        let body = e.to_json()?;
        self.write(|db| {
            let revision = Uuid::new_v4().to_string();
            if let Some((_, old)) = expected {
                if db.execute(
                    "UPDATE templates SET name=?2,revision=?3,body=?4 WHERE id=?1 AND revision=?5",
                    params![id, name, revision, body, old],
                )? != 1
                {
                    return Err(StoreError::Conflict);
                }
            } else {
                db.execute(
                    "INSERT INTO templates VALUES(?1,?2,?3,?4)",
                    params![id, name, revision, body],
                )?;
            }
            Ok(id)
        })
    }
    pub fn delete_template(&mut self, id: &str, revision: &str) -> Result<()> {
        self.write(|db| {
            if db.execute(
                "DELETE FROM templates WHERE id=?1 AND revision=?2",
                [id, revision],
            )? != 1
            {
                return Err(StoreError::Conflict);
            }
            Ok(())
        })
    }
    pub fn from_template(&mut self, dataset: &str, id: &str) -> Result<String> {
        let mut e = Example::from_json(&self.template(id)?.json)?;
        e.id = Uuid::new_v4().to_string();
        e.dataset_id = dataset.into();
        e.created_at = Some(Timestamp::now());
        e.updated_at = e.created_at.clone();
        self.create_example(&e)?;
        Ok(e.id)
    }
}
