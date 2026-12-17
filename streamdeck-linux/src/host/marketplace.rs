//! Network/browser work stays outside the host lock; existing package policy owns installation.
use super::*;
use crate::marketplace;

impl Controller {
    /// Resolve an unavailable action using only its recorded plugin identity.
    pub fn missing_plugin_lookup(&self, request: Value) -> Result<Value> {
        let context = request["context"]
            .as_str()
            .context("Action context missing")?;
        let action = request["uuid"].as_str().context("Action UUID missing")?;
        let identity = {
            let host = self.shared.lock().unwrap();
            missing_plugin(&host, context, action)?
        };
        let mut entries =
            crate::marketplace_updates::check(vec![identity.clone()], || self.is_running())?;
        let host = self.shared.lock().unwrap();
        let current = missing_plugin(&host, context, action)?;
        anyhow::ensure!(
            current.id == identity.id,
            "Action changed; find its plugin again"
        );
        Ok(serde_json::to_value(
            entries.pop().context("Marketplace result missing")?,
        )?)
    }

    pub fn marketplace_request(&self, action: &str, variant: Option<uuid::Uuid>) -> Result<()> {
        if action == "check_updates" {
            return self.marketplace_check_updates();
        }
        self.marketplace_request_kind(action, variant, marketplace::ProductKind::Plugin)
    }
    fn marketplace_check_updates(&self) -> Result<()> {
        let installed = {
            let mut host = self.shared.lock().unwrap();
            anyhow::ensure!(host.running, "Deckforge is shutting down");
            anyhow::ensure!(
                !host.marketplace.updates.busy,
                "An update check is already running"
            );
            let installed = host
                .plugins
                .iter()
                .map(|p| crate::marketplace_updates::Installed {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    version: p.manifest["Version"]
                        .as_str()
                        .unwrap_or("Unknown")
                        .to_owned(),
                })
                .collect();
            host.marketplace.updates = crate::marketplace_updates::State {
                busy: true,
                ..Default::default()
            };
            installed
        };
        let controller = self.clone();
        let worker = std::thread::Builder::new()
            .name("marketplace-updates".into())
            .spawn(move || {
                let result =
                    crate::marketplace_updates::check(installed, || controller.is_running());
                controller.marketplace_change(|s| {
                    s.updates.busy = false;
                    match result {
                        Ok(entries) => {
                            s.updates.plugins = entries;
                            s.updates.checked_at = Some(
                                std::time::SystemTime::now()
                                    .duration_since(std::time::UNIX_EPOCH)
                                    .unwrap_or_default()
                                    .as_secs(),
                            );
                        }
                        Err(error) => s.updates.error = Some(error.to_string()),
                    }
                });
            });
        if worker.is_err() {
            self.marketplace_change(|s| {
                s.updates.busy = false;
                s.updates.error = Some("Could not start update check".into());
            });
            bail!("Could not start update check");
        }
        Ok(())
    }
    pub(super) fn marketplace_request_kind(
        &self,
        action: &str,
        variant: Option<uuid::Uuid>,
        kind: marketplace::ProductKind,
    ) -> Result<()> {
        anyhow::ensure!(
            matches!(
                action,
                "login" | "check" | "logout" | "install" | "retry" | "apply" | "cancel"
            ),
            "Unknown Marketplace action"
        );
        let (state, variant, kind) = {
            let mut host = self.shared.lock().unwrap();
            anyhow::ensure!(host.running, "Deckforge is shutting down");
            if host.marketplace.busy
                && variant.is_some()
                && variant == host.marketplace.pending
                && kind == host.marketplace.pending_kind
            {
                return Ok(());
            }
            anyhow::ensure!(
                !host.marketplace.busy,
                "A Marketplace request is already in progress"
            );
            anyhow::ensure!(
                host.pending_icon_pack_review.is_none()
                    || !(matches!(action, "install" | "retry")
                        || action == "login" && host.marketplace.pending.is_some()),
                "Review or cancel the pending icon pack replacement first"
            );
            if let Some(review) = &host.marketplace.review {
                anyhow::ensure!(
                    matches!(action, "apply" | "cancel"),
                    "Review or cancel the downloaded plugin update first"
                );
                let ticket = review["ticket"].clone();
                drop(host);
                self.command(if action == "apply" {
                    json!({"command":"plugin_update_apply","ticket":ticket,"confirm":true})
                } else {
                    json!({"command":"plugin_update_cancel","ticket":ticket})
                })?;
                self.marketplace_change(|s| {
                    s.review = None;
                    s.pending = None;
                    s.error = None;
                    s.message = if action == "apply" {
                        "Marketplace plugin updated"
                    } else {
                        "Marketplace update cancelled"
                    }
                    .into();
                });
                return Ok(());
            }
            anyhow::ensure!(
                !matches!(action, "apply" | "cancel"),
                "No Marketplace update is waiting for review"
            );
            if action == "install" {
                host.marketplace.pending = Some(variant.context("Marketplace variant missing")?);
                host.marketplace.pending_kind = kind;
            }
            if action == "retry" {
                anyhow::ensure!(
                    host.marketplace.pending.is_some(),
                    "No Marketplace install is waiting"
                );
            }
            let pending = if matches!(action, "install" | "retry" | "login") {
                host.marketplace.pending
            } else {
                None
            };
            host.marketplace.busy = true;
            host.marketplace.error = None;
            if action != "logout" {
                // A previously successful check is not evidence of a current
                // session if reauthentication is cancelled or the network fails.
                host.marketplace.authenticated = None;
                host.marketplace.account = None;
            }
            host.marketplace.message = match action {
                "logout" => "Signing out of Marketplace…",
                "check" => "Checking Marketplace session…",
                _ if pending.is_some() => {
                    "Contacting Marketplace. Complete sign-in if a window opens…"
                }
                _ => "Complete sign-in in the Elgato Marketplace window…",
            }
            .into();
            (
                host.state_path
                    .parent()
                    .context("State directory missing")?
                    .to_owned(),
                pending,
                host.marketplace.pending_kind,
            )
        };
        let controller = self.clone();
        let action = action.to_owned();
        let result = std::thread::Builder::new()
            .name("marketplace".into())
            .spawn(move || {
                let result = controller.marketplace_work(&state, &action, variant, kind);
                controller.marketplace_change(|s| {
                    s.busy = false;
                    if let Err(error) = result {
                        s.error = Some(error.to_string());
                        s.message = "Marketplace request did not complete".into();
                    }
                });
                if action != "check" {
                    let mut host = controller.shared.lock().unwrap();
                    host.system_status = host
                        .marketplace
                        .error
                        .clone()
                        .unwrap_or_else(|| host.marketplace.message.clone());
                }
            });
        if result.is_err() {
            self.marketplace_change(|s| {
                s.busy = false;
                s.error = Some("Could not start Marketplace request".into());
            });
            bail!("Could not start Marketplace request");
        }
        Ok(())
    }

