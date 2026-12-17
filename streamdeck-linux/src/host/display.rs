//! Resolve plugin-owned layout/image resources once at the display boundary.
use super::*;
use std::os::unix::fs::OpenOptionsExt;

// Keep manifest lookup and profile export aligned, preserving the established
// PNG/JPEG/SVG precedence for ambiguous extensionless asset names.
pub(super) const IMAGE_SUFFIXES: &[&str] = &[
    "", ".png", ".jpg", ".svg", ".gif", ".jpeg", ".webp", ".apng",
];

pub(super) fn load_layout(root: Option<&Path>, name: &str) -> Result<Value> {
    let layout = if name.starts_with('$') {
        crate::layout::builtin(name)?
    } else {
        let path = safe_file(root.context("Custom layout has no installed plugin")?, name)?;
        serde_json::from_slice(&read_layout_file(&path)?)?
    };
    crate::layout::validate(&layout)?;
    Ok(layout)
}

fn read_layout_file(path: &Path) -> Result<Vec<u8>> {
    const LIMIT: u64 = 1024 * 1024;
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)?;
    let metadata = file.metadata()?;
    anyhow::ensure!(metadata.is_file(), "Layout must be a regular file");
    anyhow::ensure!(metadata.len() <= LIMIT, "Layout JSON exceeds 1 MiB");
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(file, LIMIT + 1), &mut bytes)?;
    anyhow::ensure!(bytes.len() as u64 <= LIMIT, "Layout JSON exceeds 1 MiB");
    Ok(bytes)
}

pub(super) fn load_display_image(root: Option<&Path>, source: &str) -> Result<DynamicImage> {
    if let Some(root) = root {
        return load_image(root, source);
    }
    anyhow::ensure!(
        inline_svg(source).is_some() || source.starts_with("data:image/"),
        "Filesystem image has no installed plugin"
    );
    // The inline branches of image_bytes do not use a resource directory.
    load_image(Path::new(""), source)
}

pub(super) fn feedback_cache_key(key: &str) -> String {
    format!("feedback:{key}")
}

