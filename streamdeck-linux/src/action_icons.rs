//! Small, bounded thumbnails for the native action library.
use anyhow::{Context, Result, ensure};
use eframe::egui;
use image::{DynamicImage, ImageDecoder, ImageFormat};
use resvg::usvg::{ImageKind, Options, Tree};
use std::{
    fs::OpenOptions,
    io::{Cursor, Read},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    sync::{Arc, Mutex},
};

const MAX_BYTES: u64 = 2 * 1024 * 1024;
const SIDE: u32 = 64;

pub fn load(root: &Path, icon: &str) -> Result<egui::ColorImage> {
    ensure!(!icon.is_empty(), "No icon declared");
    let root = root.canonicalize()?;
    let mut last = None;
    for suffix in ["", ".svg", ".png", ".jpg", ".jpeg", ".webp"] {
        let path = root.join(format!("{icon}{suffix}"));
        if !path.exists() {
            continue;
        }
        let result = (|| {
            let path = path.canonicalize()?;
            ensure!(
                path.starts_with(&root),
                "Action icon escapes its plugin folder"
            );
            let file = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
                .open(&path)?;
            let metadata = file.metadata()?;
            ensure!(
                metadata.is_file() && metadata.len() <= MAX_BYTES,
                "Icon is not a bounded regular file"
            );
            let mut bytes = Vec::new();
            file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
            ensure!(bytes.len() as u64 <= MAX_BYTES, "Icon exceeds 2 MiB");
            decode(
                &bytes,
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("svg")),
            )
        })();
        match result {
            Ok(image) => return Ok(image),
            Err(error) => last = Some(error),
        }
    }
    Err(last.unwrap_or_else(|| anyhow::anyhow!("Action icon was not found")))
}

pub fn png(root: &Path, icon: &str) -> Result<Vec<u8>> {
    let thumbnail = load(root, icon)?;
    let bytes: Vec<u8> = thumbnail
        .pixels
        .iter()
        .flat_map(|pixel| pixel.to_srgba_unmultiplied())
        .collect();
    let image =
        image::RgbaImage::from_raw(thumbnail.size[0] as u32, thumbnail.size[1] as u32, bytes)
            .context("Invalid action icon dimensions")?;
    let mut encoded = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image).write_to(&mut encoded, image::ImageFormat::Png)?;
    Ok(encoded.into_inner())
}

fn raster(bytes: &[u8]) -> Result<DynamicImage> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader.decode()?)
}

