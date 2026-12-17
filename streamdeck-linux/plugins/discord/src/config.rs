use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    fs,
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Component, Path, PathBuf},
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub enabled: bool,
    pub client_id: String,
    pub client_secret: String,
    #[serde(default)]
    pub redirect_uri: String,
    pub scopes: Vec<String>,
    #[serde(default)]
    pub token: Option<Token>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Token {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: u64,
}
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn path() -> Result<PathBuf> {
    path_from(|name| std::env::var_os(name))
}
fn path_from(var: impl Fn(&str) -> Option<OsString>) -> Result<PathBuf> {
    let nonempty = |name| var(name).filter(|value| !value.is_empty());
    if let Some(path) = nonempty("DECKFORGE_PLUGIN_DATA") {
        return Ok(PathBuf::from(path).join("discord-auth.json"));
    }
    let base = nonempty("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| nonempty("HOME").map(|p| PathBuf::from(p).join(".local/share")))
        .context("No private Discord plugin data directory")?;
    Ok(base.join("deckforge-discord/discord-auth.json"))
}

// Linux procfs lets ordinary filesystem operations address children of an
// already opened directory, even if a prior path component is renamed.
fn directory_fd_path(directory: &fs::File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd()))
}
fn open_directory(path: &Path) -> std::io::Result<fs::File> {
    fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
}
fn system_directory(directory: &fs::File) -> Result<bool> {
    let metadata = directory.metadata()?;
    Ok(metadata.uid() == 0 && metadata.mode() & 0o022 == 0)
}
fn walk_directory(path: &Path, create: bool, allow_system_links: bool) -> Result<(fs::File, bool)> {
    let mut directory = open_directory(Path::new("/"))?;
    let mut trusted = system_directory(&directory)?;
    let mut components = path.components().peekable();
    while let Some(component) = components.next() {
        let name = match component {
            Component::Normal(name) => name,
            Component::ParentDir => component.as_os_str(),
            _ => continue,
        };
        let child = directory_fd_path(&directory).join(name);
        directory = match open_directory(&child) {
            Ok(directory) => directory,
            Err(error) if create && error.kind() == std::io::ErrorKind::NotFound => {
                if let Err(error) = fs::DirBuilder::new().mode(0o700).create(&child)
                    && error.kind() != std::io::ErrorKind::AlreadyExists
                {
                    return Err(error.into());
                }
                open_directory(&child)?
            }
            Err(error) => {
                // System aliases such as /home -> /var/home are allowed only
                // under a protected root-owned prefix and to another such path.
                if !allow_system_links || !trusted || components.peek().is_none() {
                    return Err(error.into());
                }
                let metadata = fs::symlink_metadata(&child)?;
                ensure!(
                    metadata.is_symlink() && metadata.uid() == 0,
                    "Private config directory contains an untrusted symlink or non-directory"
                );
                let target = fs::canonicalize(&child)?;
                let (target, trusted_target) = walk_directory(&target, false, false)?;
                ensure!(
                    trusted_target,
                    "System config directory alias resolves outside a protected prefix"
                );
                target
            }
        };
        trusted = trusted && system_directory(&directory)?;
    }
    Ok((directory, trusted))
}
fn validate_directory(directory: &fs::File, create: bool) -> Result<()> {
    let metadata = directory.metadata()?;
    ensure!(
        metadata.uid() == unsafe { libc::geteuid() },
        "Private config directory has another owner"
    );
    if create && metadata.mode() & 0o7777 != 0o700 {
        directory.set_permissions(fs::Permissions::from_mode(0o700))?;
    } else {
        ensure!(
            metadata.mode() & 0o077 == 0,
            "Private config directory must have mode 0700"
        );
    }
    Ok(())
}
fn location(path: &Path, create: bool) -> Result<(fs::File, PathBuf)> {
    let parent = path.parent().context("Private config has no directory")?;
    let (directory, _) = walk_directory(&std::path::absolute(parent)?, create, true)?;
    if create {
        validate_directory(&directory, true)?;
    }
    let file = directory_fd_path(&directory)
        .join(path.file_name().context("Private config has no filename")?);
    Ok((directory, file))
}
fn not_found(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|error| error.kind() == std::io::ErrorKind::NotFound)
}
pub fn load(path: &Path) -> Result<Option<Config>> {
    let (directory, path) = match location(path, false) {
        Ok(location) => location,
        Err(error) if not_found(&error) => return Ok(None),
        Err(error) => return Err(error),
    };
    let file = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    validate_directory(&directory, false)?;
    let m = file.metadata()?;
    ensure!(
        m.is_file() && m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o077 == 0,
        "Private Discord config must be an owned regular file with mode 0600"
    );
    let mut bytes = Vec::new();
    file.take(65537).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 65536,
        "Private Discord config exceeds 64 KiB"
    );
    let config: Config =
        serde_json::from_slice(&bytes).context("Invalid private Discord config")?;
    validate(&config)?;
    Ok(Some(config))
}
pub fn save(path: &Path, config: &Config) -> Result<()> {
    validate(config)?;
    let (directory, path) = location(path, true)?;
    if let Ok(m) = fs::symlink_metadata(&path) {
        ensure!(
            m.is_file() && !m.file_type().is_symlink(),
            "Private config destination is not a regular file"
        );
    }
    let temporary =
        directory_fd_path(&directory).join(format!(".discord-auth-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> Result<()> {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(&temporary)?;
        file.write_all(&serde_json::to_vec(config)?)?;
        file.sync_all()?;
        fs::rename(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}
pub fn forget(path: &Path) -> Result<()> {
    let (directory, path) = match location(path, false) {
        Ok(location) => location,
        Err(error) if not_found(&error) => return Ok(()),
        Err(error) => return Err(error),
    };
    validate_directory(&directory, false)?;
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}
pub fn validate(config: &Config) -> Result<()> {
    ensure!(
        (16..=22).contains(&config.client_id.len())
            && config.client_id.bytes().all(|b| b.is_ascii_digit()),
        "Enter your Discord application's numeric client ID"
    );
    ensure!(
        !config.client_secret.trim().is_empty() && config.client_secret.len() <= 4096,
        "Enter your Discord application's client secret"
    );
    ensure!(
        config.scopes.len() <= 32
            && !config.scopes.is_empty()
            && config.scopes.iter().all(|s| s.len() <= 80
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')),
        "Invalid Discord OAuth scopes"
    );
    ensure!(
        config.redirect_uri.len() <= 2048,
        "Redirect URI is too long"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_environment_paths_use_the_next_nonempty_source() {
        let resolve = |plugin: &str, xdg: &str, home: &str| {
            path_from(|name| {
                [
                    ("DECKFORGE_PLUGIN_DATA", plugin),
                    ("XDG_DATA_HOME", xdg),
                    ("HOME", home),
                ]
                .into_iter()
                .find_map(|(key, value)| (key == name).then(|| OsString::from(value)))
            })
        };
        assert_eq!(
            resolve("/plugin", "", "").unwrap(),
            Path::new("/plugin/discord-auth.json")
        );
        assert_eq!(
            resolve("", "/xdg", "/home/user").unwrap(),
            Path::new("/xdg/deckforge-discord/discord-auth.json")
        );
        assert_eq!(
            resolve("", "", "/home/user").unwrap(),
            Path::new("/home/user/.local/share/deckforge-discord/discord-auth.json")
        );
        assert!(resolve("", "", "").is_err());
    }

    #[test]
    fn config_round_trips_through_system_symlink_ancestor() {
        let alias = Path::new("/var/run");
        // Some Linux installations provide a real directory here.
        if !fs::symlink_metadata(alias)
            .is_ok_and(|metadata| metadata.is_symlink() && metadata.uid() == 0)
        {
            eprintln!("system alias fixture requires a root-owned /var/run symlink");
            return;
        }
        let target = fs::canonicalize(alias).unwrap();
        let mut via_alias = alias.to_path_buf();
        for component in target.components() {
            if matches!(component, Component::Normal(_)) {
                via_alias.push("..");
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let absolute = fs::canonicalize(dir.path()).unwrap();
        let path = via_alias
            .join(absolute.strip_prefix("/").unwrap())
            .join("private/auth");
        let config = fixture_config();
        save(&path, &config).unwrap();
        assert_eq!(load(&path).unwrap().unwrap().client_id, config.client_id);
        assert!(dir.path().join("private/auth").is_file());
        forget(&path).unwrap();
        assert!(load(&path).unwrap().is_none());
    }

    #[test]
    fn config_rejects_symlinks_under_user_directories() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("original");
        fs::create_dir(&target).unwrap();
        let alias = dir.path().join("alias");
        std::os::unix::fs::symlink(&target, &alias).unwrap();
        let path = alias.join("private/auth");
        assert!(load(&path).is_err());
        assert!(save(&path, &fixture_config()).is_err());
        assert!(!target.join("private").exists());
    }

    fn fixture_config() -> Config {
        Config {
            enabled: false,
            client_id: "123456789012345678".into(),
            client_secret: "fixture-secret".into(),
            redirect_uri: String::new(),
            scopes: vec!["rpc".into()],
            token: None,
        }
    }

    #[test]
    fn credentials_are_private_and_round_trip_outside_action_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("private/auth.json");
        let config = fixture_config();
        save(&path, &config).unwrap();
        assert_eq!(fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
        assert_eq!(
            fs::metadata(path.parent().unwrap()).unwrap().mode() & 0o777,
            0o700
        );
        assert_eq!(load(&path).unwrap().unwrap().client_id, config.client_id);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(load(&path).is_err());
    }
    #[test]
    fn symlink_destination_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("auth");
        let target = dir.path().join("other");
        fs::write(&target, "original").unwrap();
        std::os::unix::fs::symlink(&target, &path).unwrap();
        let config = fixture_config();
        assert!(save(&path, &config).is_err());
        assert_eq!(fs::read_to_string(target).unwrap(), "original");
    }
}