pub(super) fn dial_image(
    renderer: &Renderer,
    slot: &mut Slot,
    root: Option<&Path>,
    actions: &[Action],
    defaults: &crate::global_fonts::Preferences,
) -> Result<DynamicImage> {
    let background = encoder_assets::image(slot, encoder_assets::BACKGROUND).cloned();
    dial_image_on(renderer, slot, root, actions, background.as_ref(), defaults)
}
pub(super) fn dial_image_on(
    renderer: &Renderer,
    slot: &mut Slot,
    root: Option<&Path>,
    actions: &[Action],
    background: Option<&DynamicImage>,
    defaults: &crate::global_fonts::Preferences,
) -> Result<DynamicImage> {
    if slot.layout_cache.is_none() {
        slot.layout_cache = Some(load_layout(root, &slot.layout)?);
    }
    let layout = slot.layout_cache.as_ref().unwrap();
    anyhow::ensure!(
        (slot.controller == "Neo") == (layout["controller"] == "Neo"),
        "Feedback layout controller does not match action controller"
    );
    let mut images = HashMap::new();
    if let Some(background) = &slot.background {
        images.insert("icon".to_owned(), background.clone());
    }
    if slot.controller == "Encoder"
        && !appearance::custom_image(slot)
        && !slot
            .appearances
            .get(&slot.state)
            .is_some_and(|s| s.image_reset)
        && let Some(icon) = encoder_assets::image(slot, encoder_assets::ICON)
    {
        images.insert("icon".into(), icon.clone());
    }
    for item in crate::layout::resolved_items(layout, &slot.feedback)? {
        if item["type"] != "pixmap" {
            continue;
        }
        let key = item["key"].as_str().context("Pixmap key missing")?;
        if key == "icon" && appearance::custom_image(slot) {
            continue;
        }
        let cache_key = feedback_cache_key(key);
        let (width, height) = crate::layout::canvas_size(layout);
        let [_, _, width, height] = crate::layout::rect_in(&item, width, height)?;
        if let Some(source) = item["value"].as_str() {
            if source.is_empty() {
                images.remove(key);
                continue;
            }
            let inline = inline_svg(source).is_some() || source.starts_with("data:image/");
            if root.is_none() && !inline {
                slot.image_cache.remove(&cache_key);
                images.remove(key);
                slot.display_warnings.push(format!(
                    "Layout image {source:.160} for {key} unavailable: Filesystem image has no installed plugin"
                ));
                continue;
            }
            if slot
                .image_cache
                .get(&cache_key)
                .is_none_or(|(cached, image)| {
                    cached != source || image.width() != width || image.height() != height
                })
            {
                let image = match load_display_image(root, source) {
                    Ok(image) => image,
                    Err(error) => {
                        let label = if inline_svg(source).is_some() {
                            "inline SVG".to_owned()
                        } else if source.starts_with("data:") {
                            "image data URL".to_owned()
                        } else {
                            format!("{source:.160}")
                        };
                        slot.display_warnings.push(format!("Layout image {label} for {key} unavailable: {error}; displaying that item blank"));
                        DynamicImage::ImageRgba8(image::RgbaImage::new(1, 1))
                    }
                };
                // Cache the same resample the renderer would draw, rather than
                // retaining a megapixel source for a tiny fixed layout rectangle.
                let image =
                    image.resize_exact(width, height, image::imageops::FilterType::Triangle);
                slot.image_cache
                    .insert(cache_key.clone(), (source.to_owned(), image));
            }
            if let Some((_, image)) = slot.image_cache.get(&cache_key) {
                images.insert(key.to_owned(), image.clone());
            }
        }
    }
    let mut feedback = slot.feedback.clone();
    if let Some(title) = slot
        .appearances
        .get(&slot.state)
        .and_then(|s| s.user_title.as_ref())
    {
        merge_feedback(&mut feedback["title"], &json!(title));
    }
    if slot.controller == "Encoder" && slot.raw["Encoder"]["IconVisible"] == false {
        merge_feedback(&mut feedback["icon"], &json!({"enabled":false}));
    }
    if slot.controller == "Encoder" && !appearance::explicit_style(slot, actions) {
        merge_feedback(
            &mut feedback["title"],
            &json!({"color":defaults.dials.title_color}),
        );
        if !defaults.dials.show_title {
            merge_feedback(&mut feedback["title"], &json!({"enabled":false}));
        }
    }
    let style = appearance::explicit_style(slot, actions)
        .then(|| appearance::style(slot, actions, defaults));
    renderer.dial_layout_on(
        &slot.title,
        &feedback,
        layout,
        &images,
        style.as_ref(),
        background,
    )
}

/// SDK scalar shorthand changes an item's value without erasing its properties.
pub(super) fn merge_feedback(current: &mut Value, update: &Value) {
    if let Some(properties) = update.as_object() {
        if !current.is_object() {
            let old = std::mem::replace(current, json!({}));
            if !old.is_null() {
                current["value"] = old;
            }
        }
        for (key, value) in properties {
            if matches!(key.as_str(), "font" | "range") && value.is_object() {
                if !current[key].is_object() {
                    current[key] = json!({});
                }
                current[key]
                    .as_object_mut()
                    .unwrap()
                    .extend(value.as_object().unwrap().clone());
            } else {
                current[key] = value.clone();
            }
        }
    } else if current.is_object() {
        current["value"] = update.clone();
    } else {
        *current = update.clone();
    }
}

pub(super) fn decode_image(data: &[u8], svg: bool) -> Result<DynamicImage> {
    if !svg {
        let dimensions = image::ImageReader::new(Cursor::new(data))
            .with_guessed_format()?
            .into_dimensions()?;
        anyhow::ensure!(
            u64::from(dimensions.0) * u64::from(dimensions.1) <= 16 * 1024 * 1024,
            "Action image exceeds 16 megapixels"
        );
        let mut reader = image::ImageReader::new(Cursor::new(data)).with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(64 * 1024 * 1024);
        reader.limits(limits);
        return Ok(cache_pixels(reader.decode()?));
    }
    let mut options = resvg::usvg::Options::default();
    // usvg defaults to an exact Windows family name. If absent, its fallback
    // can select a symbol font instead of a readable system text family.
    static FONTS: std::sync::OnceLock<Arc<resvg::usvg::fontdb::Database>> =
        std::sync::OnceLock::new();
    options.fontdb = FONTS
        .get_or_init(|| {
            let mut db = resvg::usvg::fontdb::Database::new();
            db.load_system_fonts();
            Arc::new(db)
        })
        .clone();
    options.font_family = options
        .fontdb
        .family_name(&resvg::usvg::fontdb::Family::SansSerif)
        .to_owned();
    let tree = crate::action_icons::parse_svg(data, options)?;
    let size = tree.size();
    let scale = (2048.0 / size.width().max(size.height())).min(1.0);
    let width = (size.width() * scale).ceil().max(1.) as u32;
    let height = (size.height() * scale).ceil().max(1.) as u32;
    let mut pixmap =
        resvg::tiny_skia::Pixmap::new(width, height).context("SVG canvas too large")?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let mut rgba = pixmap.take();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = pixel[3] as u16;
        for channel in &mut pixel[..3] {
            *channel = (*channel as u16 * 255)
                .checked_div(alpha)
                .unwrap_or(0)
                .min(255) as u8;
        }
    }
    Ok(cache_pixels(DynamicImage::ImageRgba8(
        image::RgbaImage::from_raw(width, height, rgba).context("Invalid SVG pixel buffer")?,
    )))
}

