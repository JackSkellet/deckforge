//! Bounded, immutable frames for animated key artwork. Playback clocks live in the host.
use anyhow::{Context, Result, ensure};
use image::{AnimationDecoder, DynamicImage, ImageDecoder};
use std::{io::Cursor, time::Duration};

const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_FRAMES: usize = 1024;
#[derive(serde::Serialize)]
pub struct PreviewFrame {
    pub image: String,
    pub delay_ms: u64,
}
#[derive(serde::Serialize)]
pub struct Preview {
    pub frames: Vec<PreviewFrame>,
    pub cycles: Option<u32>,
}
pub struct Clip {
    frames: Vec<DynamicImage>,
    ends: Vec<Duration>,
    period: Duration,
    pub bytes: usize,
    cycles: Option<u32>,
}
impl Clip {
    /// Library previews use small PNG frames, never full-size source images in WebKit.
    pub fn preview(&self) -> Result<Preview> {
        use base64::Engine;
        let mut frames = Vec::with_capacity(self.frames.len());
        let mut previous = Duration::ZERO;
        let mut encoded_bytes = 0usize;
        for (image, end) in self.frames.iter().zip(&self.ends) {
            let mut bytes = Cursor::new(Vec::new());
            image
                .thumbnail(64, 64)
                .write_to(&mut bytes, image::ImageFormat::Png)?;
            let image = format!(
                "data:image/png;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes.get_ref())
            );
            encoded_bytes += image.len();
            ensure!(
                encoded_bytes <= 4 * 1024 * 1024,
                "Animated preview exceeds 4 MiB"
            );
            let delay_ms = u64::try_from((*end - previous).as_nanos().div_ceil(1_000_000))?;
            frames.push(PreviewFrame { image, delay_ms });
            previous = *end;
        }
        Ok(Preview {
            frames,
            cycles: self.cycles,
        })
    }
    pub fn decode(data: &[u8]) -> Result<Option<Self>> {
        if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
            Self::input_limit(data)?;
            let cycles = match gif::Decoder::new(Cursor::new(data))?.repeat() {
                gif::Repeat::Infinite => None,
                gif::Repeat::Finite(n) => Some(u32::from(n).max(1)),
            };
            let mut decoder = image::codecs::gif::GifDecoder::new(Cursor::new(data))?;
            let dimensions = decoder.dimensions();
            decoder.set_limits(Self::limits())?;
            Self::collect(
                dimensions,
                cycles,
                decoder.into_frames().map(|f| Ok(f?)),
                false,
            )
        } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
            let mut decoder = image_webp::WebPDecoder::new(Cursor::new(data))?;
            if !decoder.is_animated() {
                return Ok(None);
            }
            Self::input_limit(data)?;
            let dimensions = decoder.dimensions();
            Self::dimensions(dimensions)?;
            let count = decoder.num_frames();
            Self::work_limit(dimensions, count as usize)?;
            decoder.set_memory_limit(64 * 1024 * 1024);
            // Match transparent key artwork and the existing WebP background reader.
            decoder.set_background_color([0, 0, 0, 0])?;
            let cycles = match decoder.loop_count() {
                image_webp::LoopCount::Forever => None,
                image_webp::LoopCount::Times(n) => Some(u32::from(n.get())),
            };
            let frames = (0..count).map(|_| {
                let mut bytes =
                    vec![0; decoder.output_buffer_size().context("WebP size overflow")?];
                let delay = decoder.read_frame(&mut bytes)?;
                let (w, h) = dimensions;
                let image = if decoder.has_alpha() {
                    image::RgbaImage::from_raw(w, h, bytes).context("Invalid WebP RGBA frame")?
                } else {
                    DynamicImage::ImageRgb8(
                        image::RgbImage::from_raw(w, h, bytes).context("Invalid WebP RGB frame")?,
                    )
                    .into_rgba8()
                };
                Ok(image::Frame::from_parts(
                    image,
                    0,
                    0,
                    image::Delay::from_numer_denom_ms(delay, 1),
                ))
            });
            Self::collect(dimensions, cycles, frames, true)
        } else if data.starts_with(b"\x89PNG\r\n\x1a\n") {
            let decoder =
                image::codecs::png::PngDecoder::with_limits(Cursor::new(data), Self::limits())?;
            if !decoder.is_apng()? {
                return Ok(None);
            }
            Self::input_limit(data)?;
            let dimensions = decoder.dimensions();
            let decoder = decoder.apng()?;
            let cycles = match decoder.loop_count() {
                image::metadata::LoopCount::Infinite => None,
                image::metadata::LoopCount::Finite(n) => Some(n.get()),
            };
            Self::collect(
                dimensions,
                cycles,
                decoder.into_frames().map(|f| Ok(f?)),
                true,
            )
        } else {
            Ok(None)
        }
    }
    fn input_limit(data: &[u8]) -> Result<()> {
        ensure!(
            data.len() <= 8 * 1024 * 1024,
            "Animated icon exceeds 8 MiB input limit"
        );
        Ok(())
    }
    fn limits() -> image::Limits {
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(64 * 1024 * 1024);
        limits
    }
    fn dimensions((width, height): (u32, u32)) -> Result<()> {
        ensure!(
            width > 0
                && height > 0
                && width <= 8192
                && height <= 8192
                && u64::from(width) * u64::from(height) <= 16 * 1024 * 1024,
            "Animated icon exceeds image dimensions or 16 megapixels"
        );
        Ok(())
    }
    fn work_limit((width, height): (u32, u32), count: usize) -> Result<()> {
        ensure!(count <= MAX_FRAMES, "Animated icon exceeds 1024 frames");
        ensure!(
            u64::from(width) * u64::from(height) * count as u64 <= 64 * 1024 * 1024,
            "Animated icon exceeds 64 megapixels of decoded frame work"
        );
        Ok(())
    }
    fn collect(
        dimensions: (u32, u32),
        cycles: Option<u32>,
        decoded: impl Iterator<Item = Result<image::Frame>>,
        keep_single_frame: bool,
    ) -> Result<Option<Self>> {
        Self::dimensions(dimensions)?;
        let mut frames = Vec::new();
        let mut ends = Vec::new();
        let mut bytes = 0usize;
        let mut period = Duration::ZERO;
        for frame in decoded {
            Self::work_limit(dimensions, frames.len() + 1)?;
            let frame = frame?;
            let (numerator, denominator) = frame.delay().numer_denom_ms();
            let delay =
                Duration::from_nanos(u64::from(numerator) * 1_000_000 / u64::from(denominator))
                    .max(Duration::from_millis(25));
            let image = DynamicImage::ImageRgba8(frame.into_buffer());
            let image = if image.width() > 256 || image.height() > 256 {
                image.thumbnail(256, 256)
            } else {
                image
            };
            bytes = bytes
                .checked_add(image.as_bytes().len())
                .context("Animated icon size overflow")?;
            ensure!(
                bytes <= MAX_BYTES,
                "Animated icon exceeds 32 MiB retained frames"
            );
            period = period
                .checked_add(delay)
                .context("Animated icon duration overflow")?;
            frames.push(image);
            ends.push(period);
        }
        ensure!(!frames.is_empty(), "Animation has no frames");
        // APNG may have a separate still poster even with only one animation frame.
        if frames.len() == 1 && !keep_single_frame {
            return Ok(None);
        }
        Ok(Some(Self {
            frames,
            ends,
            period,
            bytes,
            cycles,
        }))
    }
    pub fn frame(&self, elapsed: Duration) -> &DynamicImage {
        &self.frames[self.index(elapsed)]
    }
    pub fn frame_index(&self, elapsed: Duration) -> usize {
        self.index(elapsed)
    }
    fn index(&self, elapsed: Duration) -> usize {
        if self.finished(elapsed) {
            return self.frames.len() - 1;
        }
        let phase = elapsed.as_nanos() % self.period.as_nanos();
        self.ends.partition_point(|end| end.as_nanos() <= phase)
    }
    fn finished(&self, elapsed: Duration) -> bool {
        self.cycles
            .is_some_and(|cycles| elapsed.as_nanos() >= self.period.as_nanos() * u128::from(cycles))
    }
    pub fn next_in(&self, elapsed: Duration) -> Option<Duration> {
        if self.finished(elapsed) {
            return None;
        }
        let phase = elapsed.as_nanos() % self.period.as_nanos();
        Some(Duration::from_nanos(
            (self.ends[self.index(elapsed)].as_nanos() - phase) as u64,
        ))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub fn gif() -> Vec<u8> {
        let mut data = Vec::new();
        {
            let mut encoder = image::codecs::gif::GifEncoder::new(&mut data);
            encoder
                .set_repeat(image::codecs::gif::Repeat::Infinite)
                .unwrap();
            for (color, delay) in [([255, 0, 0, 255], 40), ([0, 0, 255, 255], 80)] {
                encoder
                    .encode_frame(image::Frame::from_parts(
                        image::RgbaImage::from_pixel(4, 4, image::Rgba(color)),
                        0,
                        0,
                        image::Delay::from_numer_denom_ms(delay, 1),
                    ))
                    .unwrap();
            }
        }
        data
    }
    #[test]
    fn frame_boundaries_loop_and_keep_nonuniform_delays() {
        let clip = Clip::decode(&gif()).unwrap().unwrap();
        assert_eq!(
            clip.frame(Duration::from_millis(39))
                .to_rgba8()
                .get_pixel(0, 0)[0],
            255
        );
        assert_eq!(
            clip.frame(Duration::from_millis(40))
                .to_rgba8()
                .get_pixel(0, 0)[2],
            255
        );
        assert_eq!(
            clip.next_in(Duration::from_millis(40)),
            Some(Duration::from_millis(80))
        );
        assert_eq!(
            clip.frame(Duration::from_millis(120))
                .to_rgba8()
                .get_pixel(0, 0)[0],
            255
        );
        assert_eq!(clip.bytes, 128);
    }
    #[test]
    fn library_preview_keeps_timing_loops_and_bounded_png_pixels() {
        use base64::Engine;
        let preview = Clip::decode(&crate::background_movie::tests::fixture_size(2, 512, 256))
            .unwrap()
            .unwrap()
            .preview()
            .unwrap();
        assert_eq!(preview.cycles, Some(2));
        assert_eq!(
            preview
                .frames
                .iter()
                .map(|f| f.delay_ms)
                .collect::<Vec<_>>(),
            [40, 80, 120]
        );
        let first = &preview.frames[0].image;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(first.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap();
        let image = image::load_from_memory(&bytes).unwrap();
        assert_eq!((image.width(), image.height()), (64, 32));
        assert_eq!(image.to_rgba8().get_pixel(0, 0).0, [255, 0, 0, 255]);
        let infinite = Clip::decode(&gif()).unwrap().unwrap().preview().unwrap();
        assert!(infinite.cycles.is_none());
    }
    #[test]
    fn library_preview_rejects_excessive_encoded_frames() {
        let mut seed = 1u32;
        let frames = (0..512).map(|_| {
            let pixels = image::RgbaImage::from_fn(64, 64, |_, _| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                image::Rgba([
                    (seed >> 24) as u8,
                    (seed >> 16) as u8,
                    (seed >> 8) as u8,
                    255,
                ])
            });
            Ok(image::Frame::from_parts(
                pixels,
                0,
                0,
                image::Delay::from_numer_denom_ms(40, 1),
            ))
        });
        let clip = Clip::collect((64, 64), None, frames, true)
            .unwrap()
            .unwrap();
        assert!(clip.preview().err().unwrap().to_string().contains("4 MiB"));
    }
    #[test]
    fn finite_cycles_stop_on_last_frame_and_short_frames_use_native_minimum() {
        for repeat in [gif::Repeat::Finite(0), gif::Repeat::Finite(2)] {
            let mut data = Vec::new();
            {
                let mut encoder =
                    gif::Encoder::new(&mut data, 1, 1, &[255, 0, 0, 0, 0, 255]).unwrap();
                encoder.set_repeat(repeat).unwrap();
                for index in [0, 1] {
                    let frame = gif::Frame {
                        width: 1,
                        height: 1,
                        delay: 0,
                        buffer: std::borrow::Cow::Owned(vec![index]),
                        ..Default::default()
                    };
                    encoder.write_frame(&frame).unwrap();
                }
            }
            let clip = Clip::decode(&data).unwrap().unwrap();
            assert_eq!(
                clip.next_in(Duration::ZERO),
                Some(Duration::from_millis(25))
            );
            let cycles = if repeat == gif::Repeat::Finite(2) {
                2
            } else {
                1
            };
            let end = Duration::from_millis(50 * cycles);
            assert!(clip.next_in(end - Duration::from_nanos(1)).is_some());
            assert_eq!(clip.next_in(end), None);
            assert_eq!(
                clip.frame(end + Duration::from_secs(10))
                    .to_rgba8()
                    .get_pixel(0, 0)[2],
                255
            );
        }
    }
    #[test]
    fn disposal_and_partial_frames_keep_transparency() {
        let mut data = Vec::new();
        {
            let mut encoder =
                gif::Encoder::new(&mut data, 2, 1, &[255, 0, 0, 0, 0, 255, 0, 255, 0]).unwrap();
            for (left, width, buffer, dispose) in [
                (0, 2, vec![0, 0], gif::DisposalMethod::Keep),
                (0, 1, vec![1], gif::DisposalMethod::Background),
                (1, 1, vec![2], gif::DisposalMethod::Keep),
            ] {
                encoder
                    .write_frame(&gif::Frame {
                        left,
                        width,
                        height: 1,
                        delay: 4,
                        buffer: std::borrow::Cow::Owned(buffer),
                        dispose,
                        ..Default::default()
                    })
                    .unwrap();
            }
        }
        let clip = Clip::decode(&data).unwrap().unwrap();
        let middle = clip.frame(Duration::from_millis(40)).to_rgba8();
        assert_eq!(middle.get_pixel(0, 0).0, [0, 0, 255, 255]);
        assert_eq!(middle.get_pixel(1, 0).0, [255, 0, 0, 255]);
        let last = clip.frame(Duration::from_millis(80)).to_rgba8();
        assert_eq!(last.get_pixel(0, 0)[3], 0);
        assert_eq!(last.get_pixel(1, 0).0, [0, 255, 0, 255]);
    }
    #[test]
    fn rejects_excessive_frames_without_returning_a_truncated_clip() {
        let mut data = Vec::new();
        {
            let mut encoder = gif::Encoder::new(&mut data, 1, 1, &[255, 0, 0]).unwrap();
            for _ in 0..=MAX_FRAMES {
                encoder
                    .write_frame(&gif::Frame {
                        width: 1,
                        height: 1,
                        delay: 3,
                        buffer: std::borrow::Cow::Owned(vec![0]),
                        ..Default::default()
                    })
                    .unwrap();
            }
        }
        assert!(
            Clip::decode(&data)
                .err()
                .unwrap()
                .to_string()
                .contains("1024 frames")
        );
    }
    #[test]
    fn static_and_invalid_inputs_are_distinct() {
        assert!(Clip::decode(b"not a gif").unwrap().is_none());
        assert!(Clip::decode(b"GIF89a").is_err());
    }

    #[test]
    fn webp_composes_partial_frames_and_honors_finite_loops() {
        for loops in [0, 2] {
            let clip = Clip::decode(&crate::background_movie::tests::fixture(loops))
                .unwrap()
                .unwrap();
            assert_eq!(clip.ends, [40, 120, 240].map(Duration::from_millis));
            let first = clip.frame(Duration::ZERO).to_rgba8();
            assert_eq!(first.get_pixel(0, 0).0, [255, 0, 0, 255]);
            let second = clip.frame(Duration::from_millis(40)).to_rgba8();
            assert_eq!(second.get_pixel(0, 0).0, [126, 0, 127, 255]);
            assert_eq!(second.get_pixel(3, 3).0, [255, 0, 0, 255]);
            let third = clip.frame(Duration::from_millis(120)).to_rgba8();
            assert_eq!(third.get_pixel(0, 0)[3], 0);
            assert_eq!(third.get_pixel(3, 3).0, [0, 255, 0, 255]);
            assert_eq!(
                clip.next_in(Duration::from_millis(480)).is_none(),
                loops != 0
            );
            assert_eq!(
                clip.index(Duration::from_millis(480)),
                if loops == 0 { 0 } else { 2 }
            );
        }
    }

    #[test]
    fn apng_uses_animation_frames_excluding_the_default_poster() {
        let single = Clip::decode(include_bytes!(
            "../tests/fixtures/animation/single-poster.png"
        ))
        .unwrap()
        .unwrap();
        assert_eq!(single.frames.len(), 1);
        assert_eq!(
            single.frame(Duration::ZERO).to_rgba8().get_pixel(0, 0).0,
            [255, 0, 0, 255]
        );
        assert!(single.next_in(Duration::from_millis(40)).is_none());
        for (data, cycles) in [
            (
                include_bytes!("../tests/fixtures/animation/infinite.png").as_slice(),
                None,
            ),
            (
                include_bytes!("../tests/fixtures/animation/finite.png").as_slice(),
                Some(2),
            ),
            (
                include_bytes!("../tests/fixtures/animation/poster.png").as_slice(),
                Some(1),
            ),
        ] {
            let clip = Clip::decode(data).unwrap().unwrap();
            assert_eq!(clip.cycles, cycles);
            assert_eq!(clip.ends, [40, 120].map(Duration::from_millis));
            assert_eq!(
                clip.frame(Duration::ZERO).to_rgba8().get_pixel(0, 0).0,
                [255, 0, 0, 255]
            );
            assert_eq!(
                clip.frame(Duration::from_millis(40))
                    .to_rgba8()
                    .get_pixel(0, 0)
                    .0,
                [0, 0, 255, 255]
            );
            assert_eq!(
                clip.next_in(Duration::from_millis(240)).is_none(),
                cycles.is_some()
            );
        }
        let clip = Clip::decode(include_bytes!("../tests/fixtures/animation/disposal.png"))
            .unwrap()
            .unwrap();
        let third = clip.frame(Duration::from_millis(120)).to_rgba8();
        assert_eq!(third.get_pixel(0, 0).0, [0, 0, 0, 0]);
        assert_eq!(third.get_pixel(3, 3).0, [0, 255, 0, 255]);
    }

    #[test]
    fn new_formats_keep_stills_static_and_reject_invalid_or_oversized_animation() {
        for format in [image::ImageFormat::Png, image::ImageFormat::WebP] {
            let mut data = Cursor::new(Vec::new());
            DynamicImage::new_rgba8(2, 2)
                .write_to(&mut data, format)
                .unwrap();
            assert!(Clip::decode(data.get_ref()).unwrap().is_none());
        }
        assert!(Clip::decode(b"RIFF\0\0\0\0WEBP").is_err());
        assert!(Clip::decode(b"\x89PNG\r\n\x1a\n").is_err());
        let mut data = include_bytes!("../tests/fixtures/animation/infinite.png").to_vec();
        data.resize(8 * 1024 * 1024 + 1, 0);
        assert!(
            Clip::decode(&data)
                .err()
                .unwrap()
                .to_string()
                .contains("8 MiB")
        );
        let mut data = crate::background_movie::tests::fixture(0);
        // Extended header canvas width is u24 stored as width minus one.
        data[24..27].copy_from_slice(&[0, 32, 0]);
        assert!(Clip::decode(&data).is_err());
    }
}
