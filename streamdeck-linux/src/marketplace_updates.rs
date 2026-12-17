//! Read-only public catalog lookup. Account sessions and package installation stay separate.
use anyhow::{Context, Result, ensure};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    io::Read,
    time::{Duration, Instant},
};
use uuid::Uuid;

const GATEWAY: &str = "https://mp-gateway.elgato.com";
const MAX_RESPONSE: u64 = 2 * 1024 * 1024;

#[derive(Clone, Serialize)]
pub struct Installed {
    pub id: String,
    pub name: String,
    pub version: String,
}
#[derive(Default, Serialize)]
pub struct State {
    pub busy: bool,
    pub checked_at: Option<u64>,
    pub error: Option<String>,
    pub plugins: Vec<Entry>,
}
#[derive(Serialize)]
pub struct Entry {
    #[serde(flatten)]
    pub installed: Installed,
    pub status: String,
    pub latest: Option<String>,
    pub url: Option<String>,
    pub minimum_app_version: Option<String>,
    pub platforms: Vec<String>,
    pub error: Option<String>,
}
impl Entry {
    fn new(installed: Installed) -> Self {
        Self {
            installed,
            status: "not_listed".into(),
            latest: None,
            url: None,
            minimum_app_version: None,
            platforms: vec![],
            error: None,
        }
    }
}