/// Source bytes stay unchanged in their archive/store; serialized render caches
/// remain below image_serde's 12 MiB Base64 limit, even for incompressible pixels.
fn cache_pixels(image: DynamicImage) -> DynamicImage {
    if image.width() > 1024 || image.height() > 1024 {
        image.thumbnail(1024, 1024)
    } else {
        image
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_svg_shares_embedded_image_limits() {
        assert!(
            decode_image(&[0x1f, 0x8b], true)
                .unwrap_err()
                .to_string()
                .contains("SVGZ")
        );
        let nested = STANDARD.encode(br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#);
        let svg = |mime: &str, data: &str| {
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><image href="data:{mime};base64,{data}" width="4" height="4"/></svg>"#
            )
        };
        assert!(
            decode_image(svg("image/svg+xml", &nested).as_bytes(), true)
                .unwrap_err()
                .to_string()
                .contains("Nested SVG")
        );
        let mut png = Cursor::new(Vec::new());
        DynamicImage::ImageLuma8(image::GrayImage::new(1, 8193))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        assert!(
            decode_image(
                svg("image/png", &STANDARD.encode(png.into_inner())).as_bytes(),
                true
            )
            .is_err()
        );
    }

    #[test]
    fn feedback_rejects_cwd_paths_without_plugin_even_after_a_rooted_load() {
        let root = tempfile::tempdir().unwrap();
        let mut host = super::super::tests::fixture(root.path());
        host.actions[0].controllers.push("Encoder".into());
        host.assign("Encoder", 0, "test.action").unwrap();
        let mut slot = host
            .slots
            .iter()
            .find(|s| s.controller == "Encoder")
            .unwrap()
            .clone();
        let source = "assets/deckforge.svg";
        slot.layout_cache = Some(json!({"id":"cwd","items":[
            {"key":"canvas","type":"pixmap","rect":[0,0,200,100],"value":source}
        ]}));
        let cwd = std::env::current_dir().unwrap();
        assert!(load_image(&cwd, source).is_ok());
        dial_image(
            &host.renderer,
            &mut slot,
            Some(&cwd),
            &host.actions,
            &host.font_preferences,
        )
        .unwrap();
        assert!(slot.image_cache.contains_key(&feedback_cache_key("canvas")));
        dial_image(
            &host.renderer,
            &mut slot,
            None,
            &host.actions,
            &host.font_preferences,
        )
        .unwrap();
        assert!(!slot.image_cache.contains_key(&feedback_cache_key("canvas")));
        assert!(
            slot.display_warnings
                .iter()
                .any(|warning| warning.contains("no installed plugin"))
        );
        assert!(load_display_image(None, "data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='3'%20height='4'/%3E").is_ok());
    }

    #[test]
    fn layout_read_rejects_fifo_and_oversized_regular_file() {
        let root = tempfile::tempdir().unwrap();
        let fifo = root.path().join("fifo");
        let cpath = std::ffi::CString::new(fifo.as_os_str().as_encoded_bytes()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(cpath.as_ptr(), 0o600) }, 0);
        assert!(
            read_layout_file(&fifo)
                .unwrap_err()
                .to_string()
                .contains("regular file")
        );
        let oversized = root.path().join("layout.json");
        fs::File::create(&oversized)
            .unwrap()
            .set_len(1024 * 1024 + 1)
            .unwrap();
        assert!(
            read_layout_file(&oversized)
                .unwrap_err()
                .to_string()
                .contains("1 MiB")
        );
    }

    #[test]
    fn inline_svg_loads_without_files_and_keeps_decode_boundaries() {
        let root = tempfile::tempdir().unwrap();
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="3"><rect width="4" height="3" fill="red"/></svg>"#;
        for prefix in [
            String::new(),
            "\u{feff} \n<?xml version=\"1.0\"?>\n".into(),
            format!("<!--{}-->", "x".repeat(1024)),
        ] {
            let image = load_image(root.path(), &format!("{prefix}{svg}"))
                .unwrap()
                .to_rgba8();
            assert_eq!(image.dimensions(), (4, 3));
            assert_eq!(image.get_pixel(1, 1).0, [255, 0, 0, 255]);
        }
        assert!(load_image(root.path(), "<svg>broken").is_err());
        assert!(load_image(root.path(), "<html></html>").is_err());
        assert!(
            image_bytes(
                root.path(),
                &format!("<svg>{}</svg>", " ".repeat(8 * 1024 * 1024))
            )
            .is_err()
        );
        // SVG external references retain the decoder's existing no-file resolver.
        fs::write(root.path().join("secret.svg"), svg).unwrap();
        let external = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="3"><image href="file://{}" width="4" height="3"/></svg>"#,
            root.path().join("secret.svg").display()
        );
        let image = load_image(root.path(), &external).unwrap().to_rgba8();
        assert!(image.pixels().all(|p| p.0[3] == 0));
    }

    #[test]
    fn svg_unspecified_font_uses_readable_generic_fallback() {
        let bare = br#"<svg xmlns="http://www.w3.org/2000/svg" width="232" height="50"><text x="4" y="30" font-size="20" fill="white">Changed local track</text></svg>"#;
        let explicit = br#"<svg xmlns="http://www.w3.org/2000/svg" width="232" height="50" font-family="sans-serif"><text x="4" y="30" font-size="20" fill="white">Changed local track</text></svg>"#;
        let actual = decode_image(bare, true).unwrap().to_rgba8();
        let expected = decode_image(explicit, true).unwrap().to_rgba8();
        assert!(actual.pixels().any(|pixel| pixel[3] > 0));
        assert!(
            actual == expected,
            "Unspecified SVG font did not resolve to the generic sans-serif face"
        );
    }

    #[test]
    fn feedback_item_names_cannot_replace_internal_encoder_assets() {
        let root = tempfile::tempdir().unwrap();
        let mut host = super::super::tests::fixture(root.path());
        host.actions[0].controllers.push("Encoder".into());
        host.assign("Encoder", 0, "test.action").unwrap();
        let mut slot = host
            .slots
            .iter()
            .find(|s| s.controller == "Encoder")
            .unwrap()
            .clone();
        slot.image_cache.clear();
        slot.layout_cache = Some(
            json!({"id":"arbitrary-key","items":[{"key":encoder_assets::BACKGROUND,"type":"pixmap","rect":[0,0,20,20],"value":"<svg xmlns='http://www.w3.org/2000/svg' width='20' height='20'><rect width='20' height='20' fill='red'/></svg>"}]}),
        );
        let first = dial_image(
            &host.renderer,
            &mut slot,
            Some(root.path()),
            &host.actions,
            &host.font_preferences,
        )
        .unwrap()
        .to_rgba8();
        let second = dial_image(
            &host.renderer,
            &mut slot,
            Some(root.path()),
            &host.actions,
            &host.font_preferences,
        )
        .unwrap()
        .to_rgba8();
        assert!(
            first == second,
            "Feedback item collided with encoder background cache"
        );
        assert_eq!(second.get_pixel(199, 99).0, [0, 0, 0, 255]);
    }
    #[test]
    fn layout_pixmap_cache_keeps_display_sized_pixels_and_preserves_rendering() {
        let root = tempfile::tempdir().unwrap();
        let mut host = super::super::tests::fixture(root.path());
        host.actions[0].controllers.push("Encoder".into());
        host.assign("Encoder", 0, "test.action").unwrap();
        let mut slot = host
            .slots
            .iter()
            .find(|s| s.controller == "Encoder")
            .unwrap()
            .clone();
        let source = DynamicImage::ImageRgba8(image::RgbaImage::from_fn(1024, 1024, |x, y| {
            image::Rgba([(x % 256) as u8, (y % 256) as u8, 170, ((x + y) % 256) as u8])
        }));
        let path = root.path().join("large.png");
        source.save(&path).unwrap();
        let original = fs::read(&path).unwrap();
        let layout = json!({"id":"small-items","items":(0..6).map(|i|json!({"key":format!("image-{i}"),"type":"pixmap","rect":[i*20,0,20,100],"value":"large.png"})).collect::<Vec<_>>()});
        let images = (0..6)
            .map(|i| (format!("image-{i}"), source.clone()))
            .collect();
        let expected = host
            .renderer
            .dial_layout("", &json!({}), &layout, &images)
            .unwrap()
            .to_rgba8();
        slot.image_cache.clear();
        slot.layout_cache = Some(layout);
        let actual = dial_image(
            &host.renderer,
            &mut slot,
            Some(root.path()),
            &host.actions,
            &host.font_preferences,
        )
        .unwrap()
        .to_rgba8();
        assert_eq!(actual, expected, "Sizing the cache changed visible pixels");
        let bytes: usize = slot
            .image_cache
            .values()
            .map(|(_, image)| image.as_bytes().len())
            .sum();
        assert!(
            bytes <= 6 * 20 * 100 * 4,
            "Feedback cache retained {bytes} bytes for 12,000 displayed pixels"
        );
        assert_eq!(fs::read(path).unwrap(), original);
    }
    #[test]
    fn inline_neo_layout_uses_its_action_canvas() {
        let root = tempfile::tempdir().unwrap();
        let mut host = super::super::tests::fixture(root.path());
        host.model = Model::Neo;
        host.actions[0].controllers.push("Neo".into());
        host.slots[0].model = Model::Neo;
        host.slots[0].controller = "Neo".into();
        host.slots[0].layout = "$Neo".into();
        host.library = Library::for_model(host.slots.clone(), &host.device, host.model);
        let context = host.slots[0].context.clone();
        host.plugin_message(0, json!({"event":"setFeedbackLayout","context":context,"payload":{"layout":{"id":"inline-neo","items":[{"key":"canvas","type":"pixmap","rect":[0,0,232,50],"background":"#ff0000"}]}}})).unwrap();
        let mut slot = host.slot_any(&context).unwrap().clone();
        let image = dial_image(
            &host.renderer,
            &mut slot,
            Some(root.path()),
            &host.actions,
            &host.font_preferences,
        )
        .unwrap();
        assert_eq!((image.width(), image.height()), (232, 50));
        assert_eq!(image.to_rgb8().get_pixel(231, 49).0, [255, 0, 0]);
        assert_eq!(slot.layout_cache.as_ref().unwrap()["controller"], "Neo");
        host.plugin_message(0, json!({"event":"setFeedback","context":context,"payload":{"canvas":r#"<svg xmlns="http://www.w3.org/2000/svg" width="232" height="50"><rect width="232" height="50" fill="blue"/></svg>"#}})).unwrap();
        let mut slot = host.slot_any(&context).unwrap().clone();
        let image = dial_image(
            &host.renderer,
            &mut slot,
            Some(root.path()),
            &host.actions,
            &host.font_preferences,
        )
        .unwrap();
        assert_eq!(image.to_rgb8().get_pixel(231, 49).0, [0, 0, 255]);
    }

    #[test]
    fn inline_layouts_render_atomically_and_stay_runtime_only() {
        let root = tempfile::tempdir().unwrap();
        let mut host = super::super::tests::fixture(root.path());
        host.actions[0].controllers.push("Encoder".into());
        host.assign("Encoder", 0, "test.action").unwrap();
        let context = host
            .slots
            .iter()
            .find(|s| s.controller == "Encoder")
            .unwrap()
            .context
            .clone();
        let fallback = host.slot_any(&context).unwrap().layout.clone();
        let definition = json!({"id":"inline-fixture","items":[
            {"key":"canvas","type":"pixmap","rect":[0,0,200,100],"background":"#ff0000"}
        ]});
        host.plugin_message(
            0,
            json!({"event":"setFeedbackLayout","context":context,"payload":{"layout":definition}}),
        )
        .unwrap();
        let mut slot = host.slot_any(&context).unwrap().clone();
        let image = dial_image(
            &host.renderer,
            &mut slot,
            Some(root.path()),
            &host.actions,
            &host.font_preferences,
        )
        .unwrap()
        .to_rgb8();
        assert_eq!(image.get_pixel(100, 50).0, [255, 0, 0]);
        assert_eq!(slot.layout, fallback);
        assert_eq!(slot.layout_cache.as_ref(), Some(&definition));
        let saved = serde_json::to_value(&slot).unwrap();
        assert_eq!(saved["layout"], fallback);
        assert!(!saved.to_string().contains("inline-fixture"));

        host.plugin_message(0, json!({"event":"setFeedback","context":context,"payload":{"canvas":{"background":"#0000ff"}}})).unwrap();
        let mut slot = host.slot_any(&context).unwrap().clone();
        assert_eq!(
            dial_image(
                &host.renderer,
                &mut slot,
                Some(root.path()),
                &host.actions,
                &host.font_preferences
            )
            .unwrap()
            .to_rgb8()
            .get_pixel(100, 50)
            .0,
            [0, 0, 255]
        );
        let mut duplicate = definition.clone();
        duplicate["items"]
            .as_array_mut()
            .unwrap()
            .push(definition["items"][0].clone());
        let mut wrong_controller = definition.clone();
        wrong_controller["controller"] = json!("Neo");
        wrong_controller["items"][0]["rect"] = json!([0, 0, 200, 50]);
        let mut oversized = definition.clone();
        oversized["extra"] = json!("x".repeat(1024 * 1024));
        for invalid in [
            Value::Null,
            json!(42),
            json!([]),
            duplicate,
            wrong_controller,
            oversized,
        ] {
            assert!(host.plugin_message(0,json!({"event":"setFeedbackLayout","context":context,"payload":{"layout":invalid}})).is_err());
            assert_eq!(
                host.slot_any(&context).unwrap().layout_cache.as_ref(),
                Some(&definition)
            );
            assert_eq!(
                host.slot_any(&context).unwrap().feedback["canvas"]["background"],
                "#0000ff"
            );
        }
        host.plugin_message(
            0,
            json!({"event":"setFeedbackLayout","context":context,"payload":{"layout":"$X1"}}),
        )
        .unwrap();
        let slot = host.slot_any(&context).unwrap();
        assert_eq!(slot.layout, "$X1");
        assert_eq!(
            slot.layout_cache.as_ref(),
            Some(&crate::layout::builtin("$X1").unwrap())
        );
    }
    #[test]
    fn feedback_shorthand_preserves_custom_range_and_style() {
        let mut value = json!({"value":40,"range":{"min":-50,"max":50},"bar_fill_c":"red"});
        merge_feedback(&mut value, &json!(12));
        assert_eq!(value["value"], 12);
        assert_eq!(value["range"]["min"], -50);
        assert_eq!(value["bar_fill_c"], "red");
        merge_feedback(&mut value, &json!({"range":{"max":100}}));
        assert_eq!(value["range"], json!({"min":-50,"max":100}));
        assert_eq!(value["value"], 12);
    }
    #[test]
    fn webp_preserves_alpha_and_enforces_image_limits() {
        fn webp(width: u32, height: u32) -> Vec<u8> {
            let pixels =
                image::RgbaImage::from_pixel(width, height, image::Rgba([220, 30, 50, 128]));
            let mut bytes = Vec::new();
            image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
                .encode(&pixels, width, height, image::ExtendedColorType::Rgba8)
                .unwrap();
            bytes
        }
        let bytes = webp(4, 3);
        let decoded = decode_image(&bytes, false).unwrap().to_rgba8();
        assert_eq!(decoded.dimensions(), (4, 3));
        assert_eq!(decoded.get_pixel(2, 1).0, [220, 30, 50, 128]);
        assert!(decode_image(&bytes[..bytes.len() / 2], false).is_err());
        // Small compressed input must not bypass the shared allocation/dimension guard.
        assert!(decode_image(&webp(8193, 1), false).is_err());
    }

    #[test]
    fn svg_alpha_is_unpremultiplied_and_data_urls_decode() {
        let image=decode_image(br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="8"><rect width="10" height="8" fill="red" opacity="0.5"/></svg>"#,true).unwrap().to_rgba8();
        let pixel = image.get_pixel(5, 4);
        assert_eq!(pixel[0], 255);
        assert!((126..=129).contains(&pixel[3]));
        let image=load_image(Path::new("."),"data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='3'%20height='4'/%3E").unwrap();
        assert_eq!((image.width(), image.height()), (3, 4));
    }
}
