use super::*;
impl Host {
    pub(super) fn save_clipboard_restore(&mut self, request: &Value) -> Result<()> {
        let next: crate::system_clipboard::restore::Preferences =
            serde_json::from_value(request["settings"].clone())?;
        let next = next.validate()?;
        if request["baseline"] != serde_json::to_value(self.clipboard_restore)? {
            bail!("Clipboard preference changed; reload before saving");
        }
        let previous = std::mem::replace(&mut self.clipboard_restore, next);
        if let Err(error) = self.persist() {
            self.clipboard_restore = previous;
            return Err(error);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clipboard_preferences_validate_persist_and_reject_stale_writes() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut host = super::super::tests::fixture(root.path());
        let initial = json!({"enabled":false,"delay_ms":250});
        assert_eq!(serde_json::to_value(host.clipboard_restore)?, initial);
        host.save_clipboard_restore(
            &json!({"settings":{"enabled":true,"delay_ms":500},"baseline":initial}),
        )?;
        let saved: Saved = serde_json::from_slice(&fs::read(&host.state_path)?)?;
        assert!(saved.clipboard_restore.enabled);
        assert_eq!(saved.clipboard_restore.delay_ms, 500);
        assert!(
            host.save_clipboard_restore(
                &json!({"settings":{"enabled":false,"delay_ms":0},"baseline":initial})
            )
            .is_err()
        );
        assert!(
            crate::system_clipboard::restore::Preferences {
                enabled: true,
                delay_ms: 10001
            }
            .validate()
            .is_err()
        );
        let stable = host.clipboard_restore;
        host.state_path = root.path().join("not-a-file");
        fs::create_dir(&host.state_path)?;
        assert!(
            host.save_clipboard_restore(
                &json!({"settings":{"enabled":false,"delay_ms":250},"baseline":stable})
            )
            .is_err()
        );
        assert_eq!(host.clipboard_restore, stable);
        Ok(())
    }
}
