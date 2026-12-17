//! Bounded inspection of native profile-library backup ZIPs. The archive stays
//! immutable in memory; inspection never extracts files or executes actions.
use crate::profile::{self, ProfileBundle};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
    sync::Arc,
};

mod v1;
mod v1_aliases;

const MAX_PROFILES: usize = 256;
const MAX_ENTRIES: usize = 10_000;
const MAX_FILE: u64 = 32 * 1024 * 1024;
const MAX_TOTAL: usize = 512 * 1024 * 1024;
const MAX_PROFILE: usize = 128 * 1024 * 1024;

#[derive(Debug)]
pub struct Backup {
    pub source_sha256: String,
    pub legacy: bool,
    files: Arc<BTreeMap<String, Vec<u8>>>,
    bundles: Vec<ProfileBundle>,
}

impl Backup {
    pub fn load(path: &Path) -> Result<Self> {
        let mut file = crate::package::open_archive(path, MAX_TOTAL as u64)?;
        let source_sha256 = hash(&mut file)?;
        let mut archive = crate::package::read_zip(file)?;
        ensure!(
            archive.len() <= MAX_ENTRIES,
            "Backup contains too many entries"
        );
        let mut files = BTreeMap::new();
        let mut names = HashSet::new();
        let mut file_names = HashSet::new();
        let mut directories = HashSet::new();
        let mut original_directories = HashSet::new();
        let mut total = 0usize;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let name = entry
                .name()
                .strip_suffix('/')
                .unwrap_or(entry.name())
                .to_owned();
            profile::safe_path(&name)?;
            ensure!(
                name.len() <= 4096 && name.matches('/').count() < 32,
                "Backup path is too long or deeply nested"
            );
            ensure!(
                !name.chars().any(char::is_control),
                "Backup path contains control characters"
            );
            let folded = name.to_lowercase();
            ensure!(
                names.insert(folded.clone()),
                "Duplicate or case-colliding backup path"
            );
            if let Some(mode) = entry.unix_mode() {
                let kind = mode & 0o170000;
                ensure!(
                    kind == 0 || kind == 0o100000 || (kind == 0o040000 && entry.is_dir()),
                    "Backup contains a symlink or special file"
                );
            }
            for (index, _) in name.match_indices('/') {
                original_directories.insert(name[..index].to_owned());
            }
            for (index, _) in folded.match_indices('/') {
                directories.insert(folded[..index].to_owned());
            }
            if entry.is_dir() {
                original_directories.insert(name);
                directories.insert(folded);
                continue;
            }
            file_names.insert(folded);
            ensure!(entry.size() <= MAX_FILE, "Backup file exceeds 32 MiB");
            ensure!(
                entry.size() <= (MAX_TOTAL - total) as u64,
                "Backup exceeds 512 MiB expanded limit"
            );
            let mut bytes = Vec::new();
            (&mut entry).take(MAX_FILE + 1).read_to_end(&mut bytes)?;
            ensure!(
                bytes.len() <= MAX_FILE as usize,
                "Backup file exceeds 32 MiB"
            );
            total = total
                .checked_add(bytes.len())
                .context("Backup size overflow")?;
            ensure!(total <= MAX_TOTAL, "Backup exceeds 512 MiB expanded limit");
            files.insert(name, bytes);
        }
        ensure!(
            file_names.is_disjoint(&directories),
            "Backup path is both file and directory"
        );
        let mut file = archive.into_inner();
        ensure!(
            hash(&mut file)? == source_sha256,
            "Backup changed during inspection"
        );
        Self::parse(files, original_directories, source_sha256)
    }

    fn parse(
        mut files: BTreeMap<String, Vec<u8>>,
        directories: HashSet<String>,
        source_sha256: String,
    ) -> Result<Self> {
        ensure!(
            directories
                .iter()
                .all(|name| name.to_lowercase() != "profiles" || name == "Profiles"),
            "Backup Profiles directory has ambiguous casing"
        );
        let has_profiles = directories.contains("Profiles");
        let mut roots = Vec::new();
        let mut identities = HashSet::new();
        for directory in &directories {
            let parts: Vec<_> = directory.split('/').collect();
            let candidate = match parts.as_slice() {
                [folder] => Some((*folder, false)),
                ["Profiles", folder] => Some((*folder, true)),
                _ => None,
            };
            let Some((folder, modern)) =
                candidate.filter(|(folder, _)| folder.to_lowercase().ends_with(".sdprofile"))
            else {
                continue;
            };
            ensure!(
                folder.ends_with(".sdProfile"),
                "Backup profile extension has ambiguous casing"
            );
            ensure!(
                modern == has_profiles,
                "Backup mixes modern and legacy profile roots"
            );
            let id = folder.strip_suffix(".sdProfile").unwrap();
            let uuid =
                uuid::Uuid::parse_str(id).context("Backup profile directory is not a UUID")?;
            ensure!(!uuid.is_nil(), "Backup profile UUID must not be zero");
            ensure!(identities.insert(uuid), "Duplicate backup profile identity");
            ensure!(roots.len() < MAX_PROFILES, "Backup exceeds 256 profiles");
            let manifest = format!("{directory}/manifest.json");
            ensure!(
                files.contains_key(&manifest),
                "Backup profile directory is missing its manifest"
            );
            roots.push(manifest);
        }
        ensure!(!roots.is_empty(), "Backup contains no profile manifests");
        roots.sort();
        let mut migrations = BTreeMap::new();
        for manifest in &roots {
            let raw: Value = serde_json::from_slice(&files[manifest])
                .context("Invalid backup profile manifest")?;
            if raw["Version"] == "1.0" {
                migrations.insert(
                    manifest.clone(),
                    v1::migrate(&mut files, &directories, manifest)?,
                );
            }
        }
        ensure!(
            files.len() <= MAX_ENTRIES,
            "Migrated backup contains too many entries"
        );
        ensure!(
            files.values().all(|bytes| bytes.len() <= MAX_FILE as usize),
            "Migrated backup file exceeds 32 MiB"
        );
        ensure!(
            files.values().map(Vec::len).sum::<usize>() <= MAX_TOTAL,
            "Migrated backup exceeds 512 MiB expanded limit"
        );
        let files = Arc::new(files);
        let registry: Option<Value> = files
            .get("Resources/manifest.json")
            .map(|bytes| serde_json::from_slice(bytes).context("Invalid backup resource registry"))
            .transpose()?;
        if let Some(registry) = &registry {
            let resources = registry["resources"]
                .as_object()
                .context("Backup resource registry must contain an object")?;
            for (id, item) in resources {
                resource_path(id, item, &files)?;
            }
        }
        let mut bundles = Vec::new();
        let mut overlay_bytes = 0usize;
        for manifest in roots {
            let root = manifest.trim_end_matches("manifest.json");
            let raw: Value = serde_json::from_slice(&files[&manifest])
                .context("Invalid backup profile manifest")?;
            ensure!(
                matches!(raw["Version"].as_str(), Some("2.0" | "3.0")),
                "Unsupported backup profile version"
            );
            let mut selected: HashSet<String> = files
                .keys()
                .filter(|name| name.starts_with(root))
                .cloned()
                .collect();
            ensure!(
                selected.iter().map(|name| files[name].len()).sum::<usize>() <= MAX_PROFILE,
                "Backup profile exceeds 128 MiB expanded limit"
            );
            let mut preliminary = profile::parse_selected_bundle(
                files.clone(),
                &manifest,
                Some(Arc::new(selected.clone())),
            )?;
            if let Some(warnings) = migrations.get(&manifest) {
                preliminary.warnings.extend(warnings.iter().cloned());
            }
            let mut resources = BTreeSet::new();
            for page in &preliminary.pages {
                visit_page_actions(&page.page_raw, &mut |action| {
                    if let Some(value) = action.get("Resources").filter(|v| !v.is_null()) {
                        let bindings = value
                            .as_object()
                            .context("Action Resources must be an object")?;
                        for token in bindings.values() {
                            resources.insert(
                                token
                                    .as_str()
                                    .context("Resource reference must be text")?
                                    .to_owned(),
                            );
                        }
                    }
                    if action["UUID"] == "com.elgato.streamdeck.profile.openchild" {
                        let target = action["Settings"]["ProfileUUID"]
                            .as_str()
                            .context("Folder action has no target")?;
                        ensure!(
                            preliminary.page(target).is_some(),
                            "Folder action references a missing page"
                        );
                    }
                    Ok(())
                })?;
            }
            let mut standalone_registry = None;
            if !resources.is_empty() {
                let registry = registry
                    .as_ref()
                    .context("Referenced backup resource registry missing")?;
                selected.insert("Resources/manifest.json".into());
                let mut filtered_registry = registry.clone();
                filtered_registry["resources"]
                    .as_object_mut()
                    .unwrap()
                    .retain(|id, _| resources.contains(id));
                let encoded = serde_json::to_vec(&filtered_registry)?;
                overlay_bytes = overlay_bytes
                    .checked_add(encoded.len())
                    .context("Backup metadata size overflow")?;
                ensure!(
                    overlay_bytes <= MAX_TOTAL,
                    "Backup standalone metadata exceeds 512 MiB"
                );
                standalone_registry = Some(encoded);
                for id in resources {
                    let item = registry["resources"]
                        .get(&id)
                        .context("Referenced backup resource is missing")?;
                    selected.insert(resource_path(&id, item, &files)?);
                }
            }
            let total = selected.iter().try_fold(0usize, |sum, name| {
                sum.checked_add(files[name].len())
                    .context("Profile size overflow")
            })?;
            ensure!(
                total <= MAX_PROFILE,
                "Backup profile exceeds 128 MiB expanded limit"
            );
            preliminary.select_backup_files(selected, standalone_registry);
            bundles.push(preliminary);
        }
        Ok(Self {
            source_sha256,
            legacy: !has_profiles,
            files,
            bundles,
        })
    }

    pub fn bundles(&self) -> &[ProfileBundle] {
        &self.bundles
    }

    /// Archive files, without synthesized standalone metadata. Version 1 manifests
    /// are normalized, with their original bytes retained under Deckforge/LegacyV1.
    pub fn files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files
            .iter()
            .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
    }

    /// Settings, raw manifests and resource names are deliberately excluded.
    pub fn inspect(&self, installed_actions: Option<&HashSet<String>>) -> Value {
        let mut all_missing = BTreeSet::new();
        let profiles: Vec<_> = self.bundles().iter().map(|bundle| {
            let mut counts = BTreeMap::<String, usize>::new();
            let mut required_plugins = BTreeSet::new();
            for page in &bundle.pages {
                // The same walk was validated by load; no failure is possible here.
                let _ = visit_page_actions(&page.page_raw, &mut |action| {
                    if let Some(plugin) = action["Plugin"]["UUID"].as_str() { required_plugins.insert(plugin.to_owned()); }
                    if let Some(uuid) = action["UUID"].as_str() { *counts.entry(uuid.into()).or_default() += 1; }
                    Ok(())
                });
            }
            let missing: Vec<_> = counts.keys().filter(|uuid| installed_actions.is_some_and(|installed| !installed.contains(*uuid))).cloned().collect();
            all_missing.extend(missing.iter().cloned());
            json!({"id":bundle.uuid,"name":bundle.name,"model":bundle.raw["Device"]["Model"].as_str(),
                "device":bundle.raw["Device"]["UUID"].as_str(),"version":bundle.raw["Version"].as_str(),
                "pages":bundle.pages.len(),"warning_count":bundle.warnings.len()+bundle.pages.iter().map(|page|page.warnings.len()).sum::<usize>(),"actions":counts.values().sum::<usize>(),"action_uuids":counts.keys().collect::<Vec<_>>(),"required_plugin_uuids":required_plugins,
                "unavailable_action_uuids":if installed_actions.is_some() {json!(missing)} else {Value::Null}})
        }).collect();
        json!({"sha256":self.source_sha256,"layout":if self.legacy {"legacy"} else {"modern"},
            "profiles":profiles,"plugin_availability":if installed_actions.is_some() {"checked"} else {"not_checked"},
            "unavailable_action_uuids":if installed_actions.is_some() {json!(all_missing)} else {Value::Null},"files":self.files().count(),
            "expanded_bytes":self.files().map(|(_,bytes)|bytes.len()).sum::<usize>()})
    }
}