pub fn check(installed: Vec<Installed>, running: impl Fn() -> bool) -> Result<Vec<Entry>> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(concat!("Deckforge/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .build()?;
    let deadline = Instant::now() + Duration::from_secs(90);
    discover(installed, |path, body| {
        ensure!(running(), "Update check cancelled");
        let remaining = deadline.saturating_duration_since(Instant::now());
        ensure!(!remaining.is_zero(), "Update check timed out. Try again.");
        let url = format!("{GATEWAY}{path}");
        let request = match body {
            Some(body) => client
                .post(url)
                .header("Content-Type", "application/json")
                .body(serde_json::to_vec(&body)?),
            None => client.get(url),
        };
        let response = request
            .timeout(remaining.min(Duration::from_secs(12)))
            .send()
            .map_err(|_| {
                anyhow::anyhow!("Cannot reach Marketplace. Check your connection and retry.")
            })?;
        ensure!(
            response.status().is_success(),
            "Marketplace catalog returned HTTP {}",
            response.status().as_u16()
        );
        ensure!(
            response.content_length().is_none_or(|n| n <= MAX_RESPONSE),
            "Marketplace catalog response is too large"
        );
        let mut bytes = Vec::new();
        response
            .take(MAX_RESPONSE + 1)
            .read_to_end(&mut bytes)
            .context("Could not read Marketplace catalog")?;
        ensure!(
            bytes.len() as u64 <= MAX_RESPONSE,
            "Marketplace catalog response is too large"
        );
        serde_json::from_slice(&bytes).context("Invalid Marketplace catalog response")
    })
}

fn discover(
    installed: Vec<Installed>,
    mut fetch: impl FnMut(&str, Option<Value>) -> Result<Value>,
) -> Result<Vec<Entry>> {
    ensure!(
        installed.len() <= 256,
        "Check supports up to 256 installed plugins"
    );
    if installed.is_empty() {
        return Ok(vec![]);
    }
    let mut entries: Vec<_> = installed.into_iter().map(Entry::new).collect();
    let ids: Vec<_> = entries
        .iter()
        .filter(|e| valid_id(&e.installed.id))
        .map(|e| json!({"extension":"Plugins","streamdeckid":e.installed.id}))
        .collect();
    let mappings = if ids.is_empty() {
        json!({"collection":[]})
    } else {
        fetch("/streamdeckid/mapping", Some(json!({"streamdeckids":ids})))?
    };
    let mappings = mappings["collection"]
        .as_array()
        .context("Marketplace mapping collection missing")?;
    ensure!(
        mappings.len() <= 1024,
        "Marketplace returned too many mappings"
    );
    // Several installed instances may share a product. Fetch each detail only once.
    let mut products: HashMap<Uuid, std::result::Result<Value, String>> = HashMap::new();
    for entry in &mut entries {
        let result = (|| -> Result<()> {
            ensure!(
                valid_id(&entry.installed.id),
                "Plugin ID cannot be looked up"
            );
            let matches: Vec<_> = mappings
                .iter()
                .filter(|m| m["streamdeckid"] == entry.installed.id && m["extension"] == "Plugins")
                .collect();
            if matches.is_empty() {
                return Ok(());
            }
            ensure!(
                matches.len() == 1,
                "Marketplace returned ambiguous plugin matches"
            );
            let mapping = matches[0];
            let product_id = uuid(mapping, "product_id")?;
            let variant_id = uuid(mapping, "variant_id")?;
            let product = products.entry(product_id).or_insert_with(|| {
                fetch(&format!("/products/{product_id}"), None).map_err(|e| e.to_string())
            });
            let product = product.as_ref().map_err(|e| anyhow::anyhow!("{e}"))?;
            read_product(entry, product, product_id, variant_id)
        })();
        if let Err(error) = result {
            entry.status = "error".into();
            entry.error = Some(error.to_string());
        }
    }
    Ok(entries)
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 256
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}
fn uuid(value: &Value, key: &str) -> Result<Uuid> {
    value[key]
        .as_str()
        .and_then(|s| s.parse().ok())
        .context("Marketplace product identity is invalid")
}
fn read_product(
    entry: &mut Entry,
    product: &Value,
    product_id: Uuid,
    variant_id: Uuid,
) -> Result<()> {
    ensure!(
        uuid(product, "id")? == product_id
            && product["extension_name"] == "Plugins"
            && product["application_name"] == "Stream Deck",
        "Marketplace product identity does not match"
    );
    let variants = product["variants"]
        .as_array()
        .context("Marketplace variants missing")?;
    let matches: Vec<_> = variants
        .iter()
        .filter(|v| uuid(v, "id").ok() == Some(variant_id))
        .collect();
    ensure!(
        matches.len() == 1,
        "Marketplace variant is missing or ambiguous"
    );
    let variant = matches[0];
    let latest = variant["latest_version_number"]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() <= 64)
        .context("Marketplace latest version missing")?;
    let release = variant["versions"]
        .as_array()
        .context("Marketplace versions missing")?
        .iter()
        .find(|v| v["version_number"] == latest && v["status"] == "published")
        .context("Marketplace latest release is not published")?;
    let slug = product["slug"]
        .as_str()
        .context("Marketplace product link missing")?;
    ensure!(
        slug.len() <= 300
            && slug.ends_with(&product_id.to_string())
            && slug.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'),
        "Marketplace product link is invalid"
    );
    entry.status = match crate::plugin_version::comparison(&entry.installed.version, latest) {
        "upgrade" => "update_available",
        "same" => "current",
        "downgrade" => "ahead",
        _ => "unknown_version",
    }
    .into();
    entry.latest = Some(latest.into());
    entry.url = Some(format!("https://marketplace.elgato.com/product/{slug}"));
    entry.minimum_app_version = release["min_app_version"]
        .as_str()
        .filter(|s| s.len() <= 64)
        .map(str::to_owned);
    entry.platforms = release["os_versions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            v["name"]
                .as_str()
                .filter(|s| s.len() <= 64)
                .map(str::to_owned)
        })
        .take(16)
        .collect();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const PRODUCT: &str = "35615969-830f-45c9-ba0a-1a295bba7fec";
    const VARIANT: &str = "a097de85-9739-4660-a2cd-f81d140b068f";
    fn installed(id: &str, version: &str) -> Installed {
        Installed {
            id: id.into(),
            name: id.into(),
            version: version.into(),
        }
    }
    fn mapping(id: &str) -> Value {
        json!({"extension":"Plugins","streamdeckid":id,"product_id":PRODUCT,"variant_id":VARIANT})
    }
    fn product() -> Value {
        json!({"id":PRODUCT,"extension_name":"Plugins","application_name":"Stream Deck",
            "slug":format!("obs-studio-{PRODUCT}"),"variants":[{"id":VARIANT,"latest_version_number":"3.0.3.31",
            "versions":[{"version_number":"999","status":"rejected"},{"version_number":"3.0.3.31",
            "status":"published","min_app_version":"6.9","os_versions":[{"name":"windows"},{"name":"mac"}]}]}]})
    }
    #[test]
    fn maps_exact_ids_ignores_unrelated_results_and_compares_published_versions() {
        let mut calls = vec![];
        let rows = discover(vec![installed("com.elgato.obsstudio","3.0.0"), installed("local.plugin","1")], |path, body| {
            calls.push(path.to_owned());
            if path == "/streamdeckid/mapping" {
                assert_eq!(body.unwrap(), json!({"streamdeckids":[{"extension":"Plugins","streamdeckid":"com.elgato.obsstudio"},{"extension":"Plugins","streamdeckid":"local.plugin"}]}));
                Ok(json!({"collection":[mapping("com.elgato.obsstudio"),mapping("unrelated.plugin")]}))
            } else { assert_eq!(path,format!("/products/{PRODUCT}")); Ok(product()) }
        }).unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(rows[0].status, "update_available");
        assert_eq!(rows[0].latest.as_deref(), Some("3.0.3.31"));
        assert_eq!(rows[0].platforms, vec!["windows", "mac"]);
        assert!(
            rows[0]
                .url
                .as_ref()
                .unwrap()
                .starts_with("https://marketplace.elgato.com/product/")
        );
        assert_eq!(rows[1].status, "not_listed");
        assert!(rows[1].url.is_none());
    }
    #[test]
    fn duplicate_instances_share_fetch_and_keep_individual_versions() {
        let mut count = 0;
        let rows = discover(
            vec![
                installed("same.plugin", "3.0.3.31"),
                installed("same.plugin", "4"),
                installed("same.plugin", "custom"),
            ],
            |path, _| {
                count += 1;
                Ok(if path.ends_with("mapping") {
                    json!({"collection":[mapping("same.plugin")]})
                } else {
                    product()
                })
            },
        )
        .unwrap();
        assert_eq!(count, 2);
        assert_eq!(
            rows.iter().map(|r| r.status.as_str()).collect::<Vec<_>>(),
            ["current", "ahead", "unknown_version"]
        );
    }
    #[test]
    fn malformed_or_ambiguous_catalog_never_reports_current_or_a_link() {
        for kind in [
            "duplicate",
            "identity",
            "variant",
            "unpublished",
            "url",
            "network",
        ] {
            let rows = discover(vec![installed("test.plugin", "3.0.3.31")], |path, _| {
                if path.ends_with("mapping") {
                    let mut maps = vec![mapping("test.plugin")];
                    if kind == "duplicate" {
                        maps.push(mapping("test.plugin"));
                    }
                    return Ok(json!({"collection":maps}));
                }
                let mut p = product();
                match kind {
                    "identity" => p["id"] = json!(Uuid::nil()),
                    "variant" => p["variants"][0]["id"] = json!(Uuid::nil()),
                    "unpublished" => p["variants"][0]["latest_version_number"] = json!("999"),
                    "url" => p["slug"] = json!(format!("../../?x={PRODUCT}")),
                    "network" => anyhow::bail!("offline"),
                    _ => {}
                }
                Ok(p)
            })
            .unwrap();
            assert_eq!(rows[0].status, "error", "{kind}");
            assert!(rows[0].url.is_none(), "{kind}");
        }
        assert!(discover(vec![installed("test.plugin", "1")], |_, _| Ok(json!({}))).is_err());
    }
    #[test]
    fn empty_or_invalid_inventory_does_not_contact_catalog() {
        assert!(
            discover(vec![], |_, _| panic!("network"))
                .unwrap()
                .is_empty()
        );
        let rows = discover(vec![installed("../bad?token=secret", "1")], |_, _| {
            panic!("network")
        })
        .unwrap();
        assert_eq!(rows[0].status, "error");
    }
    #[test]
    #[ignore = "Explicit anonymous public catalog acceptance; no account or installation"]
    fn live_catalog_mapping_and_versions() {
        let rows = check(
            vec![
                installed("com.elgato.obsstudio", "0"),
                installed("io.viaduct.generate-random", "1.3.0.0"),
            ],
            || true,
        )
        .unwrap();
        assert_eq!(rows.len(), 2);
        for row in rows {
            assert!(row.error.is_none(), "{:?}", row.error);
            assert!(row.latest.is_some());
            assert!(row.url.is_some());
        }
    }
}
