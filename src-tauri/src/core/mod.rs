//! Format-independent records and their internal v1 JSON codec.
mod block;
mod codec;
mod error;
mod json;
mod model;
mod validate;

pub use block::*;
pub use error::{CoreError, Result};
pub use json::{Json, Object};
pub use model::*;

pub const SCHEMA_VERSION: u32 = 1;
