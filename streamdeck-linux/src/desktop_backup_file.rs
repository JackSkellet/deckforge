//! One reviewed backup per native editor, shared by pickers and desktop opening.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::path::Path;

#[derive(Default)]
pub struct Manager {
    pending: Option<Value>,
}
impl Manager {
    pub fn snapshot(&self) -> Value {
        self.pending.clone().unwrap_or(Value::Null)
    }
    pub fn prepare(
        &mut self,
        controller: &crate::host::Controller,
        path: &Path,
        replacing: Option<&str>,
    ) -> Result<Value> {
        let path = path.canonicalize().context("Open backup file")?;
        if let Some(id) = replacing {
            ensure!(
                self.pending.as_ref().is_some_and(|p| p["review_id"] == id),
                "Backup review changed; reopen the current review"
            );
        } else if let Some(pending) = &self.pending {
            ensure!(
                pending["path"] == json!(path),
                "Finish or cancel the current backup review before opening another backup"
            );
        }
        let mut review = controller.profile_backups(&json!({"operation":"inspect","path":path}))?;
        if replacing.is_none()
            && let Some(pending) = &self.pending
        {
            ensure!(
                pending["sha256"] == review["sha256"]
                    && pending["expected_library"] == review["expected_library"],
                "Backup or profile library changed; refresh the current review"
            );
            return Ok(pending.clone());
        }
        review["review_id"] = json!(uuid::Uuid::new_v4().to_string());
        self.pending = Some(review.clone());
        Ok(review)
    }
    pub fn restore(
        &mut self,
        controller: &crate::host::Controller,
        request: &Value,
    ) -> Result<Value> {
        let pending = self
            .pending
            .as_ref()
            .context("No backup restore is pending")?;
        for key in ["review_id", "path", "sha256", "expected_library"] {
            ensure!(
                request[key] == pending[key],
                "Backup review changed; use the current review"
            );
        }
        let result = controller.profile_backups(request)?;
        self.pending = None;
        Ok(result)
    }
    pub fn cancel(&mut self, id: &str) -> Result<()> {
        ensure!(
            self.pending.as_ref().is_some_and(|p| p["review_id"] == id),
            "Backup review changed; use the current review"
        );
        self.pending = None;
        Ok(())
    }
}
