//! Pack IO is outside the host mutex; choosing an asset uses normal appearance Save.
use super::*;
#[derive(Clone, Serialize)]
pub(super) struct PendingReview {
    id: String,
    review: crate::icon_pack::Review,
    applying: bool,
    #[serde(skip)]
    _source_owner: Option<Arc<tempfile::TempDir>>,
}
impl Controller {
    pub fn icon_composer(&self, request: &Value) -> Result<Value> {
        let state = {
            let host = self.shared.lock().unwrap();
            anyhow::ensure!(host.running, "Deckforge is shutting down");
            host.state_path
                .parent()
                .context("State directory missing")?
                .to_owned()
        };
        crate::icon_composer::request(&state, request)
    }

    pub fn icon_packs(&self, request: &Value) -> Result<Value> {
        self.icon_packs_owned(request, None)
    }
    /// Keep a downloaded source alive until the host-owned review is resolved.
    pub(super) fn icon_packs_owned(
        &self,
        request: &Value,
        source_owner: Option<Arc<tempfile::TempDir>>,
    ) -> Result<Value> {
        let (destination, reference) = {
            let host = self.shared.lock().unwrap();
            anyhow::ensure!(host.running, "Deckforge is shutting down");
            (
                host.state_path
                    .parent()
                    .context("State directory missing")?
                    .join("icon-packs"),
                host.reference_app.clone(),
            )
        };
        let text = |key: &str| {
            request[key]
                .as_str()
                .with_context(|| format!("Icon pack {key} missing"))
        };
        match text("operation")? {
            operation @ ("open" | "import") => {
                let result = crate::icon_pack::open_or_review(
                    Path::new(text("path")?),
                    &destination,
                    reference.as_deref(),
                )?;
                if let crate::icon_pack::OpenResult::Review { review } = &result
                    && operation == "open"
                {
                    let mut host = self.shared.lock().unwrap();
                    anyhow::ensure!(
                        host.pending_icon_pack_review.is_none(),
                        "Review or cancel the pending icon pack change first"
                    );
                    host.pending_icon_pack_review = Some(PendingReview {
                        id: uuid::Uuid::new_v4().to_string(),
                        review: review.clone(),
                        applying: false,
                        _source_owner: source_owner,
                    });
                }
                Ok(serde_json::to_value(result)?)
            }
            "resolve_open" => {
                let id = text("id")?;
                let apply = request["apply"]
                    .as_bool()
                    .context("Icon pack decision missing")?;
                let review = {
                    let mut host = self.shared.lock().unwrap();
                    let pending = host
                        .pending_icon_pack_review
                        .as_mut()
                        .context("No icon pack change is pending")?;
                    anyhow::ensure!(
                        pending.id == id,
                        "Icon pack review changed; use the current review"
                    );
                    anyhow::ensure!(
                        !pending.applying,
                        "Icon pack replacement is already being applied"
                    );
                    if !apply {
                        host.pending_icon_pack_review = None;
                        return Ok(Value::Null);
                    }
                    pending.applying = true;
                    pending.review.clone()
                };
                let result = crate::icon_pack::apply(&destination, &review, reference.as_deref());
                let mut host = self.shared.lock().unwrap();
                if result.is_ok() {
                    host.pending_icon_pack_review = None;
                } else if let Some(pending) = host.pending_icon_pack_review.as_mut() {
                    pending.applying = false;
                }
                Ok(serde_json::to_value(result?)?)
            }
            "list" => Ok(serde_json::to_value(crate::icon_pack::catalog(
                &destination,
                reference.as_deref(),
            )?)?),
            "install" => Ok(serde_json::to_value(crate::icon_pack::install(
                Path::new(text("path")?),
                &destination,
                reference.as_deref(),
            )?)?),
            "asset" => Ok(json!(crate::icon_pack::selected_asset(
                &destination,
                text("id")?,
                text("path")?,
                text("revision")?,
                reference.as_deref()
            )?)),
            "thumbnail" => Ok(json!(crate::icon_pack::thumbnail(
                &destination,
                text("id")?,
                text("path")?,
                reference.as_deref(),
                Some(text("revision")?)
            )?)),
            "animation_preview" => Ok(json!(crate::icon_pack::animation_preview(
                &destination,
                text("id")?,
                text("path")?,
                reference.as_deref(),
                text("revision")?
            )?)),
            "hide" => {
                crate::icon_pack::hide(
                    &destination,
                    text("id")?,
                    text("revision")?,
                    request["expected_hidden"]
                        .as_bool()
                        .context("Previous visibility missing")?,
                    request["hidden"].as_bool().context("Visibility missing")?,
                    reference.as_deref(),
                )?;
                Ok(Value::Null)
            }
            "remove" => Ok(json!(crate::icon_pack::remove(
                &destination,
                text("id")?,
                text("revision")?,
                reference.as_deref()
            )?)),
            "review" => Ok(json!(crate::icon_pack::review(
                &destination,
                text("id")?,
                Path::new(text("path")?),
                reference.as_deref()
            )?)),
            "review_restore" => Ok(json!(crate::icon_pack::review_restore(
                &destination,
                text("token")?,
                reference.as_deref()
            )?)),
            "apply" => {
                let review: crate::icon_pack::Review =
                    serde_json::from_value(request["review"].clone())?;
                Ok(json!(crate::icon_pack::apply(
                    &destination,
                    &review,
                    reference.as_deref()
                )?))
            }
            _ => bail!("Unknown icon pack operation"),
        }
    }
}