fn hash(file: &mut File) -> Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 65536];
    let mut size = 0usize;
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        size += count;
        ensure!(size <= MAX_TOTAL, "Backup exceeds 512 MiB compressed limit");
        digest.update(&buffer[..count]);
    }
    file.seek(SeekFrom::Start(0))?;
    Ok(format!("{:x}", digest.finalize()))
}

fn resource_path(id: &str, item: &Value, files: &BTreeMap<String, Vec<u8>>) -> Result<String> {
    profile::safe_path(id)?;
    ensure!(!id.contains('/'), "Resource ID must be one component");
    let file = item["file"]
        .as_str()
        .context("Resource registry file mapping missing")?;
    profile::safe_path(file)?;
    let path = if file.starts_with("Resources/") {
        file.to_owned()
    } else {
        format!("Resources/{file}")
    };
    ensure!(
        path != "Resources/manifest.json",
        "Resource cannot reference registry"
    );
    ensure!(
        files.contains_key(&path),
        "Resource registry references a missing file"
    );
    Ok(path)
}

fn visit_page_actions(page: &Value, visitor: &mut impl FnMut(&Value) -> Result<()>) -> Result<()> {
    if let Some(controllers) = page["Controllers"].as_array() {
        for controller in controllers {
            visit_actions(&controller["Actions"], visitor)?;
        }
    } else if let Some(actions) = page.get("Actions") {
        visit_actions(actions, visitor)?;
    }
    Ok(())
}

