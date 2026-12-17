//! Full-library backup and restore. Runtime state and account data are never imported.
use super::*;
use anyhow::ensure;
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
};

const META: &str = "Deckforge/Library.json";

/// Snapshot the atomically persisted library, without starting a host, renderer,
/// plugin or device. The running app may continue using its separate session lock.
pub(super) fn create_automatic_backup(state: &Path, reason: &str) -> Result<Value> {
    ensure!(
        matches!(reason, "manual" | "before-update" | "scheduled" | "startup"),
        "Unknown backup reason"
    );
    let session = state.join("session.json");
    const SESSION_LIMIT: u64 = 512 * 1024 * 1024;
    let session = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(session)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(json!({"created":false,"reason":"No saved profile library"}));
        }
        Err(error) => return Err(error.into()),
    };
    let stat = session.metadata()?;
    ensure!(
        stat.is_file() && stat.len() <= SESSION_LIMIT,
        "Saved session is not a bounded regular file"
    );
    let state = state.canonicalize()?;
    let mut bytes = Vec::new();
    session.take(SESSION_LIMIT + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= SESSION_LIMIT,
        "Saved session exceeds backup read limit"
    );
    let saved: Saved =
        serde_json::from_slice(&bytes).context("Invalid saved session; no backup created")?;
    let library = saved.library.unwrap_or_else(|| {
        let device = saved
            .device_config
            .as_ref()
            .map(|config| config.id.clone())
            .unwrap_or_else(|| format!("backup-legacy-{}", saved.model.profile_model()));
        Library::for_model(saved.slots, &device, saved.model)
    });
    ensure!(
        !library.profiles.is_empty(),
        "Saved profile library is empty"
    );
    let (plugins, actions) = load_plugins(saved.plugins, saved.reference_app.as_deref())?;
    let roots = actions
        .iter()
        .filter_map(|action| {
            plugins
                .iter()
                .find(|plugin| plugin.id == action.plugin)
                .map(|plugin| (action.uuid.clone(), plugin.root.clone()))
        })
        .collect();
    let mut devices: Vec<_> = saved
        .devices
        .iter()
        .map(|device| DeviceInfo {
            device: device.device.clone(),
            model: device.model,
            name: device.name.clone(),
            navigation: device.navigation.clone(),
            smart: saved
                .smart_profiles
                .get(&device.scope)
                .cloned()
                .unwrap_or_default(),
        })
        .collect();
    // Earlier multi-profile sessions may not yet contain explicit device records.
    for profile in &library.profiles {
        if devices.iter().any(|device| device.device == profile.device) {
            continue;
        }
        devices.push(DeviceInfo {
            device: profile.device.clone(),
            model: profile.model,
            name: None,
            navigation: device_pool::Navigation {
                active_profile: profile.id.clone(),
                active_page: library
                    .cursors
                    .get(&profile.id)
                    .or_else(|| profile.page_order.first())
                    .context("Saved profile has no current page")?
                    .clone(),
                ..Default::default()
            },
            smart: Default::default(),
        });
    }
    let mut metadata = Metadata {
        version: 1,
        profiles: library
            .profiles
            .iter()
            .map(|profile| {
                (
                    profile.id.clone(),
                    ProfileInfo {
                        device: profile.device.clone(),
                        model: profile.model,
                        readonly: profile.readonly,
                        owner_plugin: profile.owner_plugin.clone(),
                    },
                )
            })
            .collect(),
        devices,
        cursors: library.cursors.clone(),
        folders: library.folder_paths.clone(),
    };
    metadata.prune_smart();
    let capture = Capture {
        profiles: library.profiles,
        metadata,
        roots,
        state: state.clone(),
        sources: vec![],
        backup_source: library.backup_source,
    };
    let files = capture.files_with_resources(true)?;
    let directory = state.join("profile-backups");
    fs::create_dir_all(&directory)?;
    let stat = fs::symlink_metadata(&directory)?;
    ensure!(
        stat.is_dir() && !stat.file_type().is_symlink(),
        "Automatic backup directory must be a real directory"
    );
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))?;
    let created = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let stem = format!("automatic-{created}-{}", uuid::Uuid::new_v4());
    let path = directory.join(format!("{stem}.streamDeckProfilesBackup"));
    let staged = tempfile::tempdir_in(&directory)?;
    let pending_archive = staged.path().join("profiles.streamDeckProfilesBackup");
    let mut digest = String::new();
    backup_export::write_validated_archive(&pending_archive, &files, |archive| {
        validate_metadata(&capture.metadata, archive, &saved.devices)?;
        digest = archive.source_sha256.clone();
        Ok(())
    })?;
    // Atomic publication without replacing any pre-existing path.
    crate::package::rename_without_replacing(&pending_archive, &path)?;
    let receipt = json!({"created":true,"path":path,"created_at":created,"reason":reason,
        "profiles":capture.profiles.len(),"sha256":digest,
        "bytes":fs::metadata(&path)?.len(),"format_version":1});
    use std::io::Write;
    let mut pending = tempfile::NamedTempFile::new_in(&directory)?;
    pending.write_all(&serde_json::to_vec_pretty(&receipt)?)?;
    pending.as_file().sync_all()?;
    pending
        .persist(directory.join(format!("{stem}.json")))
        .map_err(|error| error.error)?;
    File::open(&directory)?.sync_all()?;
    Ok(receipt)
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileInfo {
    device: String,
    model: Model,
    readonly: bool,
    owner_plugin: Option<String>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeviceInfo {
    device: String,
    model: Model,
    name: Option<String>,
    navigation: device_pool::Navigation,
    smart: smart_profiles::Config,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    version: u32,
    profiles: BTreeMap<String, ProfileInfo>,
    devices: Vec<DeviceInfo>,
    cursors: HashMap<String, String>,
    folders: HashMap<String, Vec<String>>,
}
impl Metadata {
    fn prune_smart(&mut self) {
        for device in &mut self.devices {
            let compatible = |id: &str| {
                self.profiles.get(id).is_some_and(|p| {
                    p.device == device.device && p.model.profile_compatible(device.model)
                })
            };
            device.smart.bindings.retain(|id, _| compatible(id));
            if device
                .smart
                .fallback
                .as_deref()
                .is_some_and(|id| !compatible(id))
            {
                device.smart.fallback = None;
            }
        }
    }
}
struct Capture {
    profiles: Vec<library::Profile>,
    metadata: Metadata,
    roots: HashMap<String, PathBuf>,
    state: PathBuf,
    sources: Vec<PathBuf>,
    backup_source: Option<PathBuf>,
}
impl Capture {
    fn files(&self) -> Result<BTreeMap<String, Vec<u8>>> {
        self.files_with_resources(false)
    }

    fn files_with_resources(&self, skip_unreadable: bool) -> Result<BTreeMap<String, Vec<u8>>> {
        let mut files = backup_export::build_with_resources(
            &self.profiles,
            &self.metadata.cursors,
            &self.roots,
            skip_unreadable,
        )?;
        if let Some(source) = &self.backup_source {
            let original = crate::profile_backup::Backup::load(source)?;
            let roots: Vec<_> = original
                .bundles()
                .iter()
                .map(|b| {
                    b.manifest_path()
                        .trim_end_matches("manifest.json")
                        .to_owned()
                })
                .collect();
            let used: HashSet<_> = original
                .bundles()
                .iter()
                .flat_map(|b| b.files().map(|(name, _)| name.to_owned()))
                .collect();
            for (name, bytes) in original.files() {
                if name == META
                    || roots.iter().any(|root| name.starts_with(root))
                    || (used.contains(name) && name != "Resources/manifest.json")
                {
                    continue;
                }
                let retained = if name.starts_with("Deckforge/OriginalLibrary/") {
                    name.to_owned()
                } else {
                    format!(
                        "Deckforge/OriginalLibrary/{:x}/{name}",
                        Sha256::digest(bytes)
                    )
                };
                if let Some(previous) = files.get(&retained) {
                    ensure!(previous == bytes, "Retained backup data collision");
                } else {
                    files.insert(retained, bytes.to_vec());
                }
            }
        }
        let metadata = serde_json::to_vec(&self.metadata)?;
        ensure!(
            metadata.len() <= 4 * 1024 * 1024,
            "Backup metadata exceeds 4 MiB"
        );
        files.insert(META.into(), metadata);
        Ok(files)
    }
    fn write_recovery(&self) -> Result<PathBuf> {
        let directory = self.state.join("profile-recovery");
        fs::create_dir_all(&directory)?;
        let stat = fs::symlink_metadata(&directory)?;
        ensure!(
            stat.is_dir() && !stat.file_type().is_symlink(),
            "Recovery directory must be a real directory"
        );
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))?;
        let recovery = directory.join(format!("{}.streamDeckProfilesBackup", uuid::Uuid::new_v4()));
        backup_export::write_archive(&recovery, &self.files_with_resources(true)?)
            .context("Could not create recovery backup; no profiles were replaced")?;
        Ok(recovery)
    }

    fn export(&self, path: &Path) -> Result<Value> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let destination = parent
            .canonicalize()?
            .join(path.file_name().context("Backup filename missing")?);
        ensure!(
            !destination.starts_with(self.state.canonicalize()?),
            "Choose a backup destination outside Deckforge's managed state"
        );
        if let Ok(existing) = destination.canonicalize() {
            ensure!(
                !self
                    .sources
                    .iter()
                    .filter_map(|p| p.canonicalize().ok())
                    .any(|p| p == existing),
                "Choose a backup destination outside the profile sources"
            );
        }
        let previous =
            backup_export::write_validated_archive(&destination, &self.files()?, |archive| {
                validate_metadata(&self.metadata, archive, &[])
            })?;
        Ok(json!({"path":destination,"profiles":self.profiles.len(),"previous_file":previous}))
    }
}
fn retain_backup(state: &Path, backup: &crate::profile_backup::Backup) -> Result<PathBuf> {
    let directory = state.join("sources");
    fs::create_dir_all(&directory)?;
    let path = directory.join(format!(
        "restore-{}.streamDeckProfilesBackup",
        uuid::Uuid::new_v4()
    ));
    let files = backup
        .files()
        .map(|(name, bytes)| (name.to_owned(), bytes.to_vec()))
        .collect();
    backup_export::write_archive(&path, &files)?;
    Ok(path)
}