    fn marketplace_change(&self, update: impl FnOnce(&mut marketplace::State)) {
        let mut host = self.shared.lock().unwrap();
        update(&mut host.marketplace);
        if let Some(redraw) = &host.redraw {
            redraw();
        }
    }

    fn marketplace_work(
        &self,
        state: &Path,
        action: &str,
        variant: Option<uuid::Uuid>,
        kind: marketplace::ProductKind,
    ) -> Result<()> {
        let _lock = marketplace::lock(state)?;
        if action == "logout" {
            marketplace::clear_session(state)?;
            self.marketplace_change(|s| {
                s.authenticated = Some(false);
                s.account = None;
                s.message = "Signed out of Marketplace on this device".into();
            });
            return Ok(());
        }
        let operation = if variant.is_some() {
            "install"
        } else if action == "check" {
            "check"
        } else {
            "login"
        };
        let reply = marketplace::session(state, operation, variant, || self.is_running())?;
        if reply.kind == "signed_out" {
            self.marketplace_change(|s| {
                s.authenticated = Some(false);
                s.account = None;
                s.message = "Sign in to Marketplace to install products".into();
            });
            return Ok(());
        }
        if reply.name.is_some() {
            self.marketplace_change(|s| {
                s.authenticated = Some(true);
                s.account = reply.name.clone();
            });
        }
        match reply.kind.as_str() {
            "error" => bail!(
                "{}",
                reply
                    .error
                    .unwrap_or_else(|| "Marketplace request failed".into())
            ),
            "authenticated" if variant.is_none() => {
                self.marketplace_change(|s| s.message = "Marketplace session ready".into());
                return Ok(());
            }
            "download" if variant.is_some() => {}
            _ => bail!("Unexpected Marketplace response"),
        }
        let temporary = Arc::new(
            tempfile::Builder::new()
                .prefix("download-")
                .tempdir_in(state.join("marketplace"))?,
        );
        let link = reply.url.context("Marketplace download URL missing")?;
        self.marketplace_change(|s| s.message = "Downloading Marketplace package…".into());
        let mut last_update = std::time::Instant::now();
        let package = marketplace::download(&link, temporary.path(), |bytes, total| {
            if last_update.elapsed() >= Duration::from_millis(200) {
                last_update = std::time::Instant::now();
                self.marketplace_change(|s| {
                    s.message = match total {
                        Some(total) if total > 0 => {
                            format!("Downloading Marketplace package… {}%", bytes * 100 / total)
                        }
                        _ => format!("Downloading Marketplace package… {} KiB", bytes / 1024),
                    }
                });
            }
            self.is_running()
        })?;
        self.marketplace_change(|s| s.message = "Verifying Marketplace package…".into());
        match kind {
            marketplace::ProductKind::Plugin => {
                self.install_marketplace_package(&package, temporary.path())
            }
            marketplace::ProductKind::IconPack => {
                self.install_marketplace_icon_pack(&package, temporary)
            }
        }
    }