// Only schema-owned action trees are traversed. Arbitrary plugin settings may
// contain a field named UUID or Resources and must remain opaque.
fn visit_actions(value: &Value, visitor: &mut impl FnMut(&Value) -> Result<()>) -> Result<()> {
    match value {
        Value::Array(values) => {
            for value in values {
                visit_actions(value, visitor)?;
            }
        }
        Value::Object(fields) => {
            if fields.get("UUID").is_some_and(Value::is_string) {
                visitor(value)?;
                if let Some(children) = fields.get("Actions") {
                    visit_actions(children, visitor)?;
                }
            } else if fields.contains_key("Controllers") || fields.contains_key("Actions") {
                for key in ["Controllers", "Actions"] {
                    if let Some(children) = fields.get(key) {
                        visit_actions(children, visitor)?;
                    }
                }
            } else {
                for child in fields.values() {
                    visit_actions(child, visitor)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    const ID: &str = "11111111-1111-4111-8111-111111111111";
    const PAGE: &str = "22222222-2222-4222-8222-222222222222";

    // These are generated native-layout fixtures, not vendor-produced backups.
    fn fixture(modern: bool) -> BTreeMap<String, Vec<u8>> {
        let root = format!("{}{ID}.sdProfile/", if modern { "Profiles/" } else { "" });
        BTreeMap::from([
            (format!("{root}manifest.json"), serde_json::to_vec(&json!({"Name":"Library profile","Version":"2.0",
                "Device":{"Model":"20GBD9901","UUID":"device-one"},"Unknown":{"keep":true},
                "Pages":{"Current":PAGE,"Default":PAGE,"Pages":[PAGE]}})).unwrap()),
            (format!("{root}Profiles/{PAGE}/manifest.json"), serde_json::to_vec(&json!({"Controllers":[{"Type":"Keypad","Actions":{"0,0":{
                "UUID":"example.container","Plugin":{"UUID":"example.plugin"},"Settings":{"secret":"do-not-print","UUID":"not-an-action"},
                "Actions":[{"UUID":"example.child","Resources":{"file":"audio"},"Settings":{"token":"secret-token"}}],
                "States":[{"Image":"icon.bin"}]}}}]})).unwrap()),
            (format!("{root}Profiles/{PAGE}/icon.bin"), vec![1,2,3,4]),
            (format!("{root}unknown.dat"), b"opaque-profile-data".to_vec()),
            ("Resources/manifest.json".into(), br#"{"resources":{"audio":{"file":"audio/original.wav","other":"preserved"},"unused":{"file":"unused.bin"}},"unknown":42}"#.to_vec()),
            ("Resources/audio/original.wav".into(), b"exact-media-bytes".to_vec()),
            ("Resources/unused.bin".into(), b"unused-resource".to_vec()),
            ("unknown-global.bin".into(), b"global-unknown".to_vec()),
        ])
    }
    fn write_zip(path: &Path, files: &BTreeMap<String, Vec<u8>>) {
        let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in files {
            writer
                .start_file(
                    name,
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Deflated),
                )
                .unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    fn read(files: &BTreeMap<String, Vec<u8>>) -> Result<Backup> {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("generated.streamDeckProfilesBackup");
        write_zip(&path, files);
        Backup::load(&path)
    }

    fn legacy_v1(modern: bool) -> BTreeMap<String, Vec<u8>> {
        let root = format!("{}{ID}.sdProfile/", if modern { "Profiles/" } else { "" });
        let child = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
        let orphan = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
        let raw = json!({"Version":"1.0","Name":"Old library","DeviceModel":"20GBD9901",
        "DeviceUUID":"legacy-device","AppIdentifier":"C:\\old.exe","ReadOnly":true,
        "InstalledByPluginUUID":"example.plugin","PreconfiguredName":"Original","Unknown":{"preserve":17},
        "Actions":{
            "0,0":{"UUID":"com.elgato.streamdeck.page.next","Settings":{"ProfileUUID":PAGE}},
            "1,0":{"UUID":"com.elgato.streamdeck.profile.openchild","Settings":{"ProfileUUID":child}},
            "2,0":{"UUID":"example.action","Settings":{"UUID":"opaque","Actions":{"FSize":19},"ProfileUUID":ID},
                "States":[{"Title":"Legacy title","Image":"root.bin","FFamily":"Liberation Serif","FStyle":"Bold",
                    "FSize":9,"FUnderline":"on","TitleShow":"show","TitleAlignment":"top","TitleColor":"#ffeecc"}]}
        }});
        BTreeMap::from([
            (format!("{root}manifest.json"), serde_json::to_vec_pretty(&raw).unwrap()),
            (format!("{root}root.bin"), b"root-image".to_vec()),
            (format!("{root}Profiles/{PAGE}.sdProfile/manifest.json"), serde_json::to_vec(&json!({"Actions":{
                "0,0":{"UUID":"com.elgato.streamdeck.page.next","Settings":{"ProfileUUID":ID}},
                "1,0":{"UUID":"example.container","Actions":[{"UUID":"example.child","States":[{"FSize":10,"TitleShow":"hide"}]}]}
            }})).unwrap()),
            (format!("{root}Profiles/{}.sdProfile/manifest.json",child.to_uppercase()),
                br#"{"UUID":"ignored-manifest-id","Actions":{"0,0":{"UUID":"example.action","States":[{"Image":"child.bin"}]}}}"#.to_vec()),
            (format!("{root}Profiles/{}.sdProfile/child.bin",child.to_uppercase()), b"child-image".to_vec()),
            (format!("{root}Profiles/{orphan}.sdProfile/manifest.json"), br#"{"Actions":{},"unknown":"orphan-retained"}"#.to_vec()),
        ])
    }

    #[test]
    fn v1_backup_migrates_linked_pages_fonts_and_metadata_without_losing_originals() {
        for modern in [false, true] {
            let files = legacy_v1(modern);
            let backup = read(&files).unwrap();
            let bundle = &backup.bundles()[0];
            assert_eq!(bundle.raw["Version"], "2.0");
            assert_eq!(
                bundle.raw["Device"],
                json!({"Model":"20GBD9901","UUID":"legacy-device"})
            );
            for key in [
                "AppIdentifier",
                "ReadOnly",
                "InstalledByPluginUUID",
                "PreconfiguredName",
                "Unknown",
            ] {
                let original: Value =
                    serde_json::from_slice(&files[&bundle.manifest_path()]).unwrap();
                assert_eq!(bundle.raw[key], original[key]);
            }
            assert_eq!(bundle.pages.len(), 5);
            assert_eq!(
                bundle.page_order,
                [bundle.current_page.clone(), PAGE.into()]
            );
            assert!(bundle.page(&bundle.default_page).unwrap().slots.is_empty());
            assert!(!bundle.page_order.contains(&bundle.default_page));
            let first = bundle.page(&bundle.current_page).unwrap();
            let action = &first.page_raw["Actions"]["2,0"];
            assert_eq!(action["Settings"]["ProfileUUID"], ID);
            assert_eq!(action["Settings"]["Actions"], json!({"FSize":19}));
            assert_eq!(action["States"][0]["FontSize"], 12);
            assert_eq!(action["States"][0]["FontFamily"], "Liberation Serif");
            assert_eq!(action["States"][0]["FontUnderline"], true);
            assert_eq!(
                bundle.page(PAGE).unwrap().page_raw["Actions"]["1,0"]["Actions"][0]["States"][0]["FontSize"],
                13
            );
            assert_eq!(
                bundle.asset(&bundle.current_page, "root.bin").unwrap(),
                b"root-image"
            );
            assert_eq!(
                bundle
                    .asset("aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa", "child.bin")
                    .unwrap(),
                b"child-image"
            );
            assert!(bundle.warnings.iter().any(|s| s.contains("1 orphaned")));
            let root = bundle.manifest_path();
            let root = root.trim_end_matches("manifest.json");
            let output: BTreeMap<String, Vec<u8>> = bundle
                .files()
                .map(|(p, b)| (p.into(), b.to_vec()))
                .collect();
            for (path, bytes) in &files {
                if path.ends_with("manifest.json") {
                    assert_eq!(
                        output[&format!(
                            "{root}Deckforge/LegacyV1/{}",
                            path.strip_prefix(root).unwrap()
                        )],
                        *bytes
                    );
                } else {
                    assert_eq!(output[path], *bytes);
                }
            }
            assert_eq!(
                read(&files).unwrap().bundles()[0].current_page,
                bundle.current_page
            );
            let roundtrip = read(&output).unwrap();
            assert_eq!(roundtrip.bundles()[0].current_page, bundle.current_page);
            assert_eq!(roundtrip.bundles()[0].files().count(), output.len());
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("converted.streamDeckProfile");
            write_zip(&path, &output);
            let standalone = profile::load_bundle(&path).unwrap();
            assert_eq!(standalone.page_order, bundle.page_order);
            assert_eq!(standalone.pages.len(), 5);
        }
    }

    #[test]
    fn v1_backup_migrates_aliases_and_sequences_but_keeps_plugin_settings_opaque() {
        let mut files = legacy_v1(true);
        let manifest = format!("Profiles/{ID}.sdProfile/manifest.json");
        let mut raw: Value = serde_json::from_slice(&files[&manifest]).unwrap();
        raw["Actions"]["3,0"] = json!({"UUID":"com.elgato.streamdeck.multiactions.routine2",
            "Settings":{"opaque":31,"Routine":[{"UUID":"com.elgato.streamdeck.obs.scene",
                "Plugin":{"UUID":"stale.plugin"},"Settings":{"UUID":"com.elgato.streamdeck.obs.scene","scene":"Private scene"},
                "States":[{"FFamily":"Liberation Sans","FSize":18,"TitleShow":"show"}]}],
                "RoutineAlt":[{"UUID":"example.action","Settings":{"Routine":[{"UUID":"opaque","FSize":1000}]}}]}});
        files.insert(manifest.clone(), serde_json::to_vec(&raw).unwrap());
        let backup = read(&files).unwrap();
        let bundle = &backup.bundles()[0];
        let routine = &bundle.page(&bundle.current_page).unwrap().page_raw["Actions"]["3,0"];
        assert_eq!(routine["Settings"], json!({"opaque":31}));
        let child = &routine["Actions"][0]["Actions"][0];
        assert_eq!(child["UUID"], "com.elgato.obsstudio.scene");
        assert!(child.get("Plugin").is_none());
        assert_eq!(child["Settings"]["UUID"], "com.elgato.streamdeck.obs.scene");
        assert_eq!(child["States"][0]["FontSize"], 24);
        assert_eq!(
            routine["Actions"][1]["Actions"][0]["Settings"]["Routine"][0]["FSize"],
            1000
        );
        assert!(!backup.inspect(None).to_string().contains("Private scene"));
        assert!(bundle.files().any(|(name, bytes)| {
            name.ends_with("Deckforge/LegacyV1/manifest.json") && bytes == files[&manifest]
        }));
    }

    #[test]
    fn v1_backup_refuses_ambiguous_links_missing_folders_and_preservation_collisions() {
        let original = legacy_v1(true);
        let root = format!("Profiles/{ID}.sdProfile/");
        let manifest = format!("{root}manifest.json");
        for (pointer, value) in [
            ("/Actions/1,0/Settings/ProfileUUID", json!("missing")),
            ("/Actions/2,0/States/0/FSize", json!(100)),
            ("/Actions/2,0/States/0/FontSize", json!(30)),
            (
                "/Actions/2,0",
                json!({"UUID":"com.elgato.streamdeck.page.next","Settings":{"ProfileUUID":ID}}),
            ),
        ] {
            let mut files = original.clone();
            let mut raw: Value = serde_json::from_slice(&files[&manifest]).unwrap();
            let parts: Vec<_> = pointer.split('/').skip(1).collect();
            let mut field = &mut raw;
            for key in &parts[..parts.len() - 1] {
                field = if field.is_array() {
                    &mut field[key.parse::<usize>().unwrap()]
                } else {
                    &mut field[*key]
                };
            }
            field[parts[parts.len() - 1]] = value;
            files.insert(manifest.clone(), serde_json::to_vec(&raw).unwrap());
            assert!(read(&files).is_err(), "{pointer}");
        }
        for path in [
            "Deckforge",
            "Deckforge/LegacyV1",
            "Deckforge/legacyv1/original.bin",
        ] {
            let mut files = original.clone();
            files.insert(format!("{root}{path}"), vec![1]);
            assert!(read(&files).is_err(), "{path}");
        }
    }

    #[test]
    fn page_and_controller_metadata_are_not_actions_or_resource_bindings() {
        let mut files = fixture(true);
        let path = format!("Profiles/{ID}.sdProfile/Profiles/{PAGE}/manifest.json");
        let mut value: Value = serde_json::from_slice(&files[&path]).unwrap();
        value["UUID"] = json!("page-identity");
        value["Metadata"] = json!({"UUID":"opaque","Resources":{"unused":"not-a-resource"}});
        value["Controllers"][0]["UUID"] = json!("controller-identity");
        files.insert(path, serde_json::to_vec(&value).unwrap());
        let backup = read(&files).unwrap();
        assert_eq!(backup.inspect(None)["profiles"][0]["actions"], 2);
    }

    #[test]
    fn modern_and_legacy_preserve_bytes_share_storage_and_hide_settings() {
        for modern in [true, false] {
            let files = fixture(modern);
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("generated.streamDeckProfilesBackup");
            write_zip(&path, &files);
            let backup = Backup::load(&path).unwrap();
            assert_eq!(
                backup.source_sha256,
                format!("{:x}", Sha256::digest(std::fs::read(&path).unwrap()))
            );
            assert_eq!(backup.legacy, !modern);
            assert_eq!(
                backup.files().collect::<BTreeMap<_, _>>(),
                files
                    .iter()
                    .map(|(k, v)| (k.as_str(), v.as_slice()))
                    .collect()
            );
            let bundle = &backup.bundles()[0];
            assert_eq!(bundle.uuid, ID);
            assert_eq!(bundle.raw["Unknown"]["keep"], true);
            assert_eq!(bundle.asset(PAGE, "icon.bin").unwrap(), vec![1, 2, 3, 4]);
            assert_eq!(bundle.resource("audio").unwrap().1, b"exact-media-bytes");
            assert!(
                bundle
                    .files()
                    .any(|(name, _)| name.ends_with("unknown.dat"))
            );
            assert!(
                !bundle
                    .files()
                    .any(|(name, _)| name == "Resources/unused.bin")
            );
            assert!(!bundle.files().any(|(name, _)| name == "unknown-global.bin"));
            let summary = backup.inspect(None);
            assert_eq!(summary["plugin_availability"], "not_checked");
            assert!(summary["unavailable_action_uuids"].is_null());
            assert_eq!(summary["profiles"][0]["actions"], 2);
            assert_eq!(
                summary["profiles"][0]["required_plugin_uuids"],
                json!(["example.plugin"])
            );
            let text = summary.to_string();
            for secret in [
                "do-not-print",
                "secret-token",
                "not-an-action",
                "original.wav",
            ] {
                assert!(!text.contains(secret));
            }
            let inventory = HashSet::from(["example.container".into()]);
            assert_eq!(
                backup.inspect(Some(&inventory))["unavailable_action_uuids"],
                json!(["example.child"])
            );
            // Standalone serialization remains compatible with prepare_bundle.
            let temp = tempfile::tempdir().unwrap();
            let standalone = temp.path().join("profile.streamDeckProfile");
            write_zip(
                &standalone,
                &bundle
                    .files()
                    .map(|(k, v)| (k.to_owned(), v.to_vec()))
                    .collect(),
            );
            let roundtrip = profile::load_bundle(&standalone).unwrap();
            assert_eq!(roundtrip.raw, bundle.raw);
            assert_eq!(roundtrip.resource("audio").unwrap().1, b"exact-media-bytes");
        }
    }

    #[test]
    fn generated_backup_of_official_profile_fixtures_keeps_every_original_asset() {
        let mut files = BTreeMap::new();
        let mut originals = Vec::new();
        for (index, name) in ["sdp", "sd-mini"].iter().enumerate() {
            let bundle = profile::load_bundle(&Path::new(env!("CARGO_MANIFEST_DIR")).join(
                format!("tests/fixtures/official-profiles/{name}.streamDeckProfile"),
            ))
            .unwrap();
            let id = uuid::Uuid::from_u128(index as u128 + 1).to_string();
            let manifest = bundle.manifest_path();
            let prefix = manifest.trim_end_matches("manifest.json");
            for (path, bytes) in bundle.files() {
                let relative = path.strip_prefix(prefix).unwrap();
                files.insert(
                    format!("Profiles/{id}.sdProfile/{relative}"),
                    bytes.to_vec(),
                );
            }
            originals.push(bundle);
        }
        let backup = read(&files).unwrap();
        assert_eq!(backup.bundles.len(), 2);
        for (bundle, original) in backup.bundles.iter().zip(originals) {
            assert_eq!(bundle.name, original.name);
            assert_eq!(bundle.pages.len(), original.pages.len());
            let root = bundle.manifest_path();
            let root = root.trim_end_matches("manifest.json");
            let original_root = original.manifest_path();
            let original_root = original_root.trim_end_matches("manifest.json");
            let actual: BTreeMap<_, _> = bundle
                .files()
                .filter_map(|(path, bytes)| {
                    path.strip_prefix(root).map(|relative| (relative, bytes))
                })
                .collect();
            let expected: BTreeMap<_, _> = original
                .files()
                .map(|(path, bytes)| (path.strip_prefix(original_root).unwrap(), bytes))
                .collect();
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn independent_resource_registries_roundtrip_without_foreign_references() {
        let mut files = fixture(true);
        let second = "33333333-3333-4333-8333-333333333333";
        let copies: Vec<_> = files
            .iter()
            .filter(|(name, _)| name.starts_with("Profiles/"))
            .map(|(name, bytes)| (name.replace(ID, second), bytes.clone()))
            .collect();
        files.extend(copies);
        let page = format!("Profiles/{second}.sdProfile/Profiles/{PAGE}/manifest.json");
        let mut raw: Value = serde_json::from_slice(&files[&page]).unwrap();
        raw["Controllers"][0]["Actions"]["0,0"]["Actions"][0]["Resources"]["file"] =
            json!("unused");
        files.insert(page, serde_json::to_vec(&raw).unwrap());
        let backup = read(&files).unwrap();
        for bundle in backup.bundles() {
            let isolated: BTreeMap<_, _> = bundle
                .files()
                .map(|(name, bytes)| (name.to_owned(), bytes.to_vec()))
                .collect();
            let registry: Value =
                serde_json::from_slice(&isolated["Resources/manifest.json"]).unwrap();
            assert_eq!(registry["unknown"], 42);
            assert_eq!(registry["resources"].as_object().unwrap().len(), 1);
            let expected = if bundle.uuid == ID { "audio" } else { "unused" };
            assert!(registry["resources"].get(expected).is_some());
            assert!(bundle.resource(expected).is_ok());
            assert!(
                bundle
                    .resource(if expected == "audio" {
                        "unused"
                    } else {
                        "audio"
                    })
                    .is_err()
            );
            // Same native-layout reader validates the serialized standalone tree,
            // including every registry entry, so no hidden dangling entries remain.
            assert_eq!(read(&isolated).unwrap().bundles().len(), 1);
        }
        assert_eq!(
            backup
                .files()
                .find(|(name, _)| *name == "Resources/manifest.json")
                .unwrap()
                .1,
            files["Resources/manifest.json"]
        );
    }

    #[test]
    fn dangling_page_folder_and_resource_references_are_rejected() {
        let original = fixture(true);
        let manifest = format!("Profiles/{ID}.sdProfile/manifest.json");
        let page = format!("Profiles/{ID}.sdProfile/Profiles/{PAGE}/manifest.json");
        let mut files = original.clone();
        let mut value: Value = serde_json::from_slice(&files[&manifest]).unwrap();
        value["Pages"]["Current"] = json!("missing");
        files.insert(manifest, serde_json::to_vec(&value).unwrap());
        assert!(read(&files).unwrap_err().to_string().contains("missing"));
        let mut files = original.clone();
        let mut value: Value = serde_json::from_slice(&files[&page]).unwrap();
        value["Controllers"][0]["Actions"]["0,0"]["UUID"] =
            json!("com.elgato.streamdeck.profile.openchild");
        value["Controllers"][0]["Actions"]["0,0"]["Settings"]["ProfileUUID"] = json!("missing");
        files.insert(page, serde_json::to_vec(&value).unwrap());
        assert!(
            read(&files)
                .unwrap_err()
                .to_string()
                .contains("missing page")
        );
        for missing in [
            "Resources/manifest.json",
            "Resources/audio/original.wav",
            "Resources/unused.bin",
        ] {
            let mut files = original.clone();
            files.remove(missing);
            assert!(read(&files).is_err(), "{missing}");
        }
        for relative in [
            "../outside",
            "/etc/passwd",
            "C:\\secret",
            "Resources/manifest.json",
        ] {
            let mut files = original.clone();
            files.insert(
                "Resources/manifest.json".into(),
                serde_json::to_vec(&json!({"resources":{"audio":{"file":relative}}})).unwrap(),
            );
            assert!(read(&files).is_err(), "{relative}");
        }
    }

    #[test]
    fn rejects_unsupported_versions_ids_mixed_roots_and_case_collisions() {
        let original = fixture(true);
        let manifest = format!("Profiles/{ID}.sdProfile/manifest.json");
        for version in ["4.0", "", "2"] {
            let mut files = original.clone();
            let mut value: Value = serde_json::from_slice(&files[&manifest]).unwrap();
            value["Version"] = json!(version);
            files.insert(manifest.clone(), serde_json::to_vec(&value).unwrap());
            assert!(read(&files).unwrap_err().to_string().contains("version"));
        }
        for id in ["not-a-uuid", "00000000-0000-0000-0000-000000000000"] {
            let files = original
                .iter()
                .map(|(path, bytes)| (path.replace(ID, id), bytes.clone()))
                .collect();
            assert!(read(&files).is_err());
        }
        let mut files = original.clone();
        files.insert(
            format!("{ID}.sdProfile/manifest.json"),
            files[&manifest].clone(),
        );
        assert!(read(&files).unwrap_err().to_string().contains("mixes"));
        let mut files = original.clone();
        files.insert("UNKNOWN-global.bin".into(), vec![0]);
        assert!(
            read(&files)
                .unwrap_err()
                .to_string()
                .contains("case-colliding")
        );
        for path in [
            "Profiles/33333333-3333-4333-8333-333333333333.sdProfile/orphan.bin",
            "33333333-3333-4333-8333-333333333333.sdProfile/orphan.bin",
            "Profiles/33333333-3333-4333-8333-333333333333.sdprofile/manifest.json",
        ] {
            let mut files = original.clone();
            files.insert(path.into(), vec![0]);
            assert!(read(&files).is_err(), "{path}");
        }
        let mut files = original;
        files.insert("Resources".into(), vec![0]);
        assert!(
            read(&files)
                .unwrap_err()
                .to_string()
                .contains("both file and directory")
        );
    }

    #[test]
    fn zip_traversal_symlinks_and_duplicate_central_names_are_rejected() {
        for path in [
            "../outside",
            "/absolute",
            "C:/drive",
            "back\\slash",
            "a//b",
            "a/./b",
        ] {
            let mut files = fixture(true);
            files.insert(path.into(), vec![0]);
            assert!(read(&files).is_err(), "{path}");
        }
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("bad.zip");
        let mut writer = zip::ZipWriter::new(File::create(&path).unwrap());
        writer
            .add_symlink("link", "/outside", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.finish().unwrap();
        assert!(
            Backup::load(&path)
                .unwrap_err()
                .to_string()
                .contains("symlink")
        );
        write_zip(
            &path,
            &BTreeMap::from([("aa".into(), vec![0]), ("bb".into(), vec![1])]),
        );
        let mut bytes = std::fs::read(&path).unwrap();
        for i in 0..bytes.len() - 1 {
            if bytes[i..i + 2] == *b"bb" {
                bytes[i..i + 2].copy_from_slice(b"aa");
            }
        }
        std::fs::write(&path, bytes).unwrap();
        assert!(
            Backup::load(&path)
                .unwrap_err()
                .to_string()
                .contains("Duplicate ZIP")
        );
    }

    #[test]
    fn profile_count_and_file_size_limits_are_enforced() {
        let mut files = BTreeMap::new();
        let original = fixture(true);
        let manifest = &original[&format!("Profiles/{ID}.sdProfile/manifest.json")];
        for index in 1..=MAX_PROFILES + 1 {
            files.insert(
                format!(
                    "Profiles/{}.sdProfile/manifest.json",
                    uuid::Uuid::from_u128(index as u128)
                ),
                manifest.clone(),
            );
        }
        assert!(read(&files).unwrap_err().to_string().contains("256"));
        let mut files = fixture(true);
        for index in 0..4 {
            files.insert(
                format!("Profiles/{ID}.sdProfile/asset{index}.bin"),
                vec![0; MAX_FILE as usize],
            );
        }
        assert!(read(&files).unwrap_err().to_string().contains("128 MiB"));
        let mut files = fixture(true);
        files.insert("too-large.bin".into(), vec![0; MAX_FILE as usize + 1]);
        assert!(read(&files).unwrap_err().to_string().contains("32 MiB"));
    }
}
