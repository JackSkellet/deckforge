//! Version 1 backup adaptation, based on the supplied 7.6 reader. Original
//! manifests stay in the bundle; unknown action settings are never traversed.
use super::*;

const NEXT: &str = "com.elgato.streamdeck.page.next";
const FOLDER: &str = "com.elgato.streamdeck.profile.openchild";

pub(super) fn migrate(
    files: &mut BTreeMap<String, Vec<u8>>,
    directories: &HashSet<String>,
    manifest: &str,
) -> Result<Vec<String>> {
    let root = manifest.trim_end_matches("manifest.json");
    ensure!(
        files
            .iter()
            .filter(|(path, _)| path.starts_with(root))
            .map(|(_, bytes)| bytes.len())
            .sum::<usize>()
            <= MAX_PROFILE,
        "Backup profile exceeds 128 MiB expanded limit"
    );
    let mut umbrella: Value = serde_json::from_slice(&files[manifest])?;
    ensure!(
        umbrella["Actions"].is_object(),
        "Backup version 1.0 requires root Actions"
    );
    ensure!(
        umbrella.get("Controllers").is_none() && umbrella.get("Pages").is_none(),
        "Backup version 1.0 mixes legacy and modern page schemas"
    );
    ensure!(
        umbrella["DeviceModel"]
            .as_str()
            .is_some_and(|s| !s.is_empty()),
        "Backup version 1.0 requires DeviceModel"
    );
    ensure!(
        umbrella.get("DeviceUUID").is_none_or(Value::is_string),
        "Backup version 1.0 DeviceUUID must be text"
    );
    ensure!(
        umbrella.get("Device").is_none(),
        "Backup version 1.0 contains conflicting Device metadata"
    );
    let archive = format!("{root}Deckforge/LegacyV1/");
    let mut occupied = Occupied::new(files, directories);
    ensure!(
        !occupied
            .directories
            .contains(&archive.trim_end_matches('/').to_lowercase()),
        "Backup version 1.0 preservation directory already exists"
    );
    let prefix = format!("{root}Profiles/");
    let mut pages = BTreeMap::new();
    for path in files.keys() {
        let Some(directory) = path
            .strip_prefix(&prefix)
            .and_then(|p| p.strip_suffix("/manifest.json"))
            .filter(|p| !p.contains('/'))
        else {
            continue;
        };
        let id = directory
            .strip_suffix(".sdProfile")
            .context("Backup version 1.0 page requires a .sdProfile directory")?;
        let id = uuid::Uuid::parse_str(id).context("Backup version 1.0 page UUID is invalid")?;
        ensure!(
            !id.is_nil(),
            "Backup version 1.0 page UUID must not be zero"
        );
        ensure!(
            pages.insert(id.to_string(), path.clone()).is_none(),
            "Backup version 1.0 has duplicate page identities"
        );
    }
    // Do not silently discard a malformed legacy folder as the native importer does.
    for directory in directories {
        if directory
            .strip_prefix(&prefix)
            .is_some_and(|p| !p.contains('/') && p.ends_with(".sdProfile"))
        {
            ensure!(
                files.contains_key(&format!("{directory}/manifest.json")),
                "Backup version 1.0 page is missing its manifest"
            );
        }
    }
    let root_id = root
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap()
        .trim_end_matches(".sdProfile");
    let first = generated_id(root_id, "first", &pages);
    let first_manifest = format!("{prefix}{first}/manifest.json");
    pages.insert(first.clone(), first_manifest.clone());
    let pins = generated_id(root_id, "pins", &pages);
    let mut values = BTreeMap::new();
    for (id, path) in &pages {
        let mut raw: Value =
            serde_json::from_slice(&files[if id == &first { manifest } else { path }])?;
        ensure!(
            raw["Actions"].is_object() && raw.get("Controllers").is_none(),
            "Backup version 1.0 page requires legacy Actions"
        );
        adapt_actions(&mut raw["Actions"])?;
        values.insert(id.clone(), raw);
    }
    let mut warnings = vec![
        "Migrated backup version 1.0; original manifests retained in Deckforge/LegacyV1".into(),
    ];
    let mut order = Vec::new();
    let mut current = first.clone();
    while let Some(page) = values.get(&current) {
        if order.contains(&current) {
            break;
        }
        order.push(current.clone());
        let mut targets = BTreeSet::new();
        // The native order walker examines page actions, not multi-action children.
        for action in page["Actions"].as_object().unwrap().values() {
            if action["UUID"] == NEXT {
                let target = action["Settings"]["ProfileUUID"]
                    .as_str()
                    .context("Backup version 1.0 Next page has no target")?;
                targets.insert(profile::canonical_page_id(target));
            }
        }
        ensure!(
            targets.len() <= 1,
            "Backup version 1.0 has ambiguous Next page links"
        );
        let Some(target) = targets.into_iter().next() else {
            break;
        };
        // Old links back to the umbrella terminate the chain after its UUID was
        // replaced by the native importer. Deckforge's Next action wraps by order.
        if target != root_id.to_lowercase() && !values.contains_key(&target) {
            warnings
                .push("Legacy Next page link has no target; retained its original settings".into());
        }
        current = target;
    }
    let mut reachable: HashSet<String> = order.iter().cloned().collect();
    let mut pending = order.clone();
    while let Some(id) = pending.pop() {
        super::visit_page_actions(&values[&id], &mut |action| {
            if action["UUID"] == FOLDER {
                let target = action["Settings"]["ProfileUUID"]
                    .as_str()
                    .context("Backup version 1.0 folder has no target")?;
                let target = profile::canonical_page_id(target);
                ensure!(
                    values.contains_key(&target),
                    "Backup version 1.0 folder references a missing page"
                );
                if reachable.insert(target.clone()) {
                    pending.push(target);
                }
            }
            Ok(())
        })?;
    }
    if reachable.len() < values.len() {
        warnings.push(format!(
            "Preserved {} orphaned legacy pages",
            values.len() - reachable.len()
        ));
    }
    for (id, raw) in values {
        let path = &pages[&id];
        if id == first {
            occupied.insert(files, path.clone(), serde_json::to_vec(&raw)?)?;
        } else {
            preserve(files, &mut occupied, root, &archive, path)?;
            occupied.replace(files, path.clone(), serde_json::to_vec(&raw)?)?;
        }
    }
    // Native Default=zero means no pinned page. Represent that as an explicit
    // empty page so the existing host needs no special legacy navigation mode.
    occupied.insert(
        files,
        format!("{prefix}{pins}/manifest.json"),
        serde_json::to_vec(&json!({"Name":"Pinned actions","Controllers":[]}))?,
    )?;
    preserve(files, &mut occupied, root, &archive, manifest)?;
    umbrella.as_object_mut().unwrap().remove("Actions");
    umbrella["Version"] = json!("2.0");
    umbrella["Device"] = json!({"Model":umbrella["DeviceModel"],"UUID":umbrella["DeviceUUID"].as_str().unwrap_or("")});
    umbrella["Pages"] = json!({"Current":first,"Default":pins,"Pages":order});
    occupied.replace(files, manifest.into(), serde_json::to_vec(&umbrella)?)?;
    Ok(warnings)
}

