//! Optional, separately licensed native OBS module. No OBS process management.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    net::{SocketAddr, TcpStream},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tungstenite::{Message, client::IntoClientRequest};
const MODULE: &str = "StreamDeckPlugin.so";
const PORTS: [u16; 7] = [28186, 39726, 34247, 42206, 38535, 40829, 40624];

fn base(variable: &str, fallback: &str) -> Result<PathBuf> {
    std::env::var_os(variable)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(fallback)))
        .context("Home directory unavailable")
}
fn destination() -> Result<PathBuf> {
    Ok(base("XDG_CONFIG_HOME", ".config")?.join("obs-studio/plugins/StreamDeckPlugin"))
}
fn bundle() -> Result<Option<PathBuf>> {
    let executable = std::env::current_exe()?;
    let candidates = [
        executable
            .parent()
            .context("Executable directory missing")?
            .join("obs-bridge"),
        base("XDG_DATA_HOME", ".local/share")?.join("deckforge/obs-bridge"),
    ];
    Ok(candidates
        .into_iter()
        .find(|p| p.join("build.json").is_file()))
}
const MAX_MODULE: u64 = 128 * 1024 * 1024;

fn regular_file(path: &Path, limit: u64) -> Result<fs::File> {
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)?;
    let metadata = file.metadata()?;
    ensure!(
        metadata.is_file() && metadata.len() <= limit,
        "Invalid or oversized OBS bridge file"
    );
    Ok(file)
}

fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    regular_file(path, limit)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= limit,
        "OBS bridge file exceeds its limit"
    );
    Ok(bytes)
}

fn digest(path: &Path) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(read_file(path, MAX_MODULE)?)
    ))
}

fn manifest(root: &Path) -> Result<Value> {
    Ok(serde_json::from_slice(&read_file(
        &root.join("build.json"),
        32 * 1024,
    )?)?)
}