    fn install_marketplace_icon_pack(
        &self,
        package: &Path,
        temporary: Arc<tempfile::TempDir>,
    ) -> Result<()> {
        let result =
            self.icon_packs_owned(&json!({"operation":"open","path":package}), Some(temporary))?;
        self.marketplace_change(|s| {
            s.pending = None;
            s.message = if result["status"] == "review" {
                "Icon pack downloaded. Review its replacement in the Icon library.".into()
            } else {
                format!(
                    "Installed {}. Open the Icon library to use it.",
                    result["pack"]["name"].as_str().unwrap_or("icon pack")
                )
            };
        });
        Ok(())
    }

    fn install_marketplace_package(&self, package: &Path, staging: &Path) -> Result<()> {
        let reference = self.shared.lock().unwrap().reference_app.clone();
        let root = crate::package::install_with_reference(
            package,
            &staging.join("verified"),
            reference.as_deref(),
        )?;
        let (incoming, _) = plugins::parse(&root, reference.as_deref())?;
        let mut host = self.shared.lock().unwrap();
        anyhow::ensure!(host.running, "Deckforge stopped before installation");
        anyhow::ensure!(
            host.reference_app == reference,
            "Package verification reference changed. Retry installation."
        );
        if let Some(existing) = host.plugins.iter().find(|p| p.id == incoming.id) {
            if existing.manifest["Version"] == incoming.manifest["Version"]
                && !existing.runtime.load_failed
            {
                let name = existing.name.clone();
                host.marketplace.pending = None;
                host.marketplace.message = format!("{name} is already installed at this version");
                return Ok(());
            }
            let request = json!({"id":existing.id,"expected_path":existing.root,"expected_version":existing.manifest["Version"],"path":package});
            drop(host);
            let review = self.prepare_plugin_update(request, false)?;
            self.marketplace_change(|s| {
                s.review = Some(review);
                s.message =
                    "Plugin update downloaded. Review it in Preferences → Marketplace.".into();
            });
            return Ok(());
        }
        host.install_validated_plugin(&root, true)?;
        host.history.clear("Device or plugin configuration changed");
        host.marketplace.pending = None;
        let plugin = host
            .plugins
            .iter()
            .find(|p| p.id == incoming.id)
            .context("Installed plugin missing")?;
        host.marketplace.message = format!(
            "Installed {}. Check Plugins for runtime status.",
            plugin.name
        );
        Ok(())
    }
}

