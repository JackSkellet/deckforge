//! Native profile-library backup construction. Individual profile export owns
//! action serialization; this module joins its output without merging identities
//! from unrelated resource registries or exposing live host state.
use super::*;
use anyhow::ensure;
use std::{io::Write, os::unix::fs::OpenOptionsExt};

const MAX_FILES: usize = 10_000;
const MAX_FILE: usize = 32 * 1024 * 1024;
const MAX_TOTAL: usize = 512 * 1024 * 1024;
const MAX_PROFILE: usize = 128 * 1024 * 1024;

#[cfg(test)]
pub(super) fn build(
    profiles: &[library::Profile],
    cursors: &HashMap<String, String>,
    plugin_roots: &HashMap<String, PathBuf>,
) -> Result<BTreeMap<String, Vec<u8>>> {
    build_with_resources(profiles, cursors, plugin_roots, false)
}

pub(super) fn build_with_resources(
    profiles: &[library::Profile],
    cursors: &HashMap<String, String>,
    plugin_roots: &HashMap<String, PathBuf>,
    skip_unreadable: bool,
) -> Result<BTreeMap<String, Vec<u8>>> {
    ensure!(
        !profiles.is_empty() && profiles.len() <= 256,
        "Backup requires 1 to 256 profiles"
    );
    let mut identities = HashSet::new();
    let mut output = BTreeMap::new();
    let mut total = 0usize;
    let mut registry = serde_json::Map::new();
    let mut profile_sizes = Vec::new();
    for profile in profiles {
        let id = uuid::Uuid::parse_str(&profile.id).context("Backup profile ID must be a UUID")?;
        ensure!(
            !id.is_nil() && identities.insert(id),
            "Duplicate or zero backup profile ID"
        );
        let current = cursors
            .get(&profile.id)
            .or_else(|| profile.page_order.first())
            .context("Backup profile has no current page")?;
        let files = export::build_profile_files_with_resources(
            profile,
            current,
            plugin_roots,
            skip_unreadable,
        )?;
        let source_root = [
            format!("{}.sdProfile/", profile.id),
            format!("Profiles/{}.sdProfile/", profile.id),
        ]
        .into_iter()
        .find(|root| files.contains_key(&format!("{root}manifest.json")))
        .context("Exported profile root is missing")?;
        let target_root = format!("Profiles/{}.sdProfile/", profile.id);
        let archival: Vec<_> = files
            .iter()
            .filter(|(name, _)| {
                !name.starts_with(&source_root)
                    && (!name.starts_with("Resources/")
                        || name.as_str() == "Resources/manifest.json")
            })
            .collect();
        let mut digest = blake3::Hasher::new();
        for (name, bytes) in &archival {
            digest.update(&(name.len() as u64).to_le_bytes());
            digest.update(name.as_bytes());
            digest.update(&(bytes.len() as u64).to_le_bytes());
            digest.update(bytes);
        }
        let relative_archive = format!("Deckforge/OriginalPackage-{}/", digest.finalize().to_hex());
        let reusable = archival.iter().all(|(name, bytes)| {
            files
                .get(&format!("{source_root}{relative_archive}{name}"))
                .is_none_or(|existing| existing == *bytes)
        });
        let archive_root = if reusable {
            format!("{target_root}{relative_archive}")
        } else {
            loop {
                let candidate = format!("Deckforge/OriginalPackage-{}/", uuid::Uuid::new_v4());
                if !files
                    .keys()
                    .any(|path| path.starts_with(&format!("{source_root}{candidate}")))
                {
                    break format!("{target_root}{candidate}");
                }
            }
        };
        let mut resource_ids = HashMap::new();
        if let Some(bytes) = files.get("Resources/manifest.json") {
            let original: Value =
                serde_json::from_slice(bytes).context("Invalid exported resource registry")?;
            let resources = original["resources"]
                .as_object()
                .context("Exported resource registry must contain an object")?;
            for (old_id, metadata) in resources {
                profile::safe_path(old_id)?;
                ensure!(!old_id.contains('/'), "Resource ID must be one component");
                let relative = metadata["file"]
                    .as_str()
                    .context("Resource file mapping missing")?;
                profile::safe_path(relative)?;
                let relative = relative.strip_prefix("Resources/").unwrap_or(relative);
                ensure!(
                    relative != "manifest.json",
                    "Resource cannot reference registry"
                );
                ensure!(
                    files.contains_key(&format!("Resources/{relative}")),
                    "Exported resource file is missing"
                );
                let new_id = uuid::Uuid::parse_str(old_id)
                    .ok()
                    .filter(|id| !id.is_nil())
                    .map(|id| id.to_string())
                    .filter(|id| !registry.contains_key(id))
                    .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
                let mut metadata = metadata.clone();
                metadata["file"] = json!(resource_namespace(&profile.id, relative));
                ensure!(
                    registry.insert(new_id.clone(), metadata).is_none(),
                    "Resource ID collision"
                );
                resource_ids.insert(old_id.clone(), new_id);
            }
        }
        let page_manifests: HashSet<_> = profile
            .pages
            .iter()
            .map(|page| format!("{source_root}{}", page.manifest_path))
            .collect();
        let mut profile_size = 0usize;
        for (name, bytes) in files {
            let (target, bytes) = if let Some(relative) = name.strip_prefix(&source_root) {
                let mut bytes = bytes;
                if relative == "manifest.json" {
                    let mut raw: Value = serde_json::from_slice(&bytes)?;
                    ensure!(raw.is_object(), "Profile manifest must be an object");
                    if !raw["Device"].is_object() {
                        raw["Device"] = json!({});
                    }
                    raw["Device"]["Model"] = json!(profile.model.profile_model());
                    raw["Device"]["UUID"] = json!(profile.device);
                    bytes = serde_json::to_vec_pretty(&raw)?;
                } else if page_manifests.contains(&name) {
                    let mut raw: Value = serde_json::from_slice(&bytes)?;
                    rewrite_page_resources(&mut raw, &resource_ids)?;
                    bytes = serde_json::to_vec_pretty(&raw)?;
                }
                (format!("{target_root}{relative}"), bytes)
            } else if let Some(relative) = name
                .strip_prefix("Resources/")
                .filter(|relative| *relative != "manifest.json")
            {
                // The full per-profile resource namespace remains byte exact,
                // including unused files and unknown resource-side metadata.
                (
                    format!("Resources/{}", resource_namespace(&profile.id, relative)),
                    bytes,
                )
            } else {
                // Package/global metadata has no safe shared merge semantics.
                // Preserve its exact bytes as inert per-profile archival data.
                (format!("{archive_root}{name}"), bytes)
            };
            if let Some(existing) = output.get(&target) {
                ensure!(existing == &bytes, "Conflicting backup path");
                continue;
            }
            profile_size = profile_size
                .checked_add(bytes.len())
                .context("Profile size overflow")?;
            insert(&mut output, &mut total, target, bytes)?;
        }
        profile_sizes.push(profile_size);
    }
    let registry = serde_json::to_vec_pretty(&json!({"resources":registry}))?;
    // This conservative bound includes all retained per-profile resources plus
    // the shared registry, matching the reader even before it filters resources.
    ensure!(
        profile_sizes.iter().all(|size| size
            .checked_add(registry.len())
            .is_some_and(|size| size <= MAX_PROFILE)),
        "Backup profile exceeds 128 MiB expanded limit"
    );
    insert(
        &mut output,
        &mut total,
        "Resources/manifest.json".into(),
        registry,
    )?;
    Ok(output)
}

