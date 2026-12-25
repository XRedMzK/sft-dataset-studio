use crate::core::{Content, CoreError, Example, Result, ToolCall};

impl Example {
    /// Resolve by call_id, never by position. Broken links can still be saved as drafts.
    pub fn call_for_result(&self, block_id: &str) -> Result<&ToolCall> {
        let block = self
            .blocks()
            .find(|b| b.id == block_id)
            .ok_or_else(|| CoreError::missing("block", block_id))?;
        let Content::ToolResult(result) = &block.content else {
            return Err(CoreError::invalid(block_id, "expected tool_result"));
        };
        let mut matches = self.blocks().filter_map(|b| match &b.content {
            Content::ToolCall(call) if call.call_id == result.call_id => Some(call),
            _ => None,
        });
        let call = matches
            .next()
            .ok_or_else(|| CoreError::missing("call", &result.call_id))?;
        if matches.next().is_some() {
            return Err(CoreError::invalid(block_id, "ambiguous call_id"));
        }
        Ok(call)
    }
}