/// Shared embedded-image policy for thumbnails, display assets and crops.
pub(crate) fn parse_svg(bytes: &[u8], mut options: Options<'_>) -> Result<Tree> {
    const MAX_IMAGES: usize = 16;
    const MAX_DECODED_BYTES: u64 = 64 * 1024 * 1024;

    ensure!(
        !bytes.starts_with(&[0x1f, 0x8b]),
        "Compressed SVGZ is unsupported"
    );
    let xml = std::str::from_utf8(bytes).context("SVG must be UTF-8")?;
    let budget = Arc::new(Mutex::new((0, MAX_DECODED_BYTES, None)));
    let resolver_budget = budget.clone();
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    options.image_href_resolver.resolve_data = Box::new(move |mime, data, _| {
        let mut budget = resolver_budget.lock().unwrap();
        if budget.2.is_some() {
            return None;
        }
        let image = (|| -> Result<ImageKind> {
            ensure!(
                !mime.eq_ignore_ascii_case("image/svg+xml"),
                "Nested SVG images are unsupported"
            );
            ensure!(budget.0 < MAX_IMAGES, "SVG exceeds 16 embedded images");
            budget.0 += 1;

            let mut reader =
                image::ImageReader::new(Cursor::new(data.as_slice())).with_guessed_format()?;
            ensure!(
                matches!(
                    reader.format(),
                    Some(
                        ImageFormat::Png
                            | ImageFormat::Jpeg
                            | ImageFormat::Gif
                            | ImageFormat::WebP
                            | ImageFormat::Bmp
                    )
                ),
                "Unsupported embedded raster image"
            );
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(8192);
            limits.max_image_height = Some(8192);
            limits.max_alloc = Some(MAX_DECODED_BYTES);
            reader.limits(limits.clone());
            let mut decoder = reader.into_decoder()?;
            let (width, height) = decoder.dimensions();
            let pixels = u64::from(width) * u64::from(height);
            ensure!(
                pixels <= 16 * 1024 * 1024,
                "Embedded image exceeds 16 megapixels"
            );
            let decoded_bytes = decoder.total_bytes().max(pixels * 4);
            ensure!(
                decoded_bytes <= budget.1,
                "SVG exceeds 64 MiB of decoded embedded images"
            );
            // Bound decoder allocations to the remaining SVG budget plus modest
            // scratch headroom, without double-charging `decoder.total_bytes()`.
            limits.max_alloc = Some(budget.1.saturating_add(4 * 1024 * 1024));
            decoder.set_limits(limits)?;
            budget.1 -= decoded_bytes;
            let image = DynamicImage::from_decoder(decoder)?;
            let mut png = Cursor::new(Vec::new());
            image.write_to(&mut png, ImageFormat::Png)?;
            Ok(ImageKind::PNG(Arc::new(png.into_inner())))
        })();
        match image {
            Ok(image) => Some(image),
            Err(error) => {
                budget.2 = Some(error);
                None
            }
        }
    });
    let tree = Tree::from_str(xml, &options);
    if let Some(error) = budget.lock().unwrap().2.take() {
        return Err(error);
    }
    Ok(tree?)
}

