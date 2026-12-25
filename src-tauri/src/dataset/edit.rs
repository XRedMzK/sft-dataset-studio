use crate::core::{
    Block, Content, CoreError, Example, Generation, Provenance, Result, ReviewStatus, Role, Scope,
    Timestamp, Turn,
};

fn position(index: usize, len: usize, path: &str) -> Result<()> {
    if index > len {
        return Err(CoreError::Index {
            path: path.into(),
            index,
        });
    }
    Ok(())
}

impl Example {
    pub fn blocks(&self) -> impl Iterator<Item = &Block> {
        self.turns.iter().flat_map(|turn| &turn.blocks)
    }

    fn turn_index(&self, id: &str) -> Result<usize> {
        self.turns
            .iter()
            .position(|t| t.id == id)
            .ok_or_else(|| CoreError::missing("turn", id))
    }

    fn block_index(&self, id: &str) -> Result<(usize, usize)> {
        self.turns
            .iter()
            .enumerate()
            .find_map(|(i, turn)| turn.blocks.iter().position(|b| b.id == id).map(|j| (i, j)))
            .ok_or_else(|| CoreError::missing("block", id))
    }

    pub fn insert_turn(&mut self, index: usize, turn: Turn) -> Result<()> {
        position(index, self.turns.len(), "/turns")?;
        self.turns.insert(index, turn);
        if let Err(error) = self.validate() {
            self.turns.remove(index);
            return Err(error);
        }
        self.touch();
        Ok(())
    }

    pub fn remove_turn(&mut self, id: &str) -> Result<Turn> {
        let index = self.turn_index(id)?;
        let turn = self.turns.remove(index);
        self.touch();
        Ok(turn)
    }

    /// The destination is the final zero-based index, after removal.
    pub fn move_turn(&mut self, id: &str, index: usize) -> Result<()> {
        let from = self.turn_index(id)?;
        position(index, self.turns.len() - 1, "/turns")?;
        if from != index {
            let turn = self.turns.remove(from);
            self.turns.insert(index, turn);
            self.touch();
        }
        Ok(())
    }

    pub fn set_role(&mut self, id: &str, role: Option<Role>) -> Result<()> {
        let i = self.turn_index(id)?;
        let old = std::mem::replace(&mut self.turns[i].role, role);
        if let Err(error) = self.turns[i].validate() {
            self.turns[i].role = old;
            return Err(error);
        }
        self.touch();
        Ok(())
    }

    pub fn set_scope(&mut self, id: &str, scope: Scope) -> Result<()> {
        let i = self.turn_index(id)?;
        self.turns[i].scope = scope;
        self.touch();
        Ok(())
    }

    pub fn insert_block(&mut self, turn_id: &str, index: usize, block: Block) -> Result<()> {
        let i = self.turn_index(turn_id)?;
        position(
            index,
            self.turns[i].blocks.len(),
            &format!("/turns/{i}/blocks"),
        )?;
        self.turns[i].blocks.insert(index, block);
        if let Err(error) = self.validate() {
            self.turns[i].blocks.remove(index);
            return Err(error);
        }
        self.touch();
        Ok(())
    }

    pub fn remove_block(&mut self, id: &str) -> Result<Block> {
        let (i, j) = self.block_index(id)?;
        let block = self.turns[i].blocks.remove(j);
        self.touch();
        Ok(block)
    }

    /// Within one turn and across turns, index is the position in the final array.
    pub fn move_block(&mut self, id: &str, target_turn: &str, index: usize) -> Result<()> {
        let (i, j) = self.block_index(id)?;
        let target = self.turn_index(target_turn)?;
        let len = self.turns[target].blocks.len() - usize::from(i == target);
        position(index, len, &format!("/turns/{target}/blocks"))?;
        if (i, j) != (target, index) {
            let block = self.turns[i].blocks.remove(j);
            self.turns[target].blocks.insert(index, block);
            self.touch();
        }
        Ok(())
    }

    /// Stage only the edited block, so a failed edit preserves the entire example.
    pub fn edit_block(
        &mut self,
        id: &str,
        edit: impl FnOnce(&mut Block) -> Result<()>,
    ) -> Result<()> {
        let (i, j) = self.block_index(id)?;
        let mut next = self.turns[i].blocks[j].clone();
        edit(&mut next)?;
        if next.id != id {
            return Err(CoreError::invalid(
                format!("/turns/{i}/blocks/{j}/id"),
                "immutable id",
            ));
        }
        next.validate()?;
        self.turns[i].blocks[j] = next;
        self.touch();
        Ok(())
    }

    pub fn set_text(&mut self, id: &str, text: impl Into<String>) -> Result<()> {
        self.edit_block(id, |block| {
            match &mut block.content {
                Content::Text(v) | Content::Context(v) | Content::Summary(v) => {
                    v.text = text.into()
                }
                Content::Thinking(v) if matches!(v.provenance, Some(Provenance::Manual { .. })) => {
                    v.text = text.into()
                }
                _ => {
                    return Err(CoreError::invalid(
                        id,
                        "expected plain text or manual thinking",
                    ));
                }
            }
            Ok(())
        })
    }

    /// Accept already supplied data only. This function never calls a model.
    pub fn replace_synthetic(
        &mut self,
        id: &str,
        text: String,
        mut generation: Generation,
    ) -> Result<()> {
        self.edit_block(id, |block| {
            let Content::Thinking(thinking) = &mut block.content else {
                return Err(CoreError::invalid(id, "expected thinking"));
            };
            let Some(Provenance::Synthetic(current)) = &mut thinking.provenance else {
                return Err(CoreError::invalid(id, "expected synthetic provenance"));
            };
            for (key, value) in &current.extra {
                if generation.extra.get(key).is_some_and(|v| v != value) {
                    return Err(CoreError::invalid(
                        id,
                        format!("conflicting extension {key}"),
                    ));
                }
                generation.extra.insert(key.clone(), value.clone());
            }
            generation.review_status = ReviewStatus::Pending;
            **current = generation;
            thinking.text = text;
            Ok(())
        })
    }

    fn touch(&mut self) {
        self.updated_at = Some(Timestamp::now());
    }
}
