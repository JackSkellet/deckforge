//! Global title preferences share the existing rendering and SDK notification paths.
use super::*;
impl Controller {
    pub(super) fn font_preferences_command(&self, request: Value) -> Result<()> {
        let preferences: crate::global_fonts::Preferences =
            serde_json::from_value(request["preferences"].clone())?;
        preferences.validate()?;
        // Match/load a new font before taking the shared host lock.
        let _ = Renderer::new()?.font_info(&preferences.keys);
        self.shared
            .lock()
            .unwrap()
            .save_font_preferences(&request, preferences)
    }
}
impl Host {
    fn save_font_preferences(
        &mut self,
        request: &Value,
        preferences: crate::global_fonts::Preferences,
    ) -> Result<()> {
        anyhow::ensure!(self.running, "Host has stopped");
        let expected: crate::global_fonts::Preferences = serde_json::from_value(
            request
                .get("expected")
                .context("Expected font defaults missing")?
                .clone(),
        )?;
        anyhow::ensure!(
            expected == self.font_preferences,
            "Font defaults changed; revert to the latest settings before applying"
        );
        preferences.validate()?;
        let previous = std::mem::replace(&mut self.font_preferences, preferences);
        if let Err(error) = self.persist() {
            self.font_preferences = previous;
            return Err(error);
        }
        for device in self.device_ids() {
            self.with_device(&device, |host| {
                for slot in host.slots.iter().flat_map(Slot::visible_flatten) {
                    if appearance::style(slot,&host.actions,&previous) != appearance::style(slot,&host.actions,&host.font_preferences) {
                        host.emit(slot,"titleParametersDidChange",json!({"title":slot.title,"titleParameters":appearance::event_style(slot,&host.actions,&host.font_preferences),"state":slot.state}));
                    }
                }
                host.render()
            })?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn apply(host: &mut Host, next: crate::global_fonts::Preferences) -> Result<()> {
        host.save_font_preferences(&json!({"expected":host.font_preferences}), next)
    }
    #[test]
    fn defaults_update_all_devices_but_custom_and_parsed_partial_styles_stay_fixed() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = super::super::tests::fixture(dir.path());
        host.actions[0].raw["States"] = json!([{"Title":"Sample"},{}]);
        host.assign("Keypad", 0, "test.action").unwrap();
        host.assign("Keypad", 1, "test.action").unwrap();
        let custom = host
            .slots
            .iter()
            .find(|s| s.index == 1)
            .unwrap()
            .context
            .clone();
        let mut item = host.slot_any(&custom).unwrap().clone();
        item.raw["States"] = json!([{"TitleColor":"#123456","Future":42},{}]);
        item.states = item.raw["States"].clone();
        host.store_slot(item);
        host.sync_visible();
        host.hydrate_library_children();
        host.refresh_page().unwrap();
        let fixed = appearance::style(
            host.slot_any(&custom).unwrap(),
            &host.actions,
            &host.font_preferences,
        );
        assert_eq!(fixed.font_size, 12.);
        host.add_simulated_device("other-font-device", Model::Mini)
            .unwrap();
        host.with_device("other-font-device", |host| {
            host.assign("Keypad", 0, "test.action")
        })
        .unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        host.plugins[0].sender = Some(tx);
        let mut next = host.font_preferences.clone();
        next.keys.font_size = 23.;
        next.keys.title_color = "#00ff00".into();
        apply(&mut host, next.clone()).unwrap();
        for id in host.device_ids() {
            host.with_device(&id, |host| {
                let default = host.slots.iter().find(|s| s.index == 0).unwrap();
                assert_eq!(
                    appearance::style(default, &host.actions, &host.font_preferences).font_size,
                    23.
                );
                assert!(!crate::global_fonts::has_style(&default.states[0]));
                Ok(())
            })
            .unwrap();
        }
        let item = host.slot_any(&custom).unwrap();
        assert_eq!(
            appearance::style(item, &host.actions, &host.font_preferences),
            fixed
        );
        assert_eq!(item.raw["States"][0]["Future"], 42);
        let mut alternate = item.clone();
        alternate.state = 1;
        assert_eq!(
            appearance::style(&alternate, &host.actions, &host.font_preferences),
            fixed
        );
        let events: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|e| e["event"] == "titleParametersDidChange")
            .collect();
        assert_eq!(events.len(), 2);
        assert!(
            events
                .iter()
                .all(|e| e["context"] != custom
                    && e["payload"]["titleParameters"]["fontSize"] == 23.)
        );
        let saved: Saved = serde_json::from_slice(&fs::read(&host.state_path).unwrap()).unwrap();
        assert_eq!(saved.font_preferences, next);
    }
    #[test]
    fn stale_invalid_and_failed_saves_leave_preferences_and_frames_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = super::super::tests::fixture(dir.path());
        host.render().unwrap();
        let old = host.font_preferences.clone();
        let frame = host.slots[0].preview.clone();
        let mut next = old.clone();
        next.keys.font_size = 22.;
        assert!(
            host.save_font_preferences(&json!({"expected":{"keys":{"fontSize":44}}}), next.clone())
                .is_err()
        );
        let mut invalid = next.clone();
        invalid.keys.font_size = 1000.;
        assert!(apply(&mut host, invalid).is_err());
        host.state_path = dir.path().join("directory");
        fs::create_dir(&host.state_path).unwrap();
        assert!(apply(&mut host, next).is_err());
        assert_eq!(host.font_preferences, old);
        assert_eq!(host.slots[0].preview, frame);
    }
}