fn resource_namespace(profile: &str, relative: &str) -> String {
    let prefix = format!("{profile}/");
    if relative.starts_with(&prefix) {
        relative.to_owned()
    } else {
        format!("{prefix}{relative}")
    }
}

fn insert(
    files: &mut BTreeMap<String, Vec<u8>>,
    total: &mut usize,
    name: String,
    bytes: Vec<u8>,
) -> Result<()> {
    profile::safe_path(&name)?;
    ensure!(
        name.len() <= 4096 && name.matches('/').count() < 32 && !name.chars().any(char::is_control),
        "Backup path is too long, deeply nested or contains control characters"
    );
    ensure!(bytes.len() <= MAX_FILE, "Backup file exceeds 32 MiB");
    ensure!(files.len() < MAX_FILES, "Backup exceeds 10000 files");
    ensure!(!files.contains_key(&name), "Duplicate backup path");
    *total = total
        .checked_add(bytes.len())
        .context("Backup size overflow")?;
    ensure!(*total <= MAX_TOTAL, "Backup exceeds 512 MiB expanded limit");
    files.insert(name, bytes);
    Ok(())
}

fn rewrite_page_resources(page: &mut Value, mapping: &HashMap<String, String>) -> Result<()> {
    if let Some(controllers) = page.get_mut("Controllers").and_then(Value::as_array_mut) {
        for controller in controllers {
            if let Some(actions) = controller.get_mut("Actions") {
                rewrite_action_tree(actions, mapping)?;
            }
        }
    } else if let Some(actions) = page.get_mut("Actions") {
        rewrite_action_tree(actions, mapping)?;
    }
    Ok(())
}