fn decode(bytes: &[u8], svg: bool) -> Result<egui::ColorImage> {
    if svg {
        let tree = parse_svg(bytes, Options::default())?;
        let size = tree.size();
        let scale = SIDE as f32 / size.width().max(size.height());
        let mut pixels =
            resvg::tiny_skia::Pixmap::new(SIDE, SIDE).context("Icon allocation failed")?;
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(
                (SIDE as f32 - size.width() * scale) / 2.0,
                (SIDE as f32 - size.height() * scale) / 2.0,
            ),
            &mut pixels.as_mut(),
        );
        return Ok(egui::ColorImage::from_rgba_premultiplied(
            [SIDE as usize, SIDE as usize],
            pixels.data(),
        ));
    }
    let image = raster(bytes)?.thumbnail(SIDE, SIDE).to_rgba8();
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    use base64::{Engine, engine::general_purpose::STANDARD};

    #[test]
    fn svg_thumbnail_bounds_embedded_images_and_rejects_svgz() {
        assert!(
            decode(&[0x1f, 0x8b], true)
                .unwrap_err()
                .to_string()
                .contains("SVGZ")
        );

        let render = |mime: &str, bytes: &[u8], count: usize| {
            let href = STANDARD.encode(bytes);
            let image =
                format!(r#"<image href="data:{mime};base64,{href}" width="4" height="4"/>"#);
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4">{}</svg>"#,
                image.repeat(count)
            );
            decode(svg.as_bytes(), true)
        };
        assert!(
            render(
                "image/svg+xml",
                br#"<svg xmlns="http://www.w3.org/2000/svg"/>"#,
                1
            )
            .unwrap_err()
            .to_string()
            .contains("Nested SVG")
        );
        let mut png = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(image::RgbImage::from_pixel(4, 4, image::Rgb([255, 0, 0])))
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        assert_eq!(
            render("image/png", png.get_ref(), 16).unwrap().pixels[0],
            egui::Color32::RED
        );
        assert!(
            render("image/png", png.get_ref(), 17)
                .unwrap_err()
                .to_string()
                .contains("16 embedded")
        );
        png = Cursor::new(Vec::new());
        DynamicImage::ImageLuma8(image::GrayImage::new(8193, 1))
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        assert!(render("image/png", png.get_ref(), 1).is_err());
    }

    use std::fs;
    #[test]
    fn svg_embedded_images_share_one_decoded_byte_budget() {
        let mut mid = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image::RgbaImage::new(3000, 3000))
            .write_to(&mut mid, ImageFormat::Png)
            .unwrap();
        let over_half = STANDARD.encode(mid.into_inner());
        let single_over_half = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4">
                <image href="data:image/png;base64,{over_half}" width="4" height="4"/>
            </svg>"#
        );
        // 3000x3000 RGBA is ~34.3 MiB: must fit inside the 64 MiB budget without double-charging.
        assert!(decode(single_over_half.as_bytes(), true).is_ok());

        let mut png = Cursor::new(Vec::new());
        DynamicImage::ImageLuma8(image::GrayImage::new(4096, 4096))
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let large = STANDARD.encode(png.into_inner());
        let mut png = Cursor::new(Vec::new());
        DynamicImage::ImageLuma8(image::GrayImage::new(1, 1))
            .write_to(&mut png, ImageFormat::Png)
            .unwrap();
        let small = STANDARD.encode(png.into_inner());
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4">
                <image href="data:image/png;base64,{large}" width="2" height="2"/>
                <image href="data:image/png;base64,{small}" x="2" width="2" height="2"/>
            </svg>"#
        );
        assert!(
            decode(svg.as_bytes(), true)
                .unwrap_err()
                .to_string()
                .contains("64 MiB")
        );
    }

    #[test]
    fn extensionless_svg_thumbnail_preserves_transparency_and_geometry() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("icon.svg"), br##"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="100" height="50" fill="#ff0000"/></svg>"##).unwrap();
        let icon = load(root.path(), "icon").unwrap();
        assert_eq!(icon.size, [64, 64]);
        assert_eq!(icon.pixels[0].a(), 0);
        assert_eq!(icon.pixels[32 * 64 + 32], egui::Color32::RED);
    }
    #[test]
    fn webp_library_thumbnail_preserves_transparency() {
        let root = tempfile::tempdir().unwrap();
        image::RgbaImage::from_pixel(16, 8, image::Rgba([220, 30, 50, 128]))
            .save(root.path().join("action.icon.webp"))
            .unwrap();
        let icon = load(root.path(), "action.icon").unwrap();
        assert_eq!(icon.size, [64, 32]);
        assert_eq!(icon.pixels[0].a(), 128);
    }

    #[test]
    fn icon_paths_cannot_read_outside_the_plugin_or_special_files() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 255, 0, 255]))
            .save(outside.path().join("icon.png"))
            .unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("icon.png"),
            root.path().join("escape.png"),
        )
        .unwrap();
        assert!(load(root.path(), "escape.png").is_err());
        assert!(
            load(
                root.path(),
                outside.path().join("icon.png").to_str().unwrap()
            )
            .is_err()
        );
        fs::create_dir(root.path().join("directory.png")).unwrap();
        assert!(load(root.path(), "directory.png").is_err());
    }
    #[test]
    fn raster_thumbnail_and_limits() {
        let root = tempfile::tempdir().unwrap();
        image::RgbaImage::from_pixel(120, 60, image::Rgba([0, 255, 0, 128]))
            .save(root.path().join("icon.png"))
            .unwrap();
        let icon = load(root.path(), "icon").unwrap();
        assert_eq!(icon.size, [64, 32]);
        assert_eq!(icon.pixels[0].a(), 128);
        image::GrayImage::new(4097, 1)
            .save(root.path().join("wide.png"))
            .unwrap();
        assert!(load(root.path(), "wide.png").is_err());
        fs::write(
            root.path().join("large.svg"),
            vec![b' '; MAX_BYTES as usize + 1],
        )
        .unwrap();
        assert!(load(root.path(), "large.svg").is_err());
    }
}
