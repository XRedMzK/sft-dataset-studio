//! Offline adapter for the ByT5 raw UTF-8 byte vocabulary, without special tokens.
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct TokenizerInfo {
    pub id: &'static str,
    pub model: &'static str,
    pub special_tokens: bool,
}
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum TokenError {
    #[error("not a raw byte token: {0}")]
    InvalidId(u32),
    #[error("incomplete or invalid UTF-8")]
    Utf8,
}

pub trait TokenizerAdapter {
    fn metadata(&self) -> TokenizerInfo;
    fn tokenize(&self, text: &str) -> Vec<u32>;
    fn decode(&self, tokens: &[u32]) -> Result<String, TokenError>;
    fn count_tokens(&self, text: &str) -> usize {
        self.tokenize(text).len()
    }
}

pub struct ByT5;
impl TokenizerAdapter for ByT5 {
    fn metadata(&self) -> TokenizerInfo {
        TokenizerInfo {
            id: "byt5-raw",
            model: "ByT5",
            special_tokens: false,
        }
    }
    fn tokenize(&self, text: &str) -> Vec<u32> {
        text.bytes().map(|b| u32::from(b) + 3).collect()
    }
    fn decode(&self, tokens: &[u32]) -> Result<String, TokenError> {
        let bytes = tokens
            .iter()
            .map(|&id| {
                id.checked_sub(3)
                    .and_then(|b| u8::try_from(b).ok())
                    .ok_or(TokenError::InvalidId(id))
            })
            .collect::<Result<Vec<_>, _>>()?;
        String::from_utf8(bytes).map_err(|_| TokenError::Utf8)
    }
}
