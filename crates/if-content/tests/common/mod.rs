//! An in-memory mod layer over the embedded base.

use std::borrow::Cow;
use std::collections::BTreeMap;

use if_content::{Content, ContentError, ContentSource, Layer, SourceError};
use serde_json::Value;

#[derive(Default)]
pub struct Mem(BTreeMap<String, String>);

impl Mem {
    #[expect(
        clippy::needless_pass_by_value,
        reason = "test helper: callers build the JSON inline"
    )]
    pub fn with(mut self, path: &str, value: Value) -> Self {
        self.0.insert(path.to_owned(), value.to_string());
        self
    }
}

impl ContentSource for Mem {
    fn read(&self, path: &str) -> Result<Cow<'static, str>, SourceError> {
        self.0
            .get(path)
            .map(|t| Cow::Owned(t.clone()))
            .ok_or(SourceError::Missing)
    }

    fn files(&self) -> Result<Vec<String>, SourceError> {
        Ok(self.0.keys().cloned().collect())
    }
}

pub fn with_mod(m: &Mem) -> Result<Content, ContentError> {
    Content::embedded_with(&[Layer::new("my_mod", m)])
}
