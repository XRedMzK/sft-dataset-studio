use super::{Result, StoreError, attribute, decode, encode, optional};
use crate::core::{Block, Content, Example, Json, Role, Scope, Turn};
use rusqlite::{Connection, params};
use std::collections::HashMap;

pub(super) fn insert(db: &Connection, example: &Example) -> Result<()> {
    let mut turns = db.prepare_cached(
        "INSERT INTO turns
        (dataset_id, example_id, id, position, scope, role, meta, extra)
        VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
    )?;
    let mut blocks = db.prepare_cached(
        "INSERT INTO blocks
        (dataset_id, example_id, turn_id, id, position, kind, version, data, meta, extra)
        VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
    )?;
    for (i, turn) in example.turns.iter().enumerate() {
        turns.execute(params![
            example.dataset_id,
            example.id,
            turn.id,
            i as i64,
            turn.scope.as_str(),
            turn.role.clone().map(String::from),
            optional(&turn.meta)?,
            encode(&turn.extra)?
        ])?;
        for (j, block) in turn.blocks.iter().enumerate() {
            blocks.execute(params![
                example.dataset_id,
                example.id,
                turn.id,
                block.id,
                j as i64,
                block.content.kind(),
                block.content.version().to_string(),
                block.content.data_json()?,
                optional(&block.meta)?,
                encode(&block.extra)?
            ])?;
        }
    }
    Ok(())
}

pub(super) fn load(db: &Connection, dataset_id: &str, id: &str) -> Result<Vec<Turn>> {
    let mut turns = Vec::new();
    let mut positions = HashMap::new();
    let mut stmt = db.prepare_cached(
        "SELECT * FROM turns WHERE dataset_id=?1 AND example_id=?2 ORDER BY position",
    )?;
    let mut rows = stmt.query([dataset_id, id])?;
    while let Some(row) = rows.next()? {
        if row.get::<_, i64>("position")? != turns.len() as i64 {
            return Err(StoreError::Corrupt("turns.position".into()));
        }
        let turn = Turn {
            id: row.get("id")?,
            scope: Scope::try_from(row.get::<_, String>("scope")?.as_str())?,
            role: row.get::<_, Option<String>>("role")?.map(Role::from),
            meta: attribute(row, "meta")?,
            extra: decode(&row.get::<_, String>("extra")?)?,
            blocks: Vec::new(),
        };
        positions.insert(turn.id.clone(), turns.len());
        turns.push(turn);
    }

    // One indexed scan includes all blocks, independent of the number of turns.
    let mut stmt = db.prepare_cached(
        "SELECT * FROM blocks WHERE dataset_id=?1 AND example_id=?2
        ORDER BY turn_id, position",
    )?;
    let mut rows = stmt.query([dataset_id, id])?;
    while let Some(row) = rows.next()? {
        let turn_id = row.get::<_, String>("turn_id")?;
        let i = *positions
            .get(&turn_id)
            .ok_or_else(|| StoreError::Corrupt("blocks.turn_id".into()))?;
        let blocks = &mut turns[i].blocks;
        if row.get::<_, i64>("position")? != blocks.len() as i64 {
            return Err(StoreError::Corrupt("blocks.position".into()));
        }
        let version = row
            .get::<_, String>("version")?
            .parse()
            .map_err(|_| StoreError::Corrupt("blocks.version".into()))?;
        let data = Json::parse(&row.get::<_, String>("data")?)?;
        let path = format!("/turns/{i}/blocks/{}", blocks.len());
        blocks.push(Block {
            id: row.get("id")?,
            content: Content::from_parts(row.get("kind")?, version, data, &path)?,
            meta: attribute(row, "meta")?,
            extra: decode(&row.get::<_, String>("extra")?)?,
        });
    }
    Ok(turns)
}
