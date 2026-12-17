//! Independent editable icon designs. Source and result pixels stay in owned caches.
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageFormat, ImageReader};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    io::{Cursor, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};
const MAX_DOCUMENT: usize = 128 * 1024;
const MAX_DESIGNS: usize = 256;
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn hash(value: &str) -> Result<()> {
    ensure!(
        value.len() == 64
            && value
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "Invalid icon asset identity"
    );
    Ok(())
}
fn png(bytes: &[u8], limit: u32) -> Result<DynamicImage> {
    ensure!(bytes.len() <= 2 * 1024 * 1024, "Icon pixels exceed 2 MiB");
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(limit);
    limits.max_image_height = Some(limit);
    limits.max_alloc = Some(32 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader.decode()?)
}
fn asset_path(root: &Path, id: &str) -> Result<PathBuf> {
    hash(id)?;
    let path = root.join("assets").join(id).join("image.png");
    crate::package::reject_symlinks(&path)?;
    Ok(path)
}
fn asset_bytes(root: &Path, id: &str) -> Result<Vec<u8>> {
    let bytes = crate::resources::read_regular(&asset_path(root, id)?)?.1;
    ensure!(digest(&bytes) == id, "Icon source changed");
    png(&bytes, 512)?;
    Ok(bytes)
}
fn number(layer: &Value, key: &str, min: f64, max: f64) -> Result<()> {
    let value = layer[key]
        .as_f64()
        .with_context(|| format!("Layer {key} must be a number"))?;
    ensure!(
        value.is_finite() && (min..=max).contains(&value),
        "Layer {key} outside allowed range"
    );
    Ok(())
}
fn color(value: &Value) -> Result<()> {
    let value = value.as_str().context("Color must be text")?;
    ensure!(
        value == "transparent"
            || (value.starts_with('#')
                && matches!(value.len(), 7 | 9)
                && value[1..].bytes().all(|c| c.is_ascii_hexdigit())),
        "Use a hexadecimal color or transparent"
    );
    Ok(())
}
pub fn validate(root: &Path, document: &Value) -> Result<()> {
    ensure!(
        serde_json::to_vec(document)?.len() <= MAX_DOCUMENT,
        "Icon design exceeds 128 KiB"
    );
    ensure!(document["version"] == 1, "Unsupported icon design version");
    let layers = document["layers"]
        .as_array()
        .context("Icon layers missing")?;
    ensure!(layers.len() <= 64, "Icon design exceeds 64 layers");
    let mut ids = HashSet::new();
    let mut assets = HashSet::new();
    for layer in layers {
        let id = layer["id"].as_str().context("Layer identity missing")?;
        ensure!(
            !id.is_empty() && id.len() <= 64 && ids.insert(id),
            "Duplicate or invalid layer identity"
        );
        ensure!(
            matches!(
                layer["kind"].as_str(),
                Some("rectangle" | "ellipse" | "triangle" | "line" | "text" | "image")
            ),
            "Unsupported layer type"
        );
        for (key, min, max) in [
            ("x", -1152., 1440.),
            ("y", -1152., 1440.),
            ("width", 1., 1152.),
            ("height", 1., 1152.),
            ("scaleX", 0.05, 8.),
            ("scaleY", 0.05, 8.),
            ("angle", -3600., 3600.),
            ("opacity", 0., 1.),
            ("strokeWidth", 0., 64.),
            ("radius", 0., 576.),
            ("fontSize", 1., 192.),
        ] {
            number(layer, key, min, max)?;
        }
        for key in ["visible", "flipX", "flipY", "bold", "italic", "underline"] {
            ensure!(layer[key].is_boolean(), "Layer {key} must be boolean");
        }
        for (key, max) in [("name", 120), ("text", 2048), ("fontFamily", 256)] {
            ensure!(
                layer[key]
                    .as_str()
                    .is_some_and(|v| v.len() <= max && !v.contains('\0')),
                "Layer {key} is too long or invalid"
            );
        }
        color(&layer["fill"])?;
        color(&layer["stroke"])?;
        if let Some(gradient) = layer.get("gradient").filter(|v| !v.is_null()) {
            number(gradient, "angle", -3600., 3600.)?;
            let stops = gradient["stops"]
                .as_array()
                .context("Gradient stops missing")?;
            ensure!((2..=16).contains(&stops.len()), "Gradient needs 2–16 stops");
            for stop in stops {
                number(stop, "offset", 0., 1.)?;
                color(&stop["color"])?;
            }
        }
        if layer["kind"] == "image" {
            let id = layer["asset"].as_str().context("Image source missing")?;
            if assets.insert(id) {
                asset_bytes(root, id)?;
            }
        }
    }
    Ok(())
}
fn result_png(input: &Value) -> Result<Vec<u8>> {
    let data = input["image"]
        .as_str()
        .and_then(|v| v.strip_prefix("data:image/png;base64,"))
        .context("Icon result must be PNG")?;
    ensure!(data.len() <= 700 * 1024, "Icon PNG too large");
    let bytes = STANDARD.decode(data)?;
    let image = png(&bytes, 288)?;
    ensure!(
        image.width() == 288 && image.height() == 288,
        "Icon result must be 288 × 288"
    );
    Ok(bytes)
}
fn record_path(root: &Path, id: &str) -> Result<PathBuf> {
    let uuid = uuid::Uuid::parse_str(id).context("Invalid design identity")?;
    ensure!(
        uuid.hyphenated().to_string() == id,
        "Invalid design identity"
    );
    Ok(root.join(format!("{id}.json")))
}
fn load(root: &Path, id: &str) -> Result<(Value, String)> {
    let path = record_path(root, id)?;
    crate::package::reject_symlinks(&path)?;
    let bytes = crate::resources::read_regular(&path)?.1;
    ensure!(
        bytes.len() <= MAX_DOCUMENT + 1024,
        "Saved icon design too large"
    );
    let value: Value = serde_json::from_slice(&bytes)?;
    ensure!(value["id"] == id, "Design identity mismatch");
    Ok((value, digest(&bytes)))
}
fn record_result(state: &Path, mut record: Value, revision: String) -> Result<Value> {
    let png = record["png"].as_str().context("Icon preview missing")?;
    hash(png)?;
    record["image_path"] = json!(
        state
            .join("appearance-assets/composed")
            .join(png)
            .join("icon.png")
    );
    record["revision"] = json!(revision);
    Ok(record)
}
pub fn request(state: &Path, input: &Value) -> Result<Value> {
    let root = state.join("icon-compositions");
    let _lock = crate::icon_pack::StoreLock::acquire(&root)?;
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700))?;
    let text = |key: &str| {
        input[key]
            .as_str()
            .with_context(|| format!("Icon composer {key} missing"))
    };
    match text("operation")? {
        "source" => {
            let source = crate::image_crop::read(
                Path::new(text("path")?),
                usize::try_from(input["frame"].as_u64().unwrap_or(0))?,
            )?;
            if let Some(hash) = input["source_hash"].as_str() {
                ensure!(hash == source.hash, "Source changed; choose it again");
            }
            let image = source.image.thumbnail(512, 512);
            let mut bytes = Cursor::new(Vec::new());
            image.write_to(&mut bytes, ImageFormat::Png)?;
            let bytes = bytes.into_inner();
            let id = digest(&bytes);
            crate::resources::materialize(&root, "assets", &id, "image.png", &bytes)?;
            Ok(
                json!({"asset":id,"image":format!("data:image/png;base64,{}",STANDARD.encode(bytes)),"width":image.width(),"height":image.height(),"frames":source.frames,"source_hash":source.hash}),
            )
        }
        "asset" => Ok(json!(format!(
            "data:image/png;base64,{}",
            STANDARD.encode(asset_bytes(&root, text("id")?)?)
        ))),
        "list" => {
            let mut records = vec![];
            let mut errors = vec![];
            for entry in fs::read_dir(&root)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().is_none_or(|e| e != "json") {
                    continue;
                }
                ensure!(
                    records.len() + errors.len() < MAX_DESIGNS,
                    "Too many saved icon designs"
                );
                let id = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .context("Invalid design filename")?;
                match load(&root, id).and_then(|(mut v, r)| {
                    v.as_object_mut()
                        .context("Invalid design")?
                        .remove("document");
                    record_result(state, v, r)
                }) {
                    Ok(v) => records.push(v),
                    Err(e) => errors.push(e.to_string()),
                }
            }
            records.sort_by_key(|v| v["name"].as_str().unwrap_or("").to_lowercase());
            Ok(json!({"designs":records,"errors":errors}))
        }
        "load" => {
            let (record, revision) = load(&root, text("id")?)?;
            validate(&root, &record["document"])?;
            record_result(state, record, revision)
        }
        "save" => {
            validate(&root, &input["document"])?;
            let name = text("name")?.trim();
            ensure!(
                !name.is_empty() && name.len() <= 120 && !name.chars().any(char::is_control),
                "Design name must be 1–120 bytes"
            );
            let bytes = result_png(input)?;
            let id = if let Some(id) = input["id"].as_str() {
                let (_, revision) = load(&root, id)?;
                ensure!(
                    input["expected_revision"] == revision,
                    "Saved design changed; reload it before saving"
                );
                id.to_owned()
            } else if let Some(id) = input["creation_id"].as_str() {
                record_path(&root, id)?;
                id.to_owned()
            } else {
                uuid::Uuid::new_v4().to_string()
            };
            let png = digest(&bytes);
            let record = json!({"id":id,"name":name,"document":input["document"],"png":png});
            let creating = input["id"].is_null();
            let path = record_path(&root, &id)?;
            if creating && path.try_exists()? {
                let (old, revision) = load(&root, &id)?;
                ensure!(
                    old == record,
                    "This design was already saved; load it before editing further"
                );
                return record_result(state, old, revision);
            }
            if creating {
                ensure!(
                    fs::read_dir(&root)?
                        .filter_map(Result::ok)
                        .filter(|e| e.path().extension().is_some_and(|e| e == "json"))
                        .count()
                        < MAX_DESIGNS,
                    "Too many saved icon designs"
                );
            }
            crate::resources::materialize(
                &state.join("appearance-assets"),
                "composed",
                &png,
                "icon.png",
                &bytes,
            )?;
            let bytes = serde_json::to_vec(&record)?;
            let mut temporary = tempfile::NamedTempFile::new_in(&root)?;
            temporary.write_all(&bytes)?;
            temporary.as_file().sync_all()?;
            if creating {
                temporary.persist_noclobber(path)?;
            } else {
                temporary.persist(path)?;
            }
            fs::File::open(&root)?.sync_all()?;
            record_result(state, record, digest(&bytes))
        }
        "export" => {
            validate(&root, &input["document"])?;
            let bytes = result_png(input)?;
            let path = Path::new(text("path")?);
            ensure!(
                path.is_absolute()
                    && path
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("png")),
                "Choose an absolute PNG path"
            );
            crate::package::reject_symlinks(path)?;
            let exists = match fs::symlink_metadata(path) {
                Ok(metadata) => {
                    ensure!(metadata.is_file(), "Export target is not a regular file");
                    true
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
                Err(e) => return Err(e.into()),
            };
            let parent = path.parent().context("Export folder missing")?;
            let absolute = parent
                .canonicalize()?
                .join(path.file_name().context("Export filename missing")?);
            let state = state.canonicalize()?;
            ensure!(
                !absolute.starts_with(state.join("appearance-assets"))
                    && !absolute.starts_with(state.join("icon-compositions")),
                "Export outside Deckforge's managed artwork folders"
            );
            let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
            temporary.write_all(&bytes)?;
            temporary.as_file().sync_all()?;
            if exists {
                temporary.persist(path)?;
            } else {
                temporary.persist_noclobber(path)?;
            }
            Ok(json!(path))
        }
        "remove" => {
            let id = text("id")?;
            let (_, revision) = load(&root, id)?;
            ensure!(
                input["expected_revision"] == revision,
                "Saved design changed; reload it before removing"
            );
            fs::remove_file(record_path(&root, id)?)?;
            Ok(Value::Null)
        }
        _ => bail!("Unknown icon composer operation"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn picture(width: u32) -> String {
        let image = DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            width,
            288,
            image::Rgba([255, 0, 0, 255]),
        ));
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, ImageFormat::Png).unwrap();
        format!(
            "data:image/png;base64,{}",
            STANDARD.encode(bytes.into_inner())
        )
    }
    fn layer() -> Value {
        json!({"id":"layer","name":"Rectangle","kind":"rectangle","x":144,"y":144,"width":288,"height":288,"scaleX":1,"scaleY":1,"angle":0,"opacity":1,"visible":true,"flipX":false,"flipY":false,"fill":"#ff0000","stroke":"#ffffff","strokeWidth":0,"radius":0,"text":"","fontFamily":"Arial","fontSize":48,"bold":false,"italic":false,"underline":false})
    }
    #[test]
    fn save_reload_revision_guard_idempotence_and_remove_keep_published_png() {
        let root = tempfile::tempdir().unwrap();
        let creation = uuid::Uuid::new_v4().to_string();
        let input = json!({"operation":"save","creation_id":creation,"name":"Fixture","document":{"version":1,"layers":[layer()]},"image":picture(288)});
        let saved = request(root.path(), &input).unwrap();
        let path = PathBuf::from(saved["image_path"].as_str().unwrap());
        let original = fs::read(&path).unwrap();
        assert!(request(root.path(), &json!({"operation":"export","path":path,"document":input["document"],"image":picture(288)})).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(
            request(root.path(), &input).unwrap(),
            saved,
            "Retry after a lost response must not duplicate a design"
        );
        assert_eq!(
            request(root.path(), &json!({"operation":"list"})).unwrap()["designs"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let loaded = request(root.path(), &json!({"operation":"load","id":saved["id"]})).unwrap();
        assert_eq!(loaded, saved);
        let mut changed = input.clone();
        changed["name"] = json!("Changed");
        assert!(request(root.path(), &changed).is_err());
        changed["id"] = saved["id"].clone();
        changed["expected_revision"] = saved["revision"].clone();
        let updated = request(root.path(), &changed).unwrap();
        assert_ne!(updated["revision"], saved["revision"]);
        assert!(
            request(root.path(), &changed).is_err(),
            "Old revision must not overwrite the new name"
        );
        assert!(request(root.path(),&json!({"operation":"remove","id":saved["id"],"expected_revision":saved["revision"]})).is_err());
        request(root.path(),&json!({"operation":"remove","id":updated["id"],"expected_revision":updated["revision"]})).unwrap();
        assert_eq!(
            fs::read(path).unwrap(),
            original,
            "Removing a design must preserve applied action artwork"
        );
    }
    #[test]
    fn imported_sources_are_owned_and_bad_edits_exports_and_paths_are_rejected() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("source.png");
        fs::write(
            &file,
            STANDARD
                .decode(picture(288).split_once(',').unwrap().1)
                .unwrap(),
        )
        .unwrap();
        let source = request(root.path(), &json!({"operation":"source","path":file})).unwrap();
        fs::remove_file(file).unwrap();
        let data = request(
            root.path(),
            &json!({"operation":"asset","id":source["asset"]}),
        )
        .unwrap();
        assert!(data.as_str().unwrap().starts_with("data:image/png;base64,"));
        assert!(request(root.path(), &json!({"operation":"asset","id":"../escape"})).is_err());
        let mut image = layer();
        image["kind"] = json!("image");
        image["asset"] = source["asset"].clone();
        let document = json!({"version":1,"layers":[image]});
        validate(&root.path().join("icon-compositions"), &document).unwrap();
        let mut bad = document.clone();
        bad["layers"][0]["scaleX"] = json!(0);
        assert!(validate(root.path(), &bad).is_err());
        bad = document.clone();
        bad["layers"]
            .as_array_mut()
            .unwrap()
            .push(document["layers"][0].clone());
        assert!(validate(root.path(), &bad).is_err());
        assert!(request(root.path(),&json!({"operation":"save","name":"Bad dimensions","document":document,"image":picture(287)})).is_err());
        let output = root.path().join("export.png");
        let export =
            json!({"operation":"export","path":output,"document":document,"image":picture(288)});
        request(root.path(), &export).unwrap();
        assert_eq!(image::open(&output).unwrap().width(), 288);
        let link = root.path().join("link.png");
        std::os::unix::fs::symlink(&output, &link).unwrap();
        let mut bad = export.clone();
        bad["path"] = json!(link);
        assert!(request(root.path(), &bad).is_err());
        bad["path"] = json!(root.path().join("config.json"));
        assert!(request(root.path(), &bad).is_err());
    }
}