fn validate_metadata(
    metadata: &Metadata,
    backup: &crate::profile_backup::Backup,
    existing_devices: &[device_pool::Record],
) -> Result<()> {
    ensure!(
        metadata.version == 1,
        "Unsupported Deckforge backup metadata version"
    );
    ensure!(
        !metadata.devices.is_empty()
            && metadata.devices.len() <= crate::device_registry::MAX_WORKERS,
        "Invalid backup device count"
    );
    ensure!(
        metadata.profiles.len() == backup.bundles().len(),
        "Backup metadata profile list differs from archive"
    );
    let mut devices = HashSet::new();
    for device in &metadata.devices {
        ensure!(
            device.name.as_ref().is_none_or(
                |name| name.chars().count() <= 128 && !name.chars().any(char::is_control)
            ),
            "Invalid backup device name"
        );
        ensure!(
            !device.device.is_empty()
                && device.device.len() <= 4096
                && !device.device.chars().any(char::is_control)
                && devices.insert(&device.device),
            "Invalid or duplicate backup device"
        );
        if let Some(existing) = existing_devices.iter().find(|r| r.device == device.device) {
            ensure!(
                existing.model == device.model,
                "Backup device model differs from associated device"
            );
        }
        ensure!(
            metadata
                .profiles
                .get(&device.navigation.active_profile)
                .is_some_and(
                    |p| p.device == device.device && p.model.profile_compatible(device.model)
                ),
            "Backup active profile is missing or incompatible with its device"
        );
        for (id, binding) in &device.smart.bindings {
            binding.validate()?;
            ensure!(
                metadata.profiles.get(id).is_some_and(
                    |p| p.device == device.device && p.model.profile_compatible(device.model)
                ),
                "Smart Profile binding refers to another or missing device profile"
            );
        }
        if let Some(id) = &device.smart.fallback {
            ensure!(
                metadata.profiles.get(id).is_some_and(
                    |p| p.device == device.device && p.model.profile_compatible(device.model)
                ),
                "Smart Profile fallback is missing"
            );
        }
        for (plugin, profiles) in &device.navigation.bundles {
            for id in profiles.values().flatten() {
                ensure!(
                    metadata
                        .profiles
                        .get(id)
                        .is_some_and(|p| p.device == device.device
                            && p.owner_plugin.as_ref() == Some(plugin)),
                    "Bundled profile ownership is invalid"
                );
            }
        }
    }
    for bundle in backup.bundles() {
        let info = metadata
            .profiles
            .get(&bundle.uuid)
            .context("Backup profile metadata missing")?;
        ensure!(
            devices.contains(&info.device),
            "Backup profile device missing"
        );
        ensure!(
            Model::from_profile_model(bundle.raw["Device"]["Model"].as_str().unwrap_or(""))
                == Some(info.model),
            "Backup profile model metadata differs"
        );
    }
    for (id, page) in &metadata.cursors {
        ensure!(
            backup
                .bundles()
                .iter()
                .any(|b| &b.uuid == id && b.page(page).is_some()),
            "Backup cursor refers to a missing page"
        );
    }
    for (id, pages) in &metadata.folders {
        ensure!(
            pages.len() <= 64
                && backup
                    .bundles()
                    .iter()
                    .any(|b| &b.uuid == id && pages.iter().all(|p| b.page(p).is_some())),
            "Backup folder cursor is invalid"
        );
    }
    for bundle in backup.bundles() {
        if let Some(device) = bundle.raw["Device"]["UUID"]
            .as_str()
            .filter(|id| !id.is_empty())
        {
            ensure!(
                device == metadata.profiles[&bundle.uuid].device,
                "Backup profile device metadata differs"
            );
        }
    }
    Ok(())
}
impl Controller {
    pub fn profile_backups(&self, request: &Value) -> Result<Value> {
        if request["operation"]
            .as_str()
            .is_some_and(|op| op.starts_with("automatic_"))
        {
            let state = {
                let host = self.shared.lock().unwrap();
                ensure!(host.running, "Host has stopped");
                host.state_path
                    .parent()
                    .context("State directory missing")?
                    .to_owned()
            };
            return automatic_backups::request(&state, request);
        }
        let path = Path::new(request["path"].as_str().context("Backup path missing")?);
        match request["operation"]
            .as_str()
            .context("Backup operation missing")?
        {
            "export" => {
                let capture = self.shared.lock().unwrap().capture_backup()?;
                capture.export(path)
            }
            "inspect" | "restore" => {
                let backup = crate::profile_backup::Backup::load(path)?;
                let mut host = self.shared.lock().unwrap();
                ensure!(host.running, "Host has stopped");
                let metadata = host.backup_metadata(&backup)?;
                if request["operation"] == "inspect" {
                    let installed = host.actions.iter().map(|a| a.uuid.clone()).collect();
                    let mut info = backup.inspect(Some(&installed));
                    info["path"] = json!(path);
                    info["current_profiles"] = json!(host.library.profiles.len());
                    info["expected_library"] = json!(host.backup_library_stamp()?);
                    info["devices"] = json!(
                        metadata
                            .devices
                            .iter()
                            .map(|d| json!({"device":d.device,"model":d.model,"name":d.name,
                        "existing":host.device_scope(&d.device).is_some()}))
                            .collect::<Vec<_>>()
                    );
                    return Ok(info);
                }
                ensure!(
                    request["confirm"] == true,
                    "Confirm replacement of all profiles"
                );
                ensure!(
                    request["sha256"].as_str() == Some(backup.source_sha256.as_str()),
                    "Backup changed; inspect it again before restoring"
                );
                ensure!(
                    request["expected_library"].as_str()
                        == Some(host.backup_library_stamp()?.as_str()),
                    "Profile library changed; inspect the backup again"
                );
                let capture = host.capture_backup()?;
                drop(host);
                let recovery = capture.write_recovery()?;
                let retained = retain_backup(&capture.state, &backup)?;
                let mut host = self.shared.lock().unwrap();
                let result = (|| {
                    ensure!(host.running, "Host has stopped");
                    ensure!(
                        request["expected_library"].as_str()
                            == Some(host.backup_library_stamp()?.as_str()),
                        "Profile library changed during restore preparation; inspect the backup again"
                    );
                    host.restore_prepared_backup(backup, metadata, recovery, &retained)
                })();
                if result.is_err() {
                    let _ = fs::remove_file(retained);
                }
                result
            }
            _ => bail!("Unknown backup operation"),
        }
    }
}
impl Host {
    fn capture_backup(&mut self) -> Result<Capture> {
        self.sync_all_devices();
        let mut metadata = Metadata {
            version: 1,
            profiles: self
                .library
                .profiles
                .iter()
                .map(|p| {
                    (
                        p.id.clone(),
                        ProfileInfo {
                            device: p.device.clone(),
                            model: p.model,
                            readonly: p.readonly,
                            owner_plugin: p.owner_plugin.clone(),
                        },
                    )
                })
                .collect(),
            devices: self
                .device_records()
                .into_iter()
                .map(|r| DeviceInfo {
                    smart: self
                        .smart_profiles
                        .get(&r.scope)
                        .cloned()
                        .unwrap_or_default(),
                    device: r.device,
                    model: r.model,
                    name: r.name,
                    navigation: r.navigation,
                })
                .collect(),
            cursors: self.library.cursors.clone(),
            folders: self.library.folder_paths.clone(),
        };
        metadata.prune_smart();
        Ok(Capture {
            backup_source: self.library.backup_source.clone(),
            profiles: self.library.profiles.clone(),
            metadata,
            roots: self
                .actions
                .iter()
                .filter_map(|a| {
                    self.plugins
                        .iter()
                        .find(|p| p.id == a.plugin)
                        .map(|p| (a.uuid.clone(), p.root.clone()))
                })
                .collect(),
            state: self
                .state_path
                .parent()
                .context("State directory missing")?
                .to_owned(),
            sources: self
                .retained_asset_sources()
                .into_iter()
                .map(Path::to_owned)
                .collect(),
        })
    }
    fn backup_library_stamp(&self) -> Result<String> {
        // Live feedback/settings may change during review. Profile membership,
        // names and device ownership must still match the reviewed destination.
        let identity: Vec<_> = self
            .library
            .profiles
            .iter()
            .map(|p| (&p.id, &p.name, &p.device, p.model))
            .collect();
        Ok(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&identity)?)
        ))
    }
    fn backup_metadata(&self, backup: &crate::profile_backup::Backup) -> Result<Metadata> {
        let metadata = if let Some((_, bytes)) = backup.files().find(|(name, _)| *name == META) {
            ensure!(
                bytes.len() <= 4 * 1024 * 1024,
                "Backup metadata exceeds 4 MiB"
            );
            serde_json::from_slice::<Metadata>(bytes)
                .context("Invalid Deckforge library metadata")?
        } else {
            let mut metadata = Metadata {
                version: 1,
                profiles: BTreeMap::new(),
                devices: vec![],
                cursors: HashMap::new(),
                folders: HashMap::new(),
            };
            for bundle in backup.bundles() {
                let model = Model::from_profile_model(
                    bundle.raw["Device"]["Model"]
                        .as_str()
                        .context("Backup profile model missing")?,
                )
                .context("Unsupported backup profile model")?;
                let id = bundle.raw["Device"]["UUID"]
                    .as_str()
                    .filter(|id| !id.is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| {
                        if model.profile_compatible(self.model) {
                            self.device.clone()
                        } else {
                            format!("backup-{}", model.profile_model())
                        }
                    });
                let readonly = bundle.raw["ReadOnly"].as_bool().unwrap_or(false);
                let owner_plugin = bundle.raw["InstalledByPluginUUID"]
                    .as_str()
                    .map(str::to_owned);
                metadata.profiles.insert(
                    bundle.uuid.clone(),
                    ProfileInfo {
                        device: id.clone(),
                        model,
                        readonly,
                        owner_plugin,
                    },
                );
                metadata
                    .cursors
                    .insert(bundle.uuid.clone(), bundle.current_page.clone());
                if !metadata.devices.iter().any(|d| d.device == id) {
                    metadata.devices.push(DeviceInfo {
                        device: id.clone(),
                        model,
                        name: None,
                        navigation: device_pool::Navigation {
                            active_profile: bundle.uuid.clone(),
                            active_page: bundle.current_page.clone(),
                            ..Default::default()
                        },
                        smart: Default::default(),
                    });
                }
                if let Some(binding) = smart_profiles::archive::read(bundle)? {
                    metadata
                        .devices
                        .iter_mut()
                        .find(|d| d.device == id)
                        .unwrap()
                        .smart
                        .bindings
                        .insert(bundle.uuid.clone(), binding);
                }
            }
            metadata
        };
        validate_metadata(&metadata, backup, &self.device_records())?;
        Ok(metadata)
    }
    #[cfg(test)]
    fn restore_backup(
        &mut self,
        backup: crate::profile_backup::Backup,
        metadata: Metadata,
    ) -> Result<Value> {
        let capture = self.capture_backup()?;
        let recovery = capture.write_recovery()?;
        let retained = retain_backup(&capture.state, &backup)?;
        let result = self.restore_prepared_backup(backup, metadata, recovery, &retained);
        if result.is_err() {
            let _ = fs::remove_file(retained);
        }
        result
    }

    fn restore_prepared_backup(
        &mut self,
        backup: crate::profile_backup::Backup,
        metadata: Metadata,
        recovery: PathBuf,
        retained: &Path,
    ) -> Result<Value> {
        let mut staged_sources = Vec::new();
        let result = self
            .prepare_restore(&backup, &metadata, retained, &mut staged_sources)
            .and_then(|(next, records, smart)| self.commit_restore(next, records, smart));
        match result {
            Err(error) => {
                // Commit errors roll memory back. Sources are unique to this
                // preparation, and no graph references them before the save.
                for path in staged_sources {
                    if !self
                        .library
                        .profiles
                        .iter()
                        .any(|p| p.source.as_ref() == Some(&path))
                    {
                        let _ = fs::remove_file(path);
                    }
                }
                Err(error.context(format!(
                    "Restore failed; existing profiles retained. Recovery: {}",
                    recovery.display()
                )))
            }
            Ok(refresh_errors) => {
                self.history.clear("Profile library restored from backup");
                self.clipboard = None;
                self.system_status = format!(
                    "Restored {} profiles. Recovery backup: {}",
                    backup.bundles().len(),
                    recovery.display()
                );
                self.log(self.system_status.clone());
                Ok(
                    json!({"restored":true,"profiles":backup.bundles().len(),"recovery":recovery,"refresh_errors":refresh_errors}),
                )
            }
        }
    }
    fn prepare_restore(
        &mut self,
        backup: &crate::profile_backup::Backup,
        metadata: &Metadata,
        retained: &Path,
        sources: &mut Vec<PathBuf>,
    ) -> Result<(Library, Vec<device_pool::Record>, smart_profiles::Configs)> {
        let mut next = Library {
            cursors: metadata.cursors.clone(),
            folder_paths: metadata.folders.clone(),
            ..Default::default()
        };
        for bundle in backup.bundles() {
            let info = &metadata.profiles[&bundle.uuid];
            let (mut profile, current) =
                self.prepare_bundle(bundle.clone(), info.owner_plugin.as_deref(), info.readonly)?;
            let source = profile
                .source
                .clone()
                .context("Prepared profile has no source")?;
            sources.push(source.clone());
            // Keep cross-profile identities, but give restored media a fresh
            // cache namespace so current actions' files are never overwritten.
            let cache_id = profile.id.clone();
            profile.id = bundle.uuid.clone();
            profile.device = info.device.clone();
            for page in &mut profile.pages {
                page.asset_source = Some(transfer::AssetSource {
                    source: source.clone(),
                    manifest: page
                        .source_manifest
                        .clone()
                        .context("Imported page source missing")?,
                    profile: cache_id.clone(),
                });
            }
            next.cursors.entry(profile.id.clone()).or_insert(current);
            next.profiles.push(profile);
        }
        next.backup_source = Some(retained.to_owned());
        let mut records = self.device_records();
        for device in &metadata.devices {
            if !records.iter().any(|r| r.device == device.device) {
                records.push(device_pool::Record {
                    scope: uuid::Uuid::new_v4().to_string(),
                    device: device.device.clone(),
                    name: device.name.clone(),
                    model: device.model,
                    firmware: "unknown".into(),
                    config: None,
                    navigation: Default::default(),
                });
            }
        }
        ensure!(
            records.len() <= crate::device_registry::MAX_WORKERS,
            "Restore would exceed 32 associated devices"
        );
        let mut smart = HashMap::new();
        for record in &mut records {
            if let Some(device) = metadata.devices.iter().find(|d| d.device == record.device) {
                record.navigation = device.navigation.clone();
                record.name = device.name.clone();
                smart.insert(record.scope.clone(), device.smart.clone());
            } else {
                // An attached device absent from the backup still needs a valid
                // empty projection. None of its old profiles survive replacement.
                let default = Library::for_model(vec![], &record.device, record.model);
                record.navigation = device_pool::Navigation {
                    active_profile: default.active_profile,
                    active_page: default.active_page,
                    ..Default::default()
                };
                next.profiles.extend(default.profiles);
            }
            let mut nav = record.navigation.clone();
            history::repair_navigation(&next, record, &mut nav)?;
            record.navigation = nav;
            history::set_navigation(&mut next, &record.navigation);
            next.validate()?;
            next.visible()?;
        }
        history::set_navigation(
            &mut next,
            &records
                .iter()
                .find(|r| r.scope == self.scope)
                .context("Active device missing")?
                .navigation,
        );
        ensure!(
            next.profiles.len() <= 256,
            "Restoring profiles plus defaults for associated devices would exceed 256 profiles"
        );
        Ok((next, records, smart))
    }
    fn commit_restore(
        &mut self,
        next: Library,
        records: Vec<device_pool::Record>,
        smart: smart_profiles::Configs,
    ) -> Result<Vec<String>> {
        let previous_records = self.device_records();
        let previous_name = self.device_name.clone();
        let slots = next.visible()?;
        let previous_library = std::mem::replace(&mut self.library, next);
        let previous_smart = std::mem::replace(&mut self.smart_profiles, smart);
        let previous_slots = std::mem::replace(&mut self.slots, slots);
        let mut added = Vec::new();
        for record in &records {
            if record.scope == self.scope {
                self.device_name = record.name.clone();
                continue;
            }
            if let Some(runtime) = self.other_devices.get_mut(&record.scope) {
                runtime.navigation = record.navigation.clone();
                runtime.device_name = record.name.clone();
            } else {
                self.other_devices.insert(
                    record.scope.clone(),
                    device_pool::DeviceRuntime::new(record.clone()),
                );
                added.push(record.scope.clone());
            }
        }
        let mode = std::mem::replace(&mut self.canonical_graph_update, true);
        if let Err(error) = self.persist() {
            self.library = previous_library;
            self.smart_profiles = previous_smart;
            self.slots = previous_slots;
            self.device_name = previous_name;
            for scope in added {
                self.other_devices.remove(&scope);
            }
            for record in previous_records {
                if let Some(runtime) = self.other_devices.get_mut(&record.scope) {
                    runtime.navigation = record.navigation;
                    runtime.device_name = record.name;
                }
            }
            self.canonical_graph_update = mode;
            return Err(error);
        }
        self.slots = previous_slots;
        let mut errors = Vec::new();
        for record in records {
            self.invalidate_smart_scope(&record.scope);
            if let Err(error) = self.with_scope(&record.scope, |host| host.refresh_page_impl(false))
            {
                errors.push(format!("{}: {error}", record.device));
            }
        }
        self.canonical_graph_update = mode;
        self.evict_profile_assets();
        Ok(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automatic_backup_prunes_legacy_bindings_skips_missing_resources_and_roundtrips_layouts() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(dir.path());
        host.state_path = dir.path().join("session.json");
        let foreign = Library::for_model(vec![], &host.device, Model::Mini)
            .profiles
            .remove(0);
        let foreign_id = foreign.id.clone();
        let active = host.library.active_profile.clone();
        host.library.profiles.push(foreign);
        host.device_name = Some("Archived device name".into());
        let config: smart_profiles::Config = serde_json::from_value(json!({
            "enabled":true, "fallback":"deleted", "bindings": {
                "deleted":{"kind":"window_class","value":"Missing"},
                foreign_id.clone():{"kind":"window_class","value":"Foreign"},
                active.clone():{"kind":"window_class","value":"Live"}
            }
        }))
        .unwrap();
        host.smart_profiles.insert(host.scope.clone(), config);
        let good = dir.path().join("good.txt");
        fs::write(&good, b"still included").unwrap();
        host.slots[0].resources = Some(BTreeMap::from([
            ("good".into(), good.to_string_lossy().into_owned()),
            (
                "bad".into(),
                dir.path()
                    .join("missing.txt")
                    .to_string_lossy()
                    .into_owned(),
            ),
        ]));
        host.persist().unwrap();
        let result = create_automatic_backup(dir.path(), "startup").unwrap();
        let backup =
            crate::profile_backup::Backup::load(Path::new(result["path"].as_str().unwrap()))
                .unwrap();
        let metadata = host.backup_metadata(&backup).unwrap();
        assert!(metadata.profiles.contains_key(&foreign_id));
        assert_eq!(
            metadata.devices[0]
                .smart
                .bindings
                .keys()
                .collect::<Vec<_>>(),
            vec![&active]
        );
        assert!(metadata.devices[0].smart.fallback.is_none());
        assert!(
            backup
                .files()
                .any(|(name, bytes)| name.ends_with("/good.txt") && bytes == b"still included")
        );
        assert!(
            !backup
                .files()
                .any(|(name, _)| name.ends_with("/missing.txt"))
        );

        // The recovery snapshot itself must tolerate the same unavailable resource.
        host.device_name = Some("Name changed after backup".into());
        host.restore_backup(backup, metadata).unwrap();
        assert_eq!(host.device_name.as_deref(), Some("Archived device name"));
        assert_eq!(host.library.active_profile, active);
    }

    #[test]
    fn manual_backup_does_not_replace_destination_on_invalid_metadata() {
        let root = tempfile::tempdir().unwrap();
        let out = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(root.path());
        host.device_name = Some("invalid\nname".into());
        let path = out.path().join("manual.streamDeckProfilesBackup");
        fs::write(&path, b"original").unwrap();
        let error = host.capture_backup().unwrap().export(&path).unwrap_err();
        assert!(error.to_string().contains("Invalid backup device name"));
        assert_eq!(fs::read(&path).unwrap(), b"original");
        assert_eq!(fs::read_dir(out.path()).unwrap().count(), 1);
    }

    #[test]
    fn v1_restore_and_reexport_preserve_page_identity_originals_and_styles() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(dir.path());
        let id = "a4d52e2e-2e5f-4de8-a8b1-b2f5f516e874";
        let child = "395bc702-c28d-491a-89a0-5e8ee47f6c93";
        let root = format!("{id}.sdProfile/");
        let original = serde_json::to_vec_pretty(&json!({"Version":"1.0","Name":"Legacy restored",
            "DeviceModel":host.model.profile_model(),"DeviceUUID":host.device,"AppIdentifier":"original-program",
            "Actions":{"0,0":{"UUID":"com.elgato.streamdeck.profile.openchild","Settings":{"ProfileUUID":child}},
                "1,0":{"UUID":"com.elgato.streamdeck.multiactions.routine2","Settings":{"Routine":[{
                    "UUID":"com.elgato.streamdeck.obs.scene","Settings":{"scene":"untouched-scene"},
                    "States":[{"Title":"Old","FFamily":"Liberation Serif","FStyle":"Italic","FSize":15,"TitleShow":"show"}]}]}}
            }})).unwrap();
        let files = BTreeMap::from([
            (format!("{root}manifest.json"), original.clone()),
            (
                format!(
                    "{root}Profiles/{}.sdProfile/manifest.json",
                    child.to_uppercase()
                ),
                br#"{"Actions":{},"unknown":"child-data"}"#.to_vec(),
            ),
            (format!("{root}opaque.bin"), b"untouched-asset".to_vec()),
        ]);
        let source = dir.path().join("legacy.streamDeckProfilesBackup");
        backup_export::write_archive(&source, &files).unwrap();
        let source_bytes = fs::read(&source).unwrap();
        let before = crate::profile_backup::Backup::load(&source).unwrap();
        let expected = before.bundles()[0].current_page.clone();
        restore(&mut host, &source).unwrap();
        assert_eq!(fs::read(&source).unwrap(), source_bytes);
        assert_eq!(host.library.active_page, expected);
        let profile = host.library.profiles.iter().find(|p| p.id == id).unwrap();
        assert_eq!(profile.pages.len(), 3);
        assert_eq!(
            profile.page_order.as_slice(),
            std::slice::from_ref(&expected)
        );
        let action = &profile
            .pages
            .iter()
            .find(|p| p.id == expected)
            .unwrap()
            .slots[1]
            .children[0][0];
        assert_eq!(action.uuid, "com.elgato.obsstudio.scene");
        assert_eq!(action.settings["scene"], "untouched-scene");
        assert_eq!(action.states[0]["FontSize"], 20);
        fs::remove_file(source).unwrap();
        let out = dir.path().join("converted.streamDeckProfilesBackup");
        save(&mut host, &out);
        let result = crate::profile_backup::Backup::load(&out).unwrap();
        assert!(result.files().any(|(_, bytes)| bytes == original));
        assert!(result.files().any(|(_, bytes)| bytes == b"untouched-asset"));
        assert_eq!(
            result
                .bundles()
                .iter()
                .find(|b| b.uuid == id)
                .unwrap()
                .current_page,
            expected
        );
        let count = result.files().count();
        let previous_names: HashSet<_> = result.files().map(|(name, _)| name.to_owned()).collect();
        restore(&mut host, &out).unwrap();
        let again = dir.path().join("again.streamDeckProfilesBackup");
        save(&mut host, &again);
        let result = crate::profile_backup::Backup::load(&again).unwrap();
        assert!(
            result.files().count() <= count + 2,
            "Unexpected repeated archive growth: {:?}",
            result
                .files()
                .filter(|(name, _)| !previous_names.contains(*name))
                .map(|(name, _)| name)
                .collect::<Vec<_>>()
        );
        assert!(result.files().any(|(_, bytes)| bytes == original));
        let count = result.files().count();
        restore(&mut host, &again).unwrap();
        let third = dir.path().join("third.streamDeckProfilesBackup");
        save(&mut host, &third);
        assert_eq!(
            crate::profile_backup::Backup::load(&third)
                .unwrap()
                .files()
                .count(),
            count
        );
    }

    #[test]
    fn saved_library_backup_preserves_devices_and_settings_without_runtime_or_globals() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(dir.path());
        host.state_path = dir.path().join("session.json");
        host.globals.insert(
            "private.account".into(),
            json!({"token":"never-export-this-global"}),
        );
        host.add_simulated_device("B", Model::Plus).unwrap();
        host.with_device("B", |h| {
            h.assign("Keypad", 1, "test.action")?;
            let mut slot = h.slots.iter().find(|s| s.index == 1).unwrap().clone();
            slot.settings = json!({"preserved":27});
            h.store_slot(slot);
            Ok(())
        })
        .unwrap();
        host.persist().unwrap();
        let before = fs::read(&host.state_path).unwrap();
        let result =
            create_automatic_backup(host.state_path.parent().unwrap(), "before-update").unwrap();
        let path = Path::new(result["path"].as_str().unwrap());
        assert_eq!(fs::read(&host.state_path).unwrap(), before);
        assert_eq!(result["profiles"], host.library.profiles.len());
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let backup = crate::profile_backup::Backup::load(path).unwrap();
        assert!(
            !backup
                .files()
                .any(|(_, bytes)| String::from_utf8_lossy(bytes)
                    .contains("never-export-this-global"))
        );
        let metadata = host.backup_metadata(&backup).unwrap();
        assert_eq!(metadata.devices.len(), 2);
        host.restore_backup(backup, metadata).unwrap();
        host.with_device("B", |h| {
            assert_eq!(
                h.slots.iter().find(|s| s.index == 1).unwrap().settings["preserved"],
                27
            );
            Ok(())
        })
        .unwrap();
        assert_eq!(
            host.globals["private.account"]["token"],
            "never-export-this-global"
        );
    }

    #[test]
    fn automatic_backup_rejects_invalid_metadata_and_symlink_directory_before_publication() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(dir.path());
        host.state_path = dir.path().join("session.json");
        host.persist().unwrap();
        let state = host.state_path.parent().unwrap();
        let before = fs::read(&host.state_path).unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), state.join("profile-backups")).unwrap();
        assert!(create_automatic_backup(state, "before-update").is_err());
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
        fs::remove_file(state.join("profile-backups")).unwrap();
        let mut malformed: Value = serde_json::from_slice(&before).unwrap();
        malformed["devices"][0]["name"] = json!("bad\nname");
        fs::write(&host.state_path, serde_json::to_vec(&malformed).unwrap()).unwrap();
        assert!(create_automatic_backup(state, "before-update").is_err());
        assert_eq!(
            fs::read_dir(state.join("profile-backups")).unwrap().count(),
            0
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(&host.state_path).unwrap()).unwrap(),
            malformed
        );
    }
    fn save(host: &mut Host, path: &Path) {
        let capture = host.capture_backup().unwrap();
        backup_export::write_archive(path, &capture.files().unwrap()).unwrap();
    }
    fn restore(host: &mut Host, path: &Path) -> Result<Value> {
        let backup = crate::profile_backup::Backup::load(path)?;
        let metadata = host.backup_metadata(&backup)?;
        host.restore_backup(backup, metadata)
    }
    #[test]
    fn native_backup_review_coalesces_and_guards_cancellation_and_restore() {
        let directory = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(directory.path());
        let path = directory.path().join("one.streamDeckProfilesBackup");
        save(&mut host, &path);
        let other = directory.path().join("other.streamDeckProfilesBackup");
        fs::copy(&path, &other).unwrap();
        let controller = Controller {
            shared: Arc::new(Mutex::new(host)),
        };
        let before = serde_json::to_value(&controller.shared.lock().unwrap().library).unwrap();
        let mut manager = crate::desktop_backup_file::Manager::default();
        let review = manager.prepare(&controller, &path, None).unwrap();
        assert_eq!(
            manager.prepare(&controller, &path, None).unwrap()["review_id"],
            review["review_id"]
        );
        assert!(manager.prepare(&controller, &other, None).is_err());
        assert!(manager.cancel("wrong-review").is_err());
        let id = review["review_id"].as_str().unwrap();
        let refreshed = manager.prepare(&controller, &path, Some(id)).unwrap();
        assert_ne!(refreshed["review_id"], review["review_id"]);
        let mut stale = review.clone();
        stale["operation"] = json!("restore");
        stale["confirm"] = json!(true);
        assert!(manager.restore(&controller, &stale).is_err());
        assert_eq!(
            serde_json::to_value(&controller.shared.lock().unwrap().library).unwrap(),
            before
        );
        manager
            .cancel(refreshed["review_id"].as_str().unwrap())
            .unwrap();
        assert!(manager.snapshot().is_null());
        let mut apply = manager.prepare(&controller, &path, None).unwrap();
        apply["operation"] = json!("restore");
        assert!(manager.restore(&controller, &apply).is_err());
        assert!(!manager.snapshot().is_null());
        apply["confirm"] = json!(true);
        assert_eq!(
            manager.restore(&controller, &apply).unwrap()["restored"],
            true
        );
        assert!(manager.snapshot().is_null());
    }

    #[test]
    fn all_devices_restore_profiles_settings_navigation_and_smart_rules_with_recovery() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(dir.path());
        let first = host.library.active_profile.clone();
        host.globals
            .insert("private.account".into(), json!({"token":"never-in-backup"}));
        host.add_simulated_device("B", Model::Plus).unwrap();
        host.with_device("B", |h| {
            h.assign("Keypad", 1, "test.action")?;
            let mut s = h.slots.iter().find(|s| s.index == 1).unwrap().clone();
            s.settings = json!({"second":27});
            h.store_slot(s);
            h.persist()
        })
        .unwrap();
        host.smart_profiles.insert(
            host.scope.clone(),
            smart_profiles::Config {
                enabled: true,
                fallback: Some(first.clone()),
                bindings: BTreeMap::from([(
                    first.clone(),
                    smart_profiles::Binding {
                        kind: smart_profiles::Kind::WindowClass,
                        value: "Fixture application".into(),
                        name: "Fixture".into(),
                    },
                )]),
            },
        );
        host.library.current_mut().unwrap().readonly = true;
        host.library.current_mut().unwrap().owner_plugin = Some("test.plugin".into());
        host.library.bundles.insert(
            "test.plugin".into(),
            HashMap::from([("fixture.sdProfile".into(), Some(first.clone()))]),
        );
        let expected = host.capture_backup().unwrap().metadata;
        let path = dir.path().join("all.streamDeckProfilesBackup");
        save(&mut host, &path);
        let original = fs::read(&path).unwrap();
        let backup = crate::profile_backup::Backup::load(&path).unwrap();
        assert!(
            !backup
                .files()
                .any(|(_, b)| String::from_utf8_lossy(b).contains("never-in-backup"))
        );
        host.library_command(&json!({"command":"profile_create","name":"Remove this"}))
            .unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        host.plugins[0].sender = Some(tx);
        let answer = restore(&mut host, &path).unwrap();
        assert_eq!(answer["restored"], true);
        assert_eq!(answer["refresh_errors"], json!([]));
        assert_eq!(host.library.profiles.len(), expected.profiles.len());
        assert_eq!(
            host.smart_profiles[&host.scope].fallback,
            Some(first.clone())
        );
        assert_eq!(
            host.smart_profiles[&host.scope].bindings[&first].value,
            "Fixture application"
        );
        assert!(host.library.current().unwrap().readonly);
        assert_eq!(
            host.library.current().unwrap().owner_plugin.as_deref(),
            Some("test.plugin")
        );
        assert_eq!(
            host.library.bundles["test.plugin"]["fixture.sdProfile"],
            Some(first)
        );
        host.with_device("B", |h| {
            assert_eq!(
                h.slots.iter().find(|s| s.index == 1).unwrap().settings["second"],
                27
            );
            Ok(())
        })
        .unwrap();
        assert_eq!(host.globals["private.account"]["token"], "never-in-backup");
        assert!(
            std::iter::from_fn(|| rx.try_recv().ok())
                .any(|m| m["event"] == "willAppear" && m["device"] == "B")
        );
        let recovery =
            crate::profile_backup::Backup::load(Path::new(answer["recovery"].as_str().unwrap()))
                .unwrap();
        assert!(recovery.bundles().iter().any(|b| b.name == "Remove this"));
        assert_eq!(fs::read(&path).unwrap(), original);
        let saved: Saved = serde_json::from_slice(&fs::read(&host.state_path).unwrap()).unwrap();
        assert_eq!(
            saved.library.unwrap().profiles.len(),
            expected.profiles.len()
        );
    }
    #[test]
    fn failed_persist_keeps_all_devices_holds_events_and_owned_sources() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(dir.path());
        host.add_simulated_device("B", Model::Plus).unwrap();
        let path = dir.path().join("backup.streamDeckProfilesBackup");
        save(&mut host, &path);
        host.input(InputEvent::Key {
            index: 0,
            pressed: true,
        })
        .unwrap();
        host.sync_all_devices();
        let before = serde_json::to_value(&host.library).unwrap();
        let devices = serde_json::to_value(host.device_records()).unwrap();
        let held = host.held.clone();
        let (tx, mut rx) = mpsc::unbounded_channel();
        host.plugins[0].sender = Some(tx);
        host.state_path = dir.path().join("cannot-write");
        fs::create_dir(&host.state_path).unwrap();
        assert!(restore(&mut host, &path).is_err());
        assert_eq!(serde_json::to_value(&host.library).unwrap(), before);
        assert_eq!(
            serde_json::to_value(host.device_records()).unwrap(),
            devices
        );
        assert_eq!(host.held, held);
        assert!(rx.try_recv().is_err());
        assert_eq!(fs::read_dir(dir.path().join("sources")).unwrap().count(), 0);
    }
    #[test]
    fn resource_cache_is_private_to_restore_and_archive_survives_deleted_source() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(dir.path());
        let input = dir.path().join("media.bin");
        fs::write(&input, b"old media").unwrap();
        let mut slot = host.slots[0].clone();
        slot.resources = Some(BTreeMap::from([(
            "file".into(),
            input.to_str().unwrap().into(),
        )]));
        host.store_slot(slot);
        let backup = dir.path().join("media.streamDeckProfilesBackup");
        save(&mut host, &backup);
        restore(&mut host, &backup).unwrap();
        let old = PathBuf::from(&host.slots[0].resources.as_ref().unwrap()["file"]);
        assert_eq!(fs::read(&old).unwrap(), b"old media");
        fs::write(&old, b"current media").unwrap();
        restore(&mut host, &backup).unwrap();
        let new = PathBuf::from(&host.slots[0].resources.as_ref().unwrap()["file"]);
        assert_ne!(old, new);
        assert_eq!(fs::read(&old).unwrap(), b"current media");
        assert_eq!(fs::read(&new).unwrap(), b"old media");
        fs::remove_file(backup).unwrap();
        fs::remove_file(input).unwrap();
        let out = dir.path().join("portable.streamDeckProfilesBackup");
        save(&mut host, &out);
        let parsed = crate::profile_backup::Backup::load(&out).unwrap();
        assert!(parsed.files().any(|(_, bytes)| bytes == b"old media"));
    }
    #[test]
    fn foreign_devices_and_unused_archive_data_survive_restore_and_later_backups() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(dir.path());
        let mut files = host.capture_backup().unwrap().files().unwrap();
        files.remove(META);
        let root = files
            .keys()
            .find(|p| p.ends_with(".sdProfile/manifest.json"))
            .unwrap()
            .clone();
        let mut raw: Value = serde_json::from_slice(&files[&root]).unwrap();
        raw["Device"] = json!({"Model":Model::Mini.profile_model(),"UUID":"foreign-mini"});
        files.insert(root, serde_json::to_vec(&raw).unwrap());
        files.insert("Unknown/global.bin".into(), b"opaque-global-data".to_vec());
        files.insert(
            "Resources/manifest.json".into(),
            br#"{"resources":{"unused":{"file":"unused.bin"}},"opaque":42}"#.to_vec(),
        );
        files.insert(
            "Resources/unused.bin".into(),
            b"unused-resource-data".to_vec(),
        );
        let path = dir.path().join("foreign.streamDeckProfilesBackup");
        backup_export::write_archive(&path, &files).unwrap();
        restore(&mut host, &path).unwrap();
        fs::remove_file(&path).unwrap();
        assert!(
            host.other_devices
                .values()
                .any(|d| d.device == "foreign-mini" && !d.connected)
        );
        assert!(host.library.current().unwrap().device == host.device && host.slots.is_empty());
        let out = dir.path().join("again.streamDeckProfilesBackup");
        save(&mut host, &out);
        let backup = crate::profile_backup::Backup::load(&out).unwrap();
        assert!(backup.files().any(|(_, b)| b == b"opaque-global-data"));
        assert!(backup.files().any(|(_, b)| b == b"unused-resource-data"));
        let count = backup.files().count();
        restore(&mut host, &out).unwrap();
        save(&mut host, &path);
        assert!(
            crate::profile_backup::Backup::load(&path)
                .unwrap()
                .files()
                .count()
                <= count + 2
        );
    }
    #[test]
    fn controller_requires_review_source_hash_and_destination_membership() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(dir.path());
        let path = dir.path().join("source.streamDeckProfilesBackup");
        save(&mut host, &path);
        let controller = Controller {
            shared: Arc::new(Mutex::new(host)),
        };
        let review = controller
            .profile_backups(&json!({"operation":"inspect","path":path}))
            .unwrap();
        let mut request = json!({"operation":"restore","path":path,"sha256":review["sha256"],"expected_library":review["expected_library"]});
        assert!(controller.profile_backups(&request).is_err());
        request["confirm"] = json!(true);
        request["sha256"] = json!("changed");
        assert!(controller.profile_backups(&request).is_err());
        request["sha256"] = review["sha256"].clone();
        controller.shared.lock().unwrap().library.profiles[0].name = "Changed during review".into();
        assert!(controller.profile_backups(&request).is_err());
        assert!(!dir.path().join("profile-recovery").exists());
    }
}