fn rewrite_action_tree(value: &mut Value, mapping: &HashMap<String, String>) -> Result<()> {
    match value {
        Value::Array(values) => {
            for value in values {
                rewrite_action_tree(value, mapping)?;
            }
        }
        Value::Object(fields) => {
            if fields.get("UUID").is_some_and(Value::is_string) {
                if let Some(resources) =
                    fields.get_mut("Resources").filter(|value| !value.is_null())
                {
                    for token in resources
                        .as_object_mut()
                        .context("Action Resources must be an object")?
                        .values_mut()
                    {
                        let id = token
                            .as_str()
                            .context("Action resource reference must be text")?;
                        *token = json!(
                            mapping
                                .get(id)
                                .context("Action references a missing resource")?
                        );
                    }
                }
                if let Some(children) = fields.get_mut("Actions") {
                    rewrite_action_tree(children, mapping)?;
                }
            } else if let Some(children) = fields.get_mut("Actions") {
                rewrite_action_tree(children, mapping)?;
            } else {
                for (key, child) in fields {
                    if key != "Settings" {
                        rewrite_action_tree(child, mapping)?;
                    }
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// Publish only a completely validated archive. Recovery copies and the new
/// archive are private files; no existing destination is touched before validation.
pub(super) fn write_archive(
    path: &Path,
    files: &BTreeMap<String, Vec<u8>>,
) -> Result<Option<PathBuf>> {
    write_validated_archive(path, files, |_| Ok(()))
}

pub(super) fn write_validated_archive(
    path: &Path,
    files: &BTreeMap<String, Vec<u8>>,
    validate: impl FnOnce(&crate::profile_backup::Backup) -> Result<()>,
) -> Result<Option<PathBuf>> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut pending = tempfile::NamedTempFile::new_in(parent)?;
    let mut total = 0usize;
    let mut names = HashSet::new();
    ensure!(files.len() <= MAX_FILES, "Backup exceeds 10000 files");
    {
        let mut writer = zip::ZipWriter::new(pending.as_file_mut());
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, bytes) in files {
            profile::safe_path(name)?;
            ensure!(
                names.insert(name.to_lowercase()),
                "Case-colliding backup paths"
            );
            ensure!(bytes.len() <= MAX_FILE, "Backup file exceeds 32 MiB");
            total = total
                .checked_add(bytes.len())
                .context("Backup size overflow")?;
            ensure!(total <= MAX_TOTAL, "Backup exceeds 512 MiB expanded limit");
            writer.start_file(name, options)?;
            writer.write_all(bytes)?;
        }
        writer.finish()?;
    }
    pending.as_file().sync_all()?;
    let archive = crate::profile_backup::Backup::load(pending.path())
        .context("Exported backup failed roundtrip validation")?;
    validate(&archive)?;
    let parent_handle = File::open(parent)?;
    let backup = match fs::symlink_metadata(path) {
        Ok(metadata) => {
            ensure!(
                metadata.is_file() && !metadata.file_type().is_symlink(),
                "Backup destination must be a regular file"
            );
            let mut source = fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(path)?;
            ensure!(
                source.metadata()?.is_file(),
                "Backup destination must be a regular file"
            );
            let name = path
                .file_name()
                .context("Backup destination has no filename")?
                .to_string_lossy();
            let backup = parent.join(format!("{name}.backup-{}", uuid::Uuid::new_v4()));
            let mut target = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&backup)?;
            std::io::copy(&mut source, &mut target)?;
            target.sync_all()?;
            parent_handle.sync_all()?;
            Some(backup)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    pending.persist(path).map_err(|error| error.error)?;
    parent_handle
        .sync_all()
        .context("Backup was saved, but directory synchronization failed")?;
    Ok(backup)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn animated_image() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut bytes);
            for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
                encoder
                    .encode_frame(image::Frame::new(image::RgbaImage::from_pixel(
                        2,
                        2,
                        image::Rgba(color),
                    )))
                    .unwrap();
            }
        }
        bytes
    }

    fn imported(root: &Path, suffix: &str, resource: &[u8]) -> library::Profile {
        let profile_id = uuid::Uuid::new_v4().to_string();
        let page = uuid::Uuid::new_v4().to_string();
        let profile_root = format!("Profiles/{profile_id}.sdProfile/");
        let page_root = format!("{profile_root}Profiles/{page}/");
        let files = BTreeMap::from([
            (format!("{profile_root}manifest.json"),serde_json::to_vec(&json!({"Name":suffix,"Version":"3.0",
                "Device":{"Model":"20GBD9901","UUID":"old-device","UnknownDeviceField":true},
                "Pages":{"Default":page,"Current":page,"Pages":[page]},"UnknownProfile":{"keep":17}})).unwrap()),
            (format!("{page_root}manifest.json"),serde_json::to_vec(&json!({"UnknownPage":{"keep":19},"Controllers":[{"Type":"Keypad","Actions":{"0,0":{
                "UUID":"missing.container","Plugin":{"UUID":"missing.plugin"},"Settings":{"Resources":{"file":"shared"},"UUID":"opaque.setting"},
                "States":[{"Image":"animation.gif","Title":"Kept"}],"Resources":{"file":"shared"},
                "Actions":[{"Actions":[{"UUID":"missing.child","Resources":{"file":"shared"},"Settings":{"Resources":{"file":"shared"},"token":"opaque-secret"},"UnknownChild":23}]}],
                "UnknownAction":29}}}]})).unwrap()),
            (format!("{page_root}animation.gif"),animated_image()),
            (format!("{profile_root}unknown.bin"),vec![0,255,19]),
            ("package.json".into(),br#"{"FormatVersion":1,"PackageUnknown":31}"#.to_vec()),
            ("outer-unknown.bin".into(),b"outer-original".to_vec()),
            ("Resources/manifest.json".into(),br#"{"resources":{"shared":{"file":"shared/audio.wav","EntryUnknown":37}},"RegistryUnknown":41}"#.to_vec()),
            ("Resources/shared/audio.wav".into(),resource.to_vec()),
            ("Resources/unknown.bin".into(),b"resource-unknown".to_vec()),
        ]);
        let source = root.join(format!("{suffix}.streamDeckProfile"));
        export::write_archive(&source, &files).unwrap();
        let mut host = super::super::tests::fixture(root);
        let (mut profile, _) = host
            .prepare_bundle(profile::load_bundle(&source).unwrap(), None, false)
            .unwrap();
        profile.device = format!("current-{suffix}");
        profile.model = Model::Mini;
        profile
    }

    #[test]
    fn resource_rewriting_ignores_page_controller_and_plugin_metadata() {
        let opaque = json!({"UUID":"metadata","Resources":{"key":"opaque"}});
        let mut page = json!({"UUID":"page-id","Metadata":opaque,"Controllers":[{"UUID":"controller-id","Metadata":opaque,"Actions":{"0,0":{"UUID":"action","Settings":opaque,"Resources":{"file":"old"}}}}]});
        rewrite_page_resources(&mut page, &HashMap::from([("old".into(), "new".into())])).unwrap();
        assert_eq!(page["Metadata"], opaque);
        assert_eq!(page["Controllers"][0]["Metadata"], opaque);
        assert_eq!(page["Controllers"][0]["Actions"]["0,0"]["Settings"], opaque);
        assert_eq!(
            page["Controllers"][0]["Actions"]["0,0"]["Resources"]["file"],
            "new"
        );
    }

    #[test]
    fn conflicting_resources_nested_missing_actions_and_animation_roundtrip() {
        let directory = tempfile::tempdir().unwrap();
        let a = imported(directory.path(), "a", b"media-a");
        let b = imported(directory.path(), "b", b"media-b");
        let input = vec![a, b];
        let before = serde_json::to_value(&input).unwrap();
        let files = build(&input, &HashMap::new(), &HashMap::new()).unwrap();
        assert_eq!(serde_json::to_value(&input).unwrap(), before);
        let target = directory.path().join("all.streamDeckProfilesBackup");
        assert!(write_archive(&target, &files).unwrap().is_none());
        let backup = crate::profile_backup::Backup::load(&target).unwrap();
        assert_eq!(backup.bundles().len(), 2);
        let mut ids = HashSet::new();
        for bundle in backup.bundles() {
            assert_eq!(
                bundle.raw["Device"]["UUID"],
                format!("current-{}", bundle.name)
            );
            assert_eq!(bundle.raw["Device"]["Model"], Model::Mini.profile_model());
            assert_eq!(bundle.raw["Device"]["UnknownDeviceField"], true);
            assert_eq!(bundle.raw["UnknownProfile"]["keep"], 17);
            let page = bundle.page(&bundle.current_page).unwrap();
            assert_eq!(page.page_raw["UnknownPage"]["keep"], 19);
            let action = &page.page_raw["Controllers"][0]["Actions"]["0,0"];
            assert_eq!(action["UUID"], "missing.container");
            assert_eq!(action["UnknownAction"], 29);
            assert_eq!(
                action["Settings"],
                json!({"Resources":{"file":"shared"},"UUID":"opaque.setting"})
            );
            let id = action["Resources"]["file"].as_str().unwrap();
            assert!(ids.insert(id.to_owned()));
            assert_ne!(id, "shared");
            assert_eq!(
                bundle.resource(id).unwrap().1,
                format!("media-{}", bundle.name).as_bytes()
            );
            let child = &action["Actions"][0]["Actions"][0];
            assert_eq!(child["UUID"], "missing.child");
            assert_eq!(child["UnknownChild"], 23);
            assert_eq!(child["Resources"]["file"], id);
            assert_eq!(
                child["Settings"],
                json!({"Resources":{"file":"shared"},"token":"opaque-secret"})
            );
            assert_eq!(page.asset("animation.gif").unwrap(), animated_image());
            assert!(
                bundle
                    .files()
                    .any(|(path, bytes)| path.ends_with("/unknown.bin") && bytes == [0, 255, 19])
            );
            assert!(
                bundle
                    .files()
                    .any(|(path, bytes)| path.ends_with("/outer-unknown.bin")
                        && bytes == b"outer-original")
            );
            // Single-profile export now declares plugin dependencies even when
            // their actions have no resources. Preserve unknown package fields,
            // while checking the intentionally enriched exported metadata.
            assert!(bundle.files().any(|(path, bytes)| {
                path.ends_with("/package.json")
                    && serde_json::from_slice::<Value>(bytes).is_ok_and(|package| {
                        package
                            == json!({"FormatVersion":1,"PackageUnknown":31,
                            "RequiredPlugins":["missing.plugin"]})
                    })
            }));
            assert!(bundle.files().any(|(path,bytes)|path.contains("OriginalPackage-") && path.ends_with("Resources/manifest.json") && bytes == br#"{"resources":{"shared":{"file":"shared/audio.wav","EntryUnknown":37}},"RegistryUnknown":41}"#));
        }
        let registry: Value = serde_json::from_slice(&files["Resources/manifest.json"]).unwrap();
        for item in registry["resources"].as_object().unwrap().values() {
            assert_eq!(item["EntryUnknown"], 37);
        }
        assert!(files.values().any(|bytes| bytes == b"resource-unknown"));
    }

    #[test]
    fn repeated_restore_export_keeps_resource_paths_and_archival_metadata_bounded() {
        let directory = tempfile::tempdir().unwrap();
        let mut profiles = vec![imported(directory.path(), "cycle", b"cycle-media")];
        let mut previous_count = None;
        for cycle in 0..4 {
            let files = build(&profiles, &HashMap::new(), &HashMap::new()).unwrap();
            let id = &profiles[0].id;
            assert!(
                !files
                    .keys()
                    .any(|path| path.contains(&format!("Resources/{id}/{id}/")))
            );
            if cycle >= 2 {
                assert_eq!(Some(files.len()), previous_count);
            }
            previous_count = Some(files.len());
            let path = directory
                .path()
                .join(format!("cycle-{cycle}.streamDeckProfilesBackup"));
            write_archive(&path, &files).unwrap();
            let backup = crate::profile_backup::Backup::load(&path).unwrap();
            profiles = backup
                .bundles()
                .iter()
                .map(|bundle| {
                    let source = directory
                        .path()
                        .join(format!("cycle-{cycle}.streamDeckProfile"));
                    export::write_archive(
                        &source,
                        &bundle
                            .files()
                            .map(|(name, bytes)| (name.to_owned(), bytes.to_vec()))
                            .collect(),
                    )
                    .unwrap();
                    let mut host = super::super::tests::fixture(directory.path());
                    let (mut restored, _) = host
                        .prepare_bundle(profile::load_bundle(&source).unwrap(), None, false)
                        .unwrap();
                    restored.id = bundle.uuid.clone();
                    restored.device = bundle.raw["Device"]["UUID"].as_str().unwrap().into();
                    restored
                })
                .collect();
        }
    }

    #[test]
    fn destination_is_private_backed_up_and_unchanged_when_validation_fails() {
        let directory = tempfile::tempdir().unwrap();
        let profile = imported(directory.path(), "private", b"media");
        let files = build(&[profile], &HashMap::new(), &HashMap::new()).unwrap();
        let path = directory.path().join("existing.streamDeckProfilesBackup");
        fs::write(&path, b"existing-backup-bytes").unwrap();
        let backup = write_archive(&path, &files).unwrap().unwrap();
        assert_eq!(fs::read(&backup).unwrap(), b"existing-backup-bytes");
        assert_eq!(
            fs::metadata(&backup).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let saved = fs::read(&path).unwrap();
        let mut invalid = files.clone();
        invalid.insert(
            "Resources/manifest.json".into(),
            br#"{"resources":{"broken":{"file":"missing.bin"}}}"#.to_vec(),
        );
        assert!(write_archive(&path, &invalid).is_err());
        assert_eq!(fs::read(&path).unwrap(), saved);
        let directory_target = directory.path().join("directory");
        fs::create_dir(&directory_target).unwrap();
        assert!(write_archive(&directory_target, &files).is_err());
        assert!(directory_target.is_dir());
        let link = directory.path().join("link");
        symlink(&path, &link).unwrap();
        assert!(write_archive(&link, &files).is_err());
        assert_eq!(fs::read(&path).unwrap(), saved);
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }

    #[test]
    fn invalid_identity_and_dangling_action_resource_fail_before_output() {
        let directory = tempfile::tempdir().unwrap();
        let mut profile = imported(directory.path(), "invalid", b"media");
        assert!(
            build(
                &[profile.clone(), profile.clone()],
                &HashMap::new(),
                &HashMap::new()
            )
            .is_err()
        );
        profile.id = "not-a-uuid".into();
        assert!(build(&[profile], &HashMap::new(), &HashMap::new()).is_err());
        let mut raw = json!({"Controllers":[{"Type":"Keypad","Actions":{"0,0":{"UUID":"missing.action","Resources":{"file":"missing"}}}}]});
        assert!(rewrite_page_resources(&mut raw, &HashMap::new()).is_err());
    }
}