fn missing_plugin(
    host: &Host,
    context: &str,
    action: &str,
) -> Result<crate::marketplace_updates::Installed> {
    anyhow::ensure!(host.running, "Deckforge is shutting down");
    let slot = host.slot_any(context).context("Action no longer exists")?;
    anyhow::ensure!(slot.uuid == action, "Action changed; select it again");
    anyhow::ensure!(
        !host.actions.iter().any(|a| a.uuid == action),
        "This action is already installed. Open Plugins to check its status."
    );
    let id = slot.raw["Plugin"]["UUID"].as_str().filter(|id| !id.is_empty())
        .context("This action has no recorded plugin ID. Install its plugin from a package or find it on Marketplace.")?;
    anyhow::ensure!(
        !host.plugins.iter().any(|p| p.id == id),
        "This plugin is installed but does not provide this action. Check its version in Plugins."
    );
    Ok(crate::marketplace_updates::Installed {
        id: id.into(),
        name: slot.raw["Plugin"]["Name"].as_str().unwrap_or(id).into(),
        version: "Not installed".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    const ID: &str = "com.deckforge.marketplace-test";
    fn archive(root: &Path, version: &str, action: &str) -> PathBuf {
        let path = root.join(format!("{version}.streamDeckPlugin"));
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file(format!("{ID}.sdPlugin/manifest.json"), opts)
            .unwrap();
        zip.write_all(json!({"UUID":ID,"Name":"Marketplace fixture","Version":version,"CodePath":"plugin.html","Actions":[{"UUID":action,"Name":"Fixture","States":[{}]}]}).to_string().as_bytes()).unwrap();
        zip.start_file(format!("{ID}.sdPlugin/plugin.html"), opts)
            .unwrap();
        zip.write_all(b"<!doctype html><title>Inert fixture</title>")
            .unwrap();
        zip.finish().unwrap();
        path
    }
    fn controller(root: &Path) -> Controller {
        let mut host = super::super::tests::fixture(root);
        host.disabled_plugins
            .insert(root.join(format!("plugins/{ID}.sdPlugin")));
        Controller {
            shared: Arc::new(Mutex::new(host)),
        }
    }
    fn icon_download(version: &str) -> (Arc<tempfile::TempDir>, PathBuf) {
        let directory = Arc::new(tempfile::tempdir().unwrap());
        let path = directory.path().join("package.zip");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("fixture.icons.sdIconPack/manifest.json", options)
            .unwrap();
        zip.write_all(json!({"Name":"Marketplace icons","Version":version,"Author":"Fixture","Icon":"mark.svg"}).to_string().as_bytes()).unwrap();
        zip.start_file("fixture.icons.sdIconPack/icons/mark.svg", options)
            .unwrap();
        zip.write_all(b"<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'><rect width='4' height='4' fill='red'/></svg>").unwrap();
        zip.finish().unwrap();
        (directory, path)
    }
    #[test]
    fn missing_plugin_lookup_uses_recorded_identity_and_rejects_stale_or_installed_actions() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = super::super::tests::fixture(dir.path());
        let slot = &mut host.slots[0];
        slot.uuid = "unrelated.action.with.many.parts".into();
        slot.raw = json!({"Plugin":{"UUID":"exact.owner","Name":"Owner"},"Settings":{"kept":17}});
        let context = slot.context.clone();
        let action = slot.uuid.clone();
        let owner = missing_plugin(&host, &context, &action).unwrap();
        assert_eq!(owner.id, "exact.owner");
        assert_eq!(owner.name, "Owner");
        assert!(missing_plugin(&host, &context, "stale.action").is_err());
        host.slots[0].raw = json!({});
        assert!(missing_plugin(&host, &context, &action).is_err());
        host.slots[0].raw = json!({"Plugin":{"UUID":host.plugins[0].id}});
        assert!(missing_plugin(&host, &context, &action).is_err());
        host.slots[0].uuid = host.actions[0].uuid.clone();
        assert!(missing_plugin(&host, &context, &host.actions[0].uuid).is_err());
    }

    #[test]
    fn catalog_check_keeps_account_and_pending_install_untouched() {
        let root = tempfile::tempdir().unwrap();
        let c = controller(root.path());
        let pending = uuid::Uuid::new_v4();
        {
            let mut host = c.shared.lock().unwrap();
            host.plugins.clear();
            host.marketplace.authenticated = Some(true);
            host.marketplace.account = Some("Fixture account".into());
            host.marketplace.pending = Some(pending);
            host.marketplace.updates.busy = true;
        }
        assert!(c.marketplace_request("check_updates", None).is_err());
        c.shared.lock().unwrap().marketplace.updates.busy = false;
        c.marketplace_request("check_updates", None).unwrap();
        for _ in 0..200 {
            if !c.snapshot()["marketplace"]["updates"]["busy"]
                .as_bool()
                .unwrap()
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let state = c.snapshot()["marketplace"].clone();
        assert_eq!(state["authenticated"], true);
        assert_eq!(state["account"], "Fixture account");
        assert_eq!(state["pending"], pending.to_string());
        assert!(state["updates"]["checked_at"].is_number());
        assert_eq!(state["updates"]["plugins"], json!([]));
        c.shared.lock().unwrap().running = false;
        assert!(c.marketplace_request("check_updates", None).is_err());
    }

    #[test]
    fn marketplace_icon_downloads_stay_alive_for_review_then_clean_up() {
        let root = tempfile::tempdir().unwrap();
        let c = controller(root.path());
        let graph = c.snapshot()["library"].clone();
        let plugins = c.snapshot()["plugins"].clone();
        let (owner, source) = icon_download("1");
        c.install_marketplace_icon_pack(&source, owner).unwrap();
        assert!(!source.exists());
        let list = || c.icon_packs(&json!({"operation":"list"})).unwrap();
        assert_eq!(list()["packs"][0]["version"], "1");
        assert!(c.snapshot()["pending_icon_pack_review"].is_null());
        let (owner, source) = icon_download("2");
        c.install_marketplace_icon_pack(&source, owner).unwrap();
        assert!(source.exists(), "Downloaded source must outlive the worker");
        assert!(
            c.marketplace_request("install", Some(uuid::Uuid::new_v4()))
                .is_err()
        );
        assert!(!c.snapshot()["marketplace"]["busy"].as_bool().unwrap());
        let id = c.snapshot()["pending_icon_pack_review"]["id"].clone();
        fs::write(&source, b"changed source").unwrap();
        assert!(
            c.icon_packs(&json!({"operation":"resolve_open","id":id,"apply":true}))
                .is_err()
        );
        assert!(
            source.exists(),
            "Failed apply must retain the pending source"
        );
        assert_eq!(list()["packs"][0]["version"], "1");
        c.icon_packs(&json!({"operation":"resolve_open","id":id,"apply":false}))
            .unwrap();
        assert!(!source.exists());
        let (owner, source) = icon_download("2");
        c.install_marketplace_icon_pack(&source, owner).unwrap();
        let id = c.snapshot()["pending_icon_pack_review"]["id"].clone();
        c.icon_packs(&json!({"operation":"resolve_open","id":id,"apply":true}))
            .unwrap();
        assert!(!source.exists());
        assert_eq!(list()["packs"][0]["version"], "2");
        assert_eq!(list()["archives"][0]["version"], "1");
        assert_eq!(c.snapshot()["library"], graph);
        assert_eq!(
            c.snapshot()["plugins"],
            plugins,
            "Icons must never start a plugin"
        );
        let owner = Arc::new(tempfile::tempdir().unwrap());
        let source = archive(owner.path(), "3", "unexpected.plugin.action");
        assert!(c.install_marketplace_icon_pack(&source, owner).is_err());
        assert!(!source.exists());
        assert_eq!(c.snapshot()["plugins"], plugins);
        let (owner, source) = icon_download("3");
        c.install_marketplace_icon_pack(&source, owner).unwrap();
        drop(c);
        assert!(
            !source.exists(),
            "Shutdown must release an unconfirmed download"
        );
    }

    #[test]
    fn marketplace_busy_coalesces_only_the_same_product_kind() {
        let root = tempfile::tempdir().unwrap();
        let c = controller(root.path());
        let id = uuid::Uuid::new_v4();
        {
            let mut host = c.shared.lock().unwrap();
            host.marketplace.busy = true;
            host.marketplace.pending = Some(id);
            host.marketplace.pending_kind = marketplace::ProductKind::IconPack;
        }
        c.deliver_deep_link(&format!("streamdeck://icons/install/{id}"))
            .unwrap();
        assert!(
            c.deliver_deep_link(&format!("streamdeck://plugins/install/{id}"))
                .is_err()
        );
        assert_eq!(c.snapshot()["marketplace"]["pending_kind"], "icon_pack");
    }
    #[test]
    fn marketplace_install_reuses_lifecycle_and_stages_updates_without_overwrite() {
        let root = tempfile::tempdir().unwrap();
        let c = controller(root.path());
        let package = archive(root.path(), "1.0.0", "marketplace.action");
        let staging = tempfile::tempdir_in(root.path()).unwrap();
        c.install_marketplace_package(&package, staging.path())
            .unwrap();
        let s = c.snapshot();
        assert_eq!(s["plugins"][1]["id"], ID);
        assert_eq!(s["plugins"][1]["status"], "disabled");
        let destination = root
            .path()
            .join(format!("plugins/{ID}.sdPlugin/manifest.json"));
        let before = fs::read(&destination).unwrap();
        let duplicate = tempfile::tempdir_in(root.path()).unwrap();
        c.install_marketplace_package(&package, duplicate.path())
            .unwrap();
        assert_eq!(c.snapshot()["plugins"].as_array().unwrap().len(), 2);
        assert!(
            c.snapshot()["marketplace"]["message"]
                .as_str()
                .unwrap()
                .contains("already installed")
        );
        let update = archive(root.path(), "2.0.0", "marketplace.action");
        let staging = tempfile::tempdir_in(root.path()).unwrap();
        c.install_marketplace_package(&update, staging.path())
            .unwrap();
        assert_eq!(fs::read(&destination).unwrap(), before);
        assert_eq!(
            c.snapshot()["marketplace"]["review"]["new_version"],
            "2.0.0"
        );
        c.marketplace_request("apply", None).unwrap();
        assert_eq!(c.snapshot()["plugins"][1]["version"], "2.0.0");
        assert_eq!(c.snapshot()["plugins"][1]["status"], "disabled");
        assert!(c.snapshot()["marketplace"]["review"].is_null());
        let saved = fs::read_to_string(root.path().join("state.json")).unwrap();
        assert!(!saved.contains("authenticated"));
        assert!(!saved.contains("purchase-link"));
    }
    #[test]
    fn invalid_or_conflicting_packages_leave_managed_directory_untouched() {
        let root = tempfile::tempdir().unwrap();
        let c = controller(root.path());
        let package = archive(root.path(), "1.0.0", "test.action");
        let staging = tempfile::tempdir_in(root.path()).unwrap();
        assert!(
            c.install_marketplace_package(&package, staging.path())
                .is_err()
        );
        assert!(!root.path().join(format!("plugins/{ID}.sdPlugin")).exists());
        assert_eq!(c.snapshot()["plugins"].as_array().unwrap().len(), 1);
        fs::write(&package, "not a zip").unwrap();
        assert!(
            c.install_marketplace_package(&package, staging.path())
                .is_err()
        );
    }
    #[test]
    fn duplicate_inflight_links_are_accepted_without_starting_another_job() {
        let root = tempfile::tempdir().unwrap();
        let c = controller(root.path());
        let id = uuid::Uuid::new_v4();
        {
            let mut host = c.shared.lock().unwrap();
            host.marketplace.busy = true;
            host.marketplace.pending = Some(id);
        }
        c.deliver_deep_link(&format!("streamdeck://plugins/install/{id}"))
            .unwrap();
        assert!(
            c.marketplace_request("install", Some(uuid::Uuid::new_v4()))
                .is_err()
        );
        assert!(c.marketplace_request("logout", None).is_err());
    }
}