fn adapt_actions(actions: &mut Value) -> Result<()> {
    // Compatibility conversions are limited to schema-owned action records.
    match actions {
        Value::Array(items) => {
            for item in items {
                adapt_actions(item)?;
            }
        }
        Value::Object(fields) if fields.get("UUID").is_some_and(Value::is_string) => {
            let uuid = fields["UUID"].as_str().unwrap().to_owned();
            if let Some(replacement) = super::v1_aliases::action_uuid(&uuid) {
                fields.insert("UUID".into(), json!(replacement));
                fields.remove("Plugin");
            }
            if matches!(
                uuid.as_str(),
                "com.elgato.streamdeck.multiactions.routine"
                    | "com.elgato.streamdeck.multiactions.routine2"
                    | "com.elgato.streamdeck.multiactions.random"
            ) && fields.get("Settings").is_some_and(|settings| {
                settings.get("Routine").is_some() || settings.get("RoutineAlt").is_some()
            }) {
                ensure!(
                    !fields.contains_key("Actions"),
                    "Legacy sequence mixes old and new action groups"
                );
                let settings = fields
                    .get_mut("Settings")
                    .unwrap()
                    .as_object_mut()
                    .context("Legacy sequence Settings must be an object")?;
                let mut groups = Vec::new();
                for key in ["Routine", "RoutineAlt"] {
                    let steps = settings.remove(key).unwrap_or_else(|| json!([]));
                    ensure!(steps.is_array(), "Legacy sequence steps must be an array");
                    groups.push(json!({"Actions":steps}));
                }
                fields.insert("Actions".into(), json!(groups));
            }
            if let Some(states) = fields.get_mut("States") {
                for state in states
                    .as_array_mut()
                    .context("Legacy action States must be an array")?
                {
                    ensure!(state.is_object(), "Legacy action state must be an object");
                    for (old, new) in [("FFamily", "FontFamily"), ("FStyle", "FontStyle")] {
                        if let Some(value) = state.get(old).cloned() {
                            ensure!(value.is_string(), "Legacy font field must be text");
                            mapped(state, new, value)?;
                        }
                    }
                    if let Some(size) = state.get("FSize") {
                        let size = size
                            .as_i64()
                            .context("Legacy font size must be an integer")?;
                        ensure!(
                            (1..=72).contains(&size),
                            "Legacy font size is outside the supported range"
                        );
                        mapped(
                            state,
                            "FontSize",
                            json!((size as f64 * 4.0 / 3.0).round() as u32),
                        )?;
                    }
                    for (old, new, on) in [
                        ("FUnderline", "FontUnderline", "on"),
                        ("TitleShow", "ShowTitle", "show"),
                    ] {
                        if let Some(value) = state.get(old) {
                            let enabled =
                                value.as_str().context("Legacy title flag must be text")? == on;
                            mapped(state, new, json!(enabled))?;
                        }
                    }
                    crate::appearance::TitleStyle::from_state(state).context(
                        "Unsupported legacy title style; original backup remains unchanged",
                    )?;
                }
            }
            if let Some(children) = fields.get_mut("Actions") {
                adapt_actions(children)?;
            }
        }
        Value::Object(fields) if fields.contains_key("Actions") => {
            adapt_actions(fields.get_mut("Actions").unwrap())?;
        }
        Value::Object(fields) => {
            for item in fields.values_mut() {
                adapt_actions(item)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn mapped(state: &mut Value, key: &str, value: Value) -> Result<()> {
    ensure!(
        state.get(key).is_none_or(|old| old == &value),
        "Conflicting legacy and modern title fields"
    );
    state[key] = value;
    Ok(())
}

fn generated_id(profile: &str, role: &str, pages: &BTreeMap<String, String>) -> String {
    // Vendor migration generates random UUIDs. Stable local UUIDv8 values let a
    // review and its later restore refer to exactly the same converted pages.
    for nonce in 0u32.. {
        let hash = Sha256::digest(format!(
            "Deckforge legacy backup\0{}\0{role}\0{nonce}",
            profile.to_lowercase()
        ));
        let mut bytes: [u8; 16] = hash[..16].try_into().unwrap();
        bytes[6] = (bytes[6] & 0x0f) | 0x80;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        let id = uuid::Uuid::from_bytes(bytes).to_string();
        if !pages.contains_key(&id) {
            return id;
        }
    }
    unreachable!("Archive entry bound leaves an available generated UUID")
}

fn preserve(
    files: &mut BTreeMap<String, Vec<u8>>,
    occupied: &mut Occupied,
    root: &str,
    archive: &str,
    manifest: &str,
) -> Result<()> {
    let bytes = files[manifest].clone();
    occupied.insert(
        files,
        format!("{archive}{}", manifest.strip_prefix(root).unwrap()),
        bytes,
    )
}

struct Occupied {
    files: HashSet<String>,
    directories: HashSet<String>,
    total: usize,
}
impl Occupied {
    fn new(files: &BTreeMap<String, Vec<u8>>, directories: &HashSet<String>) -> Self {
        Self {
            files: files.keys().map(|p| p.to_lowercase()).collect(),
            directories: directories.iter().map(|p| p.to_lowercase()).collect(),
            total: files.values().map(Vec::len).sum(),
        }
    }
    fn insert(
        &mut self,
        files: &mut BTreeMap<String, Vec<u8>>,
        path: String,
        bytes: Vec<u8>,
    ) -> Result<()> {
        profile::safe_path(&path)?;
        ensure!(
            path.len() <= 4096 && path.matches('/').count() < 32,
            "Migrated backup path exceeds limits"
        );
        let folded = path.to_lowercase();
        ensure!(
            !self.files.contains(&folded) && !self.directories.contains(&folded),
            "Backup version 1.0 generated path collides with existing data"
        );
        for (i, _) in folded.match_indices('/') {
            ensure!(
                !self.files.contains(&folded[..i]),
                "Backup version 1.0 generated path has a file ancestor"
            );
            self.directories.insert(folded[..i].into());
        }
        self.files.insert(folded);
        self.total += bytes.len();
        ensure!(
            bytes.len() <= MAX_FILE as usize,
            "Migrated backup file exceeds 32 MiB"
        );
        ensure!(
            self.total <= MAX_TOTAL && self.files.len() <= MAX_ENTRIES,
            "Migrated backup exceeds archive limits"
        );
        files.insert(path, bytes);
        Ok(())
    }
    fn replace(
        &mut self,
        files: &mut BTreeMap<String, Vec<u8>>,
        path: String,
        bytes: Vec<u8>,
    ) -> Result<()> {
        self.total = self.total - files[&path].len() + bytes.len();
        ensure!(
            bytes.len() <= MAX_FILE as usize && self.total <= MAX_TOTAL,
            "Migrated backup exceeds archive limits"
        );
        files.insert(path, bytes);
        Ok(())
    }
}
