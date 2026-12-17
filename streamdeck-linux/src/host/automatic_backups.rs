//! Managed saved-library snapshots. Work is off the host lock; retention touches
//! only receipted, hash-matching files in the private automatic-backup directory.
use super::*;
use anyhow::ensure;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Preferences {
    enabled: bool,
    interval_hours: u16,
    retain: usize,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_hours: 24,
            retain: 0,
        }
    }
}
impl Preferences {
    fn validate(&self) -> Result<()> {
        ensure!(
            [1, 6, 24, 168].contains(&self.interval_hours),
            "Choose an hourly, six-hourly, daily or weekly schedule"
        );
        ensure!(self.retain <= 100, "Keep all copies or between 1 and 100");
        Ok(())
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Policy {
    preferences: Preferences,
    build: Option<String>,
    last_attempt: Option<u64>,
    last_success: Option<u64>,
    error: Option<String>,
    retention_warning: Option<String>,
}
#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    created: bool,
    created_at: u64,
    reason: String,
    profiles: usize,
    sha256: String,
    bytes: u64,
    format_version: u32,
    path: PathBuf,
    #[serde(skip)]
    receipt: PathBuf,
    #[serde(skip)]
    modified: u128,
}
fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
fn directory(state: &Path) -> Result<PathBuf> {
    let path = state.join("profile-backups");
    fs::create_dir_all(&path)?;
    let meta = fs::symlink_metadata(&path)?;
    ensure!(
        meta.is_dir() && !meta.file_type().is_symlink(),
        "Automatic backup directory must be a real directory"
    );
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    path.canonicalize().context("Resolve backup directory")
}
fn lock(state: &Path) -> Result<(PathBuf, File)> {
    let directory = directory(state)?;
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(directory.join("automatic.lock"))?;
    ensure!(
        file.metadata()?.is_file(),
        "Backup lock must be a regular file"
    );
    file.try_lock()
        .context("An automatic backup is already running")?;
    Ok((directory, file))
}
fn read_policy(directory: &Path) -> Result<Policy> {
    let path = directory.join("policy.json");
    let file = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Policy::default()),
        Err(error) => return Err(error.into()),
    };
    ensure!(
        file.metadata()?.is_file() && file.metadata()?.len() <= 65536,
        "Invalid backup policy file"
    );
    let value: Policy = serde_json::from_reader(file)
        .context("Invalid backup policy; preserved without overwriting")?;
    value.preferences.validate()?;
    Ok(value)
}
fn save_policy(directory: &Path, policy: &Policy) -> Result<()> {
    let mut pending = tempfile::NamedTempFile::new_in(directory)?;
    pending.write_all(&serde_json::to_vec_pretty(policy)?)?;
    pending.as_file().sync_all()?;
    pending
        .persist(directory.join("policy.json"))
        .map_err(|error| error.error)?;
    File::open(directory)?.sync_all()?;
    Ok(())
}
fn entries(directory: &Path) -> Result<Vec<Entry>> {
    let mut result = vec![];
    for item in fs::read_dir(directory)? {
        let item = item?;
        let name = item.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(stem) = name.strip_suffix(".json") else {
            continue;
        };
        let Some(rest) = stem.strip_prefix("automatic-") else {
            continue;
        };
        let Some((time, id)) = rest.split_once('-') else {
            continue;
        };
        if time.parse::<u64>().is_err() || uuid::Uuid::parse_str(id).is_err() {
            continue;
        }
        let Ok(file) = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(item.path())
        else {
            continue;
        };
        let Ok(meta) = file.metadata() else { continue };
        if !meta.is_file() || meta.len() > 65536 {
            continue;
        }
        let Ok(mut entry) = serde_json::from_reader::<_, Entry>(file.take(65537)) else {
            continue;
        };
        if !entry.created
            || entry.format_version != 1
            || entry.created_at.to_string() != time
            || !matches!(
                entry.reason.as_str(),
                "manual" | "before-update" | "scheduled" | "startup"
            )
            || entry.sha256.len() != 64
            || !entry.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        {
            continue;
        }
        entry.path = directory.join(format!("{stem}.streamDeckProfilesBackup"));
        let Ok(meta) = fs::symlink_metadata(&entry.path) else {
            continue;
        };
        if !meta.is_file()
            || meta.file_type().is_symlink()
            || meta.len() != entry.bytes
            || meta.len() > 512 * 1024 * 1024
        {
            continue;
        }
        entry.modified = meta
            .modified()?
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        entry.receipt = item.path();
        result.push(entry);
    }
    result.sort_by_key(|entry| std::cmp::Reverse((entry.created_at, entry.modified)));
    Ok(result)
}
fn hash(file: &mut impl Read) -> Result<String> {
    let mut hash = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
fn prune(directory: &Path, retain: usize, current: &Path) -> Result<()> {
    if retain == 0 {
        return Ok(());
    }
    let mut entries = entries(directory)?;
    // The just-verified copy survives even a clock rollback or timestamp tie.
    entries.sort_by_key(|entry| entry.path != current);
    for entry in entries.into_iter().skip(retain) {
        let mut file = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&entry.path)?;
        let original = file.metadata()?;
        ensure!(
            original.is_file() && original.len() == entry.bytes,
            "A backup changed before retention"
        );
        ensure!(
            hash(&mut (&mut file).take(entry.bytes + 1))? == entry.sha256,
            "A backup was modified; retention left it untouched"
        );
        let latest = fs::symlink_metadata(&entry.path)?;
        ensure!(
            latest.is_file()
                && original.ino() == latest.ino()
                && original.dev() == latest.dev()
                && original.len() == latest.len()
                && original.mtime() == latest.mtime()
                && original.mtime_nsec() == latest.mtime_nsec(),
            "A backup changed during retention"
        );
        fs::remove_file(&entry.path)?;
        fs::remove_file(&entry.receipt)?;
    }
    File::open(directory)?.sync_all()?;
    Ok(())
}
fn create_locked(
    state: &Path,
    directory: &Path,
    policy: &mut Policy,
    reason: &str,
    time: u64,
) -> Result<Value> {
    policy.last_attempt = Some(time);
    match backups::create_automatic_backup(state, reason) {
        Ok(value) => {
            if value["created"] == true {
                policy.last_success = Some(time);
                policy.error = None;
                policy.retention_warning = prune(
                    directory,
                    policy.preferences.retain,
                    Path::new(value["path"].as_str().context("Backup path missing")?),
                )
                .err()
                .map(|e| e.to_string());
            }
            save_policy(directory, policy)?;
            Ok(value)
        }
        Err(error) => {
            policy.error = Some(format!("{error:#}"));
            save_policy(directory, policy)?;
            Err(error)
        }
    }
}
pub fn create(state: &Path, reason: &str) -> Result<Value> {
    if !state.join("session.json").try_exists()? {
        return Ok(json!({"created":false,"reason":"No saved profile library"}));
    }
    let (directory, _lock) = lock(state)?;
    let mut policy = read_policy(&directory)?;
    create_locked(state, &directory, &mut policy, reason, now()?)
}
fn startup_for(state: &Path, build: &str) -> Result<()> {
    let (directory, _lock) = lock(state)?;
    let mut policy = read_policy(&directory)?;
    if policy.build.as_deref() == Some(build) {
        return Ok(());
    }
    if state.join("session.json").try_exists()? {
        create_locked(state, &directory, &mut policy, "startup", now()?)?;
    }
    policy.build = Some(build.into());
    save_policy(&directory, &policy)
}
pub(super) fn startup(state: &Path) -> Result<()> {
    let build = hash(&mut File::open("/proc/self/exe")?)?;
    startup_for(state, &build)
}
fn due(policy: &Policy, time: u64) -> bool {
    policy.preferences.enabled
        && !(policy.error.is_some()
            && policy
                .last_attempt
                .is_some_and(|last| time >= last && time - last < 300))
        && policy.last_success.is_none_or(|last| {
            time < last || time - last >= u64::from(policy.preferences.interval_hours) * 3600
        })
}
fn pulse(state: &Path, time: u64) -> Result<()> {
    let (directory, _lock) = lock(state)?;
    let mut policy = read_policy(&directory)?;
    if due(&policy, time) {
        create_locked(state, &directory, &mut policy, "scheduled", time)?;
    }
    Ok(())
}
pub(super) fn start_worker(shared: &Shared) -> tokio::task::JoinHandle<()> {
    let weak = Arc::downgrade(shared);
    tokio::spawn(async move {
        let mut timer = tokio::time::interval(Duration::from_secs(15));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut retry_at = None;
        loop {
            timer.tick().await;
            if retry_at.is_some_and(|deadline| std::time::Instant::now() < deadline) {
                continue;
            }
            let state = {
                let Some(shared) = weak.upgrade() else { break };
                let host = shared.lock().unwrap();
                if !host.running {
                    break;
                }
                host.state_path.parent().unwrap().to_owned()
            };
            let result = tokio::task::spawn_blocking(move || pulse(&state, now()?)).await;
            let error = match result {
                Ok(Ok(())) => None,
                Ok(Err(error)) => Some(format!("{error:#}")),
                Err(error) => Some(format!("Backup worker failed: {error}")),
            };
            if let Some(error) = error {
                // Keep a retry bound even when a full/unwritable disk prevents
                // persisting last_attempt and the diagnostic in policy.json.
                retry_at = Some(std::time::Instant::now() + Duration::from_secs(300));
                let Some(shared) = weak.upgrade() else { break };
                let mut host = shared.lock().unwrap();
                let message = format!("Automatic backup: {error}");
                if host.logs.last() != Some(&message) {
                    host.log(message);
                }
            }
        }
    })
}
pub(super) fn request(state: &Path, request: &Value) -> Result<Value> {
    match request["operation"].as_str() {
        Some("automatic_configure") => {
            let preferences: Preferences = serde_json::from_value(request["preferences"].clone())?;
            preferences.validate()?;
            let (directory, _lock) = lock(state)?;
            let mut policy = read_policy(&directory)?;
            policy.preferences = preferences;
            policy.error = None;
            policy.last_attempt = None;
            save_policy(&directory, &policy)?;
        }
        Some("automatic_run") => {
            create(state, "manual")?;
        }
        Some("automatic_status") => {}
        _ => bail!("Unknown automatic backup operation"),
    }
    let directory = directory(state)?;
    let policy = read_policy(&directory)?;
    Ok(
        json!({"preferences":policy.preferences,"last_success":policy.last_success,"error":policy.error,
        "retention_warning":policy.retention_warning,"directory":directory,"backups":entries(&directory)?}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(root: &Path) -> Host {
        let mut host = crate::host::tests::fixture(root);
        host.state_path = root.join("session.json");
        host.persist().unwrap();
        host
    }
    #[test]
    fn schedule_due_retry_and_clock_rollback_are_bounded() {
        let dir = tempfile::tempdir().unwrap();
        let host = fixture(dir.path());
        pulse(dir.path(), 1000).unwrap();
        assert!(entries(&directory(dir.path()).unwrap()).unwrap().is_empty());
        request(dir.path(), &json!({"operation":"automatic_configure","preferences":{"enabled":true,"interval_hours":1,"retain":0}})).unwrap();
        pulse(dir.path(), 1000).unwrap();
        pulse(dir.path(), 1001).unwrap();
        assert_eq!(entries(&directory(dir.path()).unwrap()).unwrap().len(), 1);
        pulse(dir.path(), 999).unwrap();
        pulse(dir.path(), 1000).unwrap();
        assert_eq!(entries(&directory(dir.path()).unwrap()).unwrap().len(), 2);
        let original = fs::read(&host.state_path).unwrap();
        fs::write(&host.state_path, b"invalid").unwrap();
        assert!(pulse(dir.path(), 5000).is_err());
        pulse(dir.path(), 5001).unwrap();
        assert_eq!(
            read_policy(&directory(dir.path()).unwrap())
                .unwrap()
                .last_attempt,
            Some(5000)
        );
        fs::write(&host.state_path, original).unwrap();
        pulse(dir.path(), 5300).unwrap();
        let policy = read_policy(&directory(dir.path()).unwrap()).unwrap();
        assert_eq!(policy.last_success, Some(5300));
        assert!(policy.error.is_none());
    }
    #[test]
    fn new_build_protects_late_edits_before_migration_and_failure_preserves_marker() {
        let dir = tempfile::tempdir().unwrap();
        let mut host = fixture(dir.path());
        startup_for(dir.path(), "first-build").unwrap();
        host.library.profiles[0].name = "Late edit after installation".into();
        host.persist().unwrap();
        let saved = fs::read(&host.state_path).unwrap();
        startup_for(dir.path(), "first-build").unwrap();
        assert_eq!(entries(&directory(dir.path()).unwrap()).unwrap().len(), 1);
        startup_for(dir.path(), "next-build").unwrap();
        assert_eq!(fs::read(&host.state_path).unwrap(), saved);
        let copies = entries(&directory(dir.path()).unwrap()).unwrap();
        assert_eq!(copies.len(), 2);
        let archive = crate::profile_backup::Backup::load(&copies[0].path).unwrap();
        assert!(
            archive
                .bundles()
                .iter()
                .any(|p| p.raw["Name"] == "Late edit after installation")
        );
        fs::write(&host.state_path, b"invalid").unwrap();
        assert!(startup_for(dir.path(), "broken-build").is_err());
        assert_eq!(
            read_policy(&directory(dir.path()).unwrap())
                .unwrap()
                .build
                .as_deref(),
            Some("next-build")
        );
        assert_eq!(fs::read(&host.state_path).unwrap(), b"invalid");
    }
    #[test]
    fn retention_only_removes_hash_matching_owned_copies_after_success() {
        let dir = tempfile::tempdir().unwrap();
        let host = fixture(dir.path());
        let original_session = fs::read(&host.state_path).unwrap();
        for _ in 0..3 {
            create(dir.path(), "manual").unwrap();
        }
        let folder = directory(dir.path()).unwrap();
        let old = entries(&folder).unwrap()[0].clone();
        let original = fs::read(&old.path).unwrap();
        let mut changed = original.clone();
        changed[0] ^= 1;
        fs::write(&old.path, &changed).unwrap();
        let unowned = folder.join(format!(
            "automatic-1-{}.streamDeckProfilesBackup",
            uuid::Uuid::new_v4()
        ));
        fs::write(&unowned, b"user copy").unwrap();
        let recovery = dir.path().join("profile-recovery");
        fs::create_dir(&recovery).unwrap();
        fs::write(recovery.join("keep"), b"recovery").unwrap();
        request(dir.path(), &json!({"operation":"automatic_configure","preferences":{"enabled":false,"interval_hours":24,"retain":1}})).unwrap();
        create(dir.path(), "manual").unwrap();
        assert_eq!(fs::read(&old.path).unwrap(), changed);
        assert!(read_policy(&folder).unwrap().retention_warning.is_some());
        fs::write(&old.path, original).unwrap();
        create(dir.path(), "manual").unwrap();
        assert_eq!(entries(&folder).unwrap().len(), 1);
        assert_eq!(fs::read(unowned).unwrap(), b"user copy");
        assert_eq!(fs::read(recovery.join("keep")).unwrap(), b"recovery");
        assert_eq!(fs::read(&host.state_path).unwrap(), original_session);
    }
    #[test]
    fn locks_bad_preferences_and_legacy_flat_state_are_handled() {
        let dir = tempfile::tempdir().unwrap();
        let host = fixture(dir.path());
        {
            let (_, _guard) = lock(dir.path()).unwrap();
            assert!(create(dir.path(), "manual").is_err());
        }
        assert!(request(dir.path(), &json!({"operation":"automatic_configure","preferences":{"enabled":true,"interval_hours":0,"retain":1}})).is_err());
        let mut saved: Value =
            serde_json::from_slice(&fs::read(&host.state_path).unwrap()).unwrap();
        saved["library"] = Value::Null;
        saved["devices"] = json!([]);
        fs::write(&host.state_path, serde_json::to_vec(&saved).unwrap()).unwrap();
        startup_for(dir.path(), "legacy-upgrade").unwrap();
        assert_eq!(entries(&directory(dir.path()).unwrap()).unwrap().len(), 1);
        assert!(serde_json::from_slice::<Value>(&fs::read(&host.state_path).unwrap()).unwrap()["library"].is_null());
    }
}
