//! Desktop file dispatch reuses the same import/install operations as the editor.
use super::*;
use crate::file_open::Kind;
impl Controller {
    pub fn open_desktop_file(&self, path: &Path) -> Result<String> {
        let device = self.snapshot()["device"]
            .as_str()
            .context("Selected device missing")?
            .to_owned();
        self.open_desktop_file_on(path, &device)
    }
    pub fn open_desktop_file_on(&self, path: &Path, device: &str) -> Result<String> {
        let result = (|| -> Result<&str> {
            let path = crate::file_open::parse(path.to_str().context("File path must be UTF-8")?)?;
            match crate::file_open::kind(&path)? {
                Kind::Backup => anyhow::bail!(
                    "Open profile backups in the native editor to review the replacement"
                ),
                Kind::Plugin => {
                    self.command(json!({"command":"install_plugin","path":path}))?;
                    Ok("Plugin installed. Check Plugins for its runtime status.")
                }
                Kind::IconPack => {
                    let result = self.icon_packs(&json!({"operation":"open","path":path}))?;
                    if result["status"] == "review" {
                        Ok("Review the icon pack replacement before applying it.")
                    } else {
                        Ok("Icon pack installed. Open Appearance → Icon library to use it.")
                    }
                }
                kind => {
                    let mut host = self.shared.lock().unwrap();
                    anyhow::ensure!(host.running, "Host has stopped");
                    host.with_device(device, |host| match kind {
                        Kind::Action => {
                            host.load_action_clipboard(&path)?;
                            Ok("Action copied from file. Select a control and paste.")
                        }
                        Kind::Profile => {
                            host.history_edit("Import profile", None, |host| {
                                host.import_profile(&path)
                            })?;
                            Ok("Profile imported from file.")
                        }
                        _ => unreachable!(),
                    })
                }
            }
        })();
        let mut host = self.shared.lock().unwrap();
        host.system_status = match &result {
            Ok(message) => message.to_string(),
            Err(error) => format!("Could not open file: {error}"),
        };
        let status = host.system_status.clone();
        host.log(status);
        if let Some(redraw) = &host.redraw {
            redraw();
        }
        result.map(str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn failed_plugin_open_preserves_history_and_icon_pack_open_preserves_assignments() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(dir.path());
        let id = host.library.active_profile.clone();
        apply_control(
            &mut host,
            json!({"command":"profile_rename","id":id,"name":"Keep history"}),
        )
        .unwrap();
        let history = host.history.snapshot();
        let graph = serde_json::to_value(&host.library).unwrap();
        let saved = fs::read(&host.state_path).unwrap();
        let controller = Controller {
            shared: Arc::new(Mutex::new(host)),
        };
        let bad = dir.path().join("bad.streamDeckPlugin");
        fs::write(&bad, b"invalid zip").unwrap();
        assert!(controller.open_desktop_file(&bad).is_err());
        {
            let host = controller.shared.lock().unwrap();
            assert_eq!(host.history.snapshot(), history);
            assert_eq!(serde_json::to_value(&host.library).unwrap(), graph);
        }
        let pack = dir.path().join("icons.streamDeckIconPack");
        let write_pack = |version: &str, color: &str| {
            let mut zip = zip::ZipWriter::new(fs::File::create(&pack).unwrap());
            let manifest = json!({"Name":"Owned icons","Version":version,"Author":"Fixture","Icon":"icon.svg"}).to_string();
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="{color}"/></svg>"#
            );
            for (name, bytes) in [
                ("owned.sdIconPack/manifest.json", manifest.as_bytes()),
                ("owned.sdIconPack/icons/icon.svg", svg.as_bytes()),
            ] {
                zip.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(bytes).unwrap();
            }
            zip.finish().unwrap();
        };
        write_pack("1", "red");
        assert!(
            controller
                .open_desktop_file_on(&pack, "a-forgotten-device")
                .unwrap()
                .contains("Icon pack installed")
        );
        write_pack("2", "blue");
        assert!(
            controller
                .open_desktop_file(&pack)
                .unwrap()
                .contains("Review")
        );
        let pending = controller.snapshot()["pending_icon_pack_review"].clone();
        assert_eq!(pending["review"]["current"]["version"], "1");
        assert_eq!(pending["review"]["replacement"]["version"], "2");
        assert!(controller.open_desktop_file(&pack).is_err());
        assert_eq!(controller.snapshot()["pending_icon_pack_review"], pending);
        assert!(
            controller
                .icon_packs(&json!({"operation":"resolve_open","id":"stale","apply":true}))
                .is_err()
        );
        assert_eq!(
            controller.icon_packs(&json!({"operation":"list"})).unwrap()["packs"][0]["version"],
            "1"
        );
        controller
            .icon_packs(&json!({"operation":"resolve_open","id":pending["id"],"apply":false}))
            .unwrap();
        assert!(controller.snapshot()["pending_icon_pack_review"].is_null());
        controller.open_desktop_file(&pack).unwrap();
        let pending = controller.snapshot()["pending_icon_pack_review"].clone();
        write_pack("3", "green");
        assert!(
            controller
                .icon_packs(&json!({"operation":"resolve_open","id":pending["id"],"apply":true}))
                .is_err()
        );
        assert_eq!(
            controller.snapshot()["pending_icon_pack_review"]["applying"],
            false
        );
        assert_eq!(
            controller.icon_packs(&json!({"operation":"list"})).unwrap()["packs"][0]["version"],
            "1"
        );
        controller
            .icon_packs(&json!({"operation":"resolve_open","id":pending["id"],"apply":false}))
            .unwrap();
        controller.open_desktop_file(&pack).unwrap();
        let pending = controller.snapshot()["pending_icon_pack_review"].clone();
        controller
            .icon_packs(&json!({"operation":"resolve_open","id":pending["id"],"apply":true}))
            .unwrap();
        assert!(controller.snapshot()["pending_icon_pack_review"].is_null());
        let catalog = controller.icon_packs(&json!({"operation":"list"})).unwrap();
        assert_eq!(catalog["packs"][0]["version"], "3");
        assert_eq!(catalog["archives"][0]["version"], "1");
        let host = controller.shared.lock().unwrap();
        assert_eq!(host.history.snapshot(), history);
        assert_eq!(serde_json::to_value(&host.library).unwrap(), graph);
        assert_eq!(fs::read(&host.state_path).unwrap(), saved);
        assert!(
            dir.path()
                .join("icon-packs/owned.sdIconPack/icons/icon.svg")
                .is_file()
        );
    }
}
