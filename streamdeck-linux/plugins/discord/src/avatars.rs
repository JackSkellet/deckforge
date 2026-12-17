//! Public Discord CDN images, normalized in memory. No authorization headers or disk cache.
use anyhow::{Context, Result, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Cursor,
    time::{Duration, Instant},
};

fn id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 20
        && value.bytes().all(|c| c.is_ascii_digit())
        && value.parse::<u64>().is_ok()
}
fn hash(value: &str) -> bool {
    let value = value.strip_prefix("a_").unwrap_or(value);
    value.len() == 32 && value.bytes().all(|c| c.is_ascii_hexdigit())
}
pub fn user_key(user: &Value) -> Option<String> {
    let uid = user["id"].as_str()?;
    if !id(uid) {
        return None;
    }
    if let Some(avatar) = user["avatar"].as_str().filter(|h| hash(h)) {
        return Some(format!("avatars/{uid}/{avatar}.png"));
    }
    let discriminator = user["discriminator"]
        .as_str()
        .and_then(|d| d.parse::<u64>().ok())
        .unwrap_or(0);
    let index = if discriminator == 0 {
        (uid.parse::<u64>().ok()? >> 22) % 6
    } else {
        discriminator % 5
    };
    Some(format!("embed/avatars/{index}.png"))
}
pub fn guild_key(guild: &Value) -> Option<String> {
    let gid = guild["id"].as_str()?;
    if !id(gid) {
        return None;
    }
    if let Some(icon) = guild["icon"].as_str().filter(|h| hash(h)) {
        return Some(format!("icons/{gid}/{icon}.png"));
    }
    let url = reqwest::Url::parse(guild["icon_url"].as_str()?).ok()?;
    if url.scheme() != "https"
        || url.host_str() != Some("cdn.discordapp.com")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port_or_known_default() != Some(443)
    {
        return None;
    }
    let path = url.path().strip_prefix('/')?;
    let components: Vec<_> = path.split('/').collect();
    if components.len() != 3 || components[0] != "icons" || components[1] != gid {
        return None;
    }
    let (name, extension) = components[2].rsplit_once('.')?;
    if !hash(name) || !matches!(extension, "png" | "jpg" | "jpeg" | "webp" | "gif") {
        return None;
    }
    Some(format!("icons/{gid}/{name}.png"))
}
pub fn valid_key(key: &str) -> bool {
    let parts: Vec<_> = key.split('/').collect();
    match parts.as_slice() {
        ["avatars" | "icons", identifier, file] => {
            id(identifier) && file.strip_suffix(".png").is_some_and(hash)
        }
        ["embed", "avatars", file] => file
            .strip_suffix(".png")
            .is_some_and(|n| n.len() == 1 && matches!(n.as_bytes()[0], b'0'..=b'5')),
        _ => false,
    }
}
pub async fn load(client: &reqwest::Client, base: &str, key: &str) -> Result<String> {
    ensure!(valid_key(key), "Invalid avatar identity");
    let mut response = client
        .get(format!("{}/{key}?size=128", base.trim_end_matches('/')))
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .context("Avatar unavailable")?;
    ensure!(response.status().is_success(), "Avatar unavailable");
    ensure!(
        response.content_length().unwrap_or(0) <= 2 * 1024 * 1024,
        "Avatar exceeds size limit"
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= 2 * 1024 * 1024,
            "Avatar exceeds size limit"
        );
        bytes.extend_from_slice(&chunk);
    }
    tokio::task::spawn_blocking(move || normalize(&bytes)).await?
}
fn normalize(bytes: &[u8]) -> Result<String> {
    let reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let (width, height) = reader.into_dimensions()?;
    ensure!(
        width > 0 && height > 0 && width <= 1024 && height <= 1024,
        "Avatar dimensions exceed limit"
    );
    let image = image::load_from_memory(bytes)?.resize_to_fill(
        96,
        96,
        image::imageops::FilterType::Triangle,
    );
    let mut png = Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png)?;
    ensure!(
        png.get_ref().len() <= 128 * 1024,
        "Normalized avatar exceeds size limit"
    );
    Ok(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(png.into_inner())
    ))
}
#[derive(Default)]
pub struct Cache(BTreeMap<String, (Instant, Option<String>)>);
impl Cache {
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn image(&self, key: &str) -> Option<&str> {
        self.0.get(key)?.1.as_deref()
    }
    pub fn requests(&self, wanted: BTreeSet<String>) -> Vec<String> {
        wanted
            .into_iter()
            .take(64)
            .filter(|key| {
                self.0.get(key).is_none_or(|(at, image)| {
                    image.is_none() && at.elapsed() >= Duration::from_secs(60)
                })
            })
            .collect()
    }
    pub fn insert(&mut self, key: String, image: Option<String>) {
        if !self.0.contains_key(&key)
            && self.0.len() >= 64
            && let Some(oldest) = self
                .0
                .iter()
                .min_by_key(|(_, (at, _))| *at)
                .map(|(key, _)| key.clone())
        {
            self.0.remove(&oldest);
        }
        self.0.insert(key, (Instant::now(), image));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn identities_generate_only_public_cdn_paths_and_preserve_default_avatar_rules() {
        let hash = "a_0123456789abcdef0123456789abcdef";
        assert_eq!(
            user_key(&json!({"id":"123","avatar":hash})),
            Some(format!("avatars/123/{hash}.png"))
        );
        assert_eq!(
            user_key(&json!({"id":"20971520","discriminator":"0"})).as_deref(),
            Some("embed/avatars/5.png")
        );
        assert_eq!(
            user_key(&json!({"id":"123","discriminator":"0014"})).as_deref(),
            Some("embed/avatars/4.png")
        );
        assert!(user_key(&json!({"id":"../123","avatar":hash})).is_none());
        let key = format!("icons/123/{hash}.png");
        assert_eq!(
            guild_key(
                &json!({"id":"123","icon_url":format!("https://cdn.discordapp.com/icons/123/{hash}.webp?size=64")})
            ),
            Some(key)
        );
        for url in [
            format!("https://evil.test/icons/123/{hash}.png"),
            format!("http://cdn.discordapp.com/icons/123/{hash}.png"),
            format!("https://cdn.discordapp.com/icons/456/{hash}.png"),
            format!("https://user@cdn.discordapp.com/icons/123/{hash}.png"),
            format!("https://cdn.discordapp.com:444/icons/123/{hash}.png"),
        ] {
            assert!(guild_key(&json!({"id":"123","icon_url":url})).is_none());
        }
        for key in [
            "../secret",
            "avatars/1/../../secret.png",
            "embed/avatars/6.png",
            "https://cdn.discordapp.com/file.png",
        ] {
            assert!(!valid_key(key));
        }
    }
    pub fn fixture_png(width: u32, height: u32) -> Vec<u8> {
        let image = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            width,
            height,
            image::Rgba([40, 180, 120, 255]),
        ));
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }
    #[test]
    fn decoding_normalizes_pixels_and_rejects_svg_and_oversized_dimensions() {
        let uri = normalize(&fixture_png(20, 30)).unwrap();
        let bytes = STANDARD
            .decode(uri.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap();
        let decoded = image::load_from_memory(&bytes).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (96, 96));
        assert!(normalize(&fixture_png(1025, 1)).is_err());
        assert!(normalize(br#"<svg><image href="https://example.test"/></svg>"#).is_err());
    }
    #[tokio::test]
    async fn http_is_unauthenticated_bounded_and_rejects_redirects() {
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
        };
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", server.local_addr().unwrap());
        let peer = tokio::spawn(async move {
            for response in [0, 1, 2] {
                let (mut socket, _) = server.accept().await.unwrap();
                let mut request = Vec::new();
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    let mut b = [0; 1024];
                    let n = socket.read(&mut b).await.unwrap();
                    assert!(n > 0);
                    request.extend_from_slice(&b[..n]);
                }
                let request = String::from_utf8(request).unwrap().to_lowercase();
                assert!(request.starts_with("get /embed/avatars/0.png?size=128 "));
                assert!(!request.contains("authorization:") && !request.contains("cookie:"));
                match response {
                    0=>{let image=fixture_png(32,32);socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",image.len()).as_bytes()).await.unwrap();socket.write_all(&image).await.unwrap();},
                    1=>socket.write_all(b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/private\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await.unwrap(),
                    _=>socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2097153\r\nConnection: close\r\n\r\n").await.unwrap(),
                }
            }
        });
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        assert!(
            load(&client, &base, "embed/avatars/0.png")
                .await
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        assert!(load(&client, &base, "embed/avatars/0.png").await.is_err());
        assert!(load(&client, &base, "embed/avatars/0.png").await.is_err());
        peer.await.unwrap();
    }
    #[test]
    fn cache_is_bounded_and_failed_images_are_not_retried_each_frame() {
        let mut cache = Cache::default();
        cache.insert("failed".into(), None);
        assert!(cache.requests(BTreeSet::from(["failed".into()])).is_empty());
        for n in 0..100 {
            cache.insert(n.to_string(), Some("image".into()));
        }
        assert_eq!(cache.0.len(), 64);
        cache.clear();
        assert!(cache.0.is_empty());
    }
}
