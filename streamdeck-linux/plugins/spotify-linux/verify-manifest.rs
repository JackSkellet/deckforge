// Built by patch-spotify-linux.py against Deckforge's existing dependencies.
// The script supplies the absolute module path at build time.
#[path = "PROTECTED_MANIFEST_SOURCE"]
mod protected_manifest;
use std::fs::OpenOptions;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

fn read_regular(path: &Path) -> anyhow::Result<Vec<u8>> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    anyhow::ensure!(
        file.metadata()?.is_file(),
        "Not a regular file: {}",
        path.display()
    );
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let root = std::path::Path::new(&args[1]);
    let manifest = protected_manifest::read(
        &read_regular(&root.join("manifest.json"))?,
        std::path::Path::new(&args[2]),
    )?;
    for file in protected_manifest::required_files(&manifest)? {
        file.verify(&read_regular(&root.join(&file.path))?)?;
    }
    std::fs::write(&args[3], serde_json::to_vec_pretty(&manifest)?)?;
    Ok(())
}