fn validate(root: &Path) -> Result<Value> {
    let info = manifest(root)?;
    let elf = read_file(&root.join(MODULE), MAX_MODULE)?;
    ensure!(
        info["sha256"].as_str() == Some(&format!("{:x}", Sha256::digest(&elf))),
        "OBS bridge checksum mismatch"
    );
    let machine = if cfg!(target_arch = "x86_64") {
        62u16
    } else if cfg!(target_arch = "aarch64") {
        183
    } else {
        0
    };
    ensure!(
        machine != 0
            && elf.len() >= 20
            && &elf[..6] == b"\x7fELF\x02\x01"
            && elf[18..20] == machine.to_le_bytes(),
        "OBS bridge architecture does not match this application"
    );
    for name in ["LICENSE.md", "LICENSES.md", "source.tar.gz"] {
        ensure!(
            root.join(name).is_file(),
            "OBS bridge source or license is missing"
        );
    }
    Ok(info)
}
fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    ensure!(
        !source.symlink_metadata()?.file_type().is_symlink(),
        "OBS bridge package contains a symlink"
    );
    if source.is_dir() {
        fs::create_dir_all(target)?;
        for item in fs::read_dir(source)? {
            let item = item?;
            copy_tree(&item.path(), &target.join(item.file_name()))?;
        }
    } else {
        let mut input = regular_file(source, MAX_MODULE)?.take(MAX_MODULE + 1);
        let mut output = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(target)?;
        ensure!(
            io::copy(&mut input, &mut output)? <= MAX_MODULE,
            "OBS bridge file exceeds its limit"
        );
    }
    Ok(())
}
fn install(source: &Path, target: &Path) -> Result<()> {
    let info = validate(source)?;
    // Preserve pre-existing third-party installations, including locally modified ones.
    if target.exists() {
        let previous = manifest(target)
            .context("An unmanaged OBS bridge already exists; it was left untouched")?;
        let installed = digest(&target.join("bin/64bit").join(MODULE))?;
        ensure!(
            previous["sha256"].as_str() == Some(&installed),
            "The installed OBS bridge was modified; it was left untouched"
        );
        if previous["sha256"] == info["sha256"] {
            return Ok(());
        }
        bail!(
            "A different OBS bridge is installed. Keep it or remove that managed installation before installing this build."
        );
    }
    let parent = target.parent().context("OBS plugin directory missing")?;
    fs::create_dir_all(parent)?;
    let pending = tempfile::Builder::new()
        .prefix(".deckforge-obs-")
        .tempdir_in(parent)?;
    fs::create_dir_all(pending.path().join("bin/64bit"))?;
    copy_tree(
        &source.join(MODULE),
        &pending.path().join("bin/64bit").join(MODULE),
    )?;
    for name in [
        "data",
        "LICENSE.md",
        "LICENSES.md",
        "source.tar.gz",
        "build.json",
    ] {
        copy_tree(&source.join(name), &pending.path().join(name))?;
    }
    fs::rename(pending.path(), target)?;
    Ok(())
}
struct DeadlineStream {
    stream: TcpStream,
    deadline: Instant,
}
impl DeadlineStream {
    fn remaining(&self) -> io::Result<Duration> {
        let delay = self.deadline.saturating_duration_since(Instant::now());
        if delay.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(delay)
    }
}
impl Read for DeadlineStream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.stream.set_read_timeout(Some(self.remaining()?))?;
        self.stream.read(buffer)
    }
}
impl Write for DeadlineStream {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.stream.set_write_timeout(Some(self.remaining()?))?;
        self.stream.write(buffer)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn version(value: &Value) -> Option<String> {
    Some(
        value
            .as_str()?
            .chars()
            .filter(|character| !character.is_control())
            .take(120)
            .collect(),
    )
}
fn probe() -> Option<Value> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let config = tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(64 * 1024))
        .max_frame_size(Some(64 * 1024));
    for port in PORTS {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        let address = SocketAddr::from(([127, 0, 0, 1], port));
        let Ok(stream) =
            TcpStream::connect_timeout(&address, remaining.min(Duration::from_millis(120)))
        else {
            continue;
        };
        let stream = DeadlineStream {
            stream,
            deadline: deadline.min(Instant::now() + Duration::from_millis(500)),
        };
        let mut request = format!("ws://127.0.0.1:{port}/")
            .into_client_request()
            .ok()?;
        request
            .headers_mut()
            .insert("Sec-WebSocket-Protocol", "streamdeck-obs".parse().ok()?);
        let Ok((mut socket, response)) =
            tungstenite::client::client_with_config(request, stream, Some(config))
        else {
            continue;
        };
        if response
            .headers()
            .get("Sec-WebSocket-Protocol")
            .and_then(|v| v.to_str().ok())
            != Some("streamdeck-obs")
        {
            continue;
        }
        if socket.send(Message::Text(json!({"jsonrpc":"2.0","id":"deckforge-probe","method":"version","params":{"version":"Deckforge setup"}}).to_string().into())).is_err() { continue; }
        // OBS may send its loaded notification before the version response.
        for _ in 0..16 {
            let Ok(message) = socket.read() else {
                break;
            };
            if let Message::Text(text) = message
                && let Ok(value) = serde_json::from_str::<Value>(&text)
                && value["id"] == "deckforge-probe"
                && let (Some(obs), Some(bridge)) = (
                    version(&value["result"]["obsverstr"]),
                    version(&value["result"]["version"]),
                )
            {
                let _ = socket.close(None);
                return Some(json!({"port":port,"obs_version":obs,"bridge_version":bridge}));
            }
        }
    }
    None
}
pub fn request(payload: &Value) -> Result<Value> {
    let target = destination()?;
    let source = bundle()?;
    match payload["operation"].as_str().unwrap_or("status") {
        "status" => {}
        "install" => install(
            source
                .as_deref()
                .context("Build the Linux OBS bridge first with scripts/build-obs-bridge.py")?,
            &target,
        )?,
        _ => bail!("Unknown OBS bridge operation"),
    }
    Ok(
        json!({"installed":target.join("bin/64bit").join(MODULE).is_file(),
        "available":source.is_some(),"path":target,"connection":probe()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bridge_file_and_probe_inputs_are_bounded() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("manifest");
        let link = root.path().join("link");
        fs::write(&file, b"0123456789").unwrap();
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(read_file(&file, 9).is_err());
        assert!(read_file(&link, 10).is_err());
        let fifo = root.path().join("fifo");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        assert!(read_file(&fifo, 10).is_err());
        let shown = version(&json!(format!("OBS\u{1b}{}", "x".repeat(200)))).unwrap();
        assert_eq!(shown.len(), 120);
        assert!(!shown.contains('\u{1b}'));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let _server = listener.accept().unwrap();
        let mut stream = DeadlineStream {
            stream,
            deadline: Instant::now(),
        };
        assert_eq!(
            stream.read(&mut [0]).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
    }

    #[test]
    fn install_checks_architecture_checksum_and_preserves_existing_files() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("bundle");
        fs::create_dir_all(source.join("data/locale")).unwrap();
        let mut elf = vec![0u8; 20];
        elf[..6].copy_from_slice(b"\x7fELF\x02\x01");
        elf[18..20].copy_from_slice(
            &(if cfg!(target_arch = "aarch64") {
                183u16
            } else {
                62u16
            })
            .to_le_bytes(),
        );
        fs::write(source.join(MODULE), &elf).unwrap();
        for name in ["LICENSE.md", "LICENSES.md", "source.tar.gz"] {
            fs::write(source.join(name), "fixture").unwrap();
        }
        fs::write(source.join("data/locale/en-US.ini"), "fixture").unwrap();
        fs::write(
            source.join("build.json"),
            json!({"sha256":digest(&source.join(MODULE)).unwrap()}).to_string(),
        )
        .unwrap();
        let target = temp.path().join("plugins/StreamDeckPlugin");
        install(&source, &target).unwrap();
        install(&source, &target).unwrap();
        fs::write(target.join("bin/64bit").join(MODULE), "user version").unwrap();
        assert!(install(&source, &target).is_err());
        assert_eq!(
            fs::read(target.join("bin/64bit").join(MODULE)).unwrap(),
            b"user version"
        );
        fs::write(source.join(MODULE), "corrupt").unwrap();
        assert!(install(&source, &temp.path().join("second")).is_err());
    }
}
