//! Profile/page ownership and active-page projection. Contexts remain stable
//! while pages are hidden, so asynchronous plugin replies keep their owner.
use super::*;
use std::collections::{BTreeMap, HashSet};
use std::io::Write;

pub(super) const MAX_ACTION_STATES: u64 = 1024;
pub(super) const OPEN_FOLDER: &str = "com.elgato.streamdeck.profile.openchild";
pub(super) const BACK_FOLDER: &str = "com.elgato.streamdeck.profile.backtoparent";
pub(super) fn navigation_actions() -> Vec<Action> {
    [
        ("com.elgato.streamdeck.page.next", "Next page"),
        ("com.elgato.streamdeck.page.previous", "Previous page"),
        ("com.elgato.streamdeck.page.goto", "Go to page"),
        ("com.elgato.streamdeck.page.indicator", "Page indicator"),
        (BACK_FOLDER, "Back from folder"),
    ]
    .into_iter()
    .map(|(uuid, name)| Action {
        uuid: uuid.into(),
        name: name.into(),
        controllers: vec!["Keypad".into()],
        plugin: "deckforge.navigation".into(),
        raw: json!({"States":[{"Title":name}]}),
    })
    .chain(std::iter::once(Action {
        uuid: OPEN_FOLDER.into(),
        name: "Open folder".into(),
        controllers: vec!["Keypad".into()],
        plugin: "deckforge.navigation".into(),
        raw: json!({"States":[{"Title":"Folder"}]}),
    }))
    .collect()
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Page {
    pub id: String,
    pub name: String,
    pub slots: Vec<Slot>,
    pub raw: Value,
    pub source_manifest: Option<String>,
    #[serde(default)]
    pub asset_source: Option<transfer::AssetSource>,
    #[serde(default)]
    pub background_source: Option<transfer::AssetSource>,
    pub manifest_path: String,
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Profile {
    #[serde(default)]
    pub model: Model,
    pub id: String,
    pub name: String,
    pub device: String,
    pub pin_page: String,
    pub page_order: Vec<String>,
    pub pages: Vec<Page>,
    pub raw: Value,
    pub source: Option<PathBuf>,
    pub owner_plugin: Option<String>,
    #[serde(default)]
    pub readonly: bool,
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub(super) struct Library {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backup_source: Option<PathBuf>,
    pub profiles: Vec<Profile>,
    pub active_profile: String,
    pub active_page: String,
    #[serde(default)]
    pub folders: Vec<String>,
    #[serde(default)]
    pub previous: Option<(String, String)>,
    #[serde(default)]
    pub cursors: HashMap<String, String>,
    #[serde(default)]
    pub folder_paths: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub bundles: HashMap<String, HashMap<String, Option<String>>>,
}
pub(super) fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
pub(super) fn page_path(id: &str) -> String {
    format!(
        "Profiles/{}/manifest.json",
        profile::encoded_uuid(id).unwrap_or_else(|| id.into())
    )
}
fn page(name: &str) -> Page {
    let id = new_id();
    Page {
        id: id.clone(),
        name: name.into(),
        slots: vec![],
        raw: json!({"Controllers":[]}),
        source_manifest: None,
        background_source: None,
        asset_source: None,
        manifest_path: page_path(&id),
    }
}
fn native_profile(name: &str, device: &str, model: Model) -> Profile {
    let pins = page("Pinned actions");
    let first = page("Page 1");
    Profile {
        model,
        id: new_id(),
        name: name.into(),
        device: device.into(),
        pin_page: pins.id.clone(),
        page_order: vec![first.id.clone()],
        pages: vec![first, pins],
        raw: json!({"Name":name,"Version":"2.0"}),
        source: None,
        owner_plugin: None,
        readonly: false,
    }
}
fn valid_name(value: &Value) -> Result<String> {
    let name = value.as_str().context("Name must be text")?.trim();
    if name.is_empty() {
        bail!("Name cannot be empty");
    }
    Ok(name.into())
}

fn opens_page(slot: &Slot, page: &str) -> bool {
    slot.uuid == OPEN_FOLDER
        && slot.settings["ProfileUUID"]
            .as_str()
            .is_some_and(|id| profile::canonical_page_id(id) == page)
}

fn page_label(profile: &Profile, page: &Page) -> String {
    if !page.name.is_empty() {
        return page.name.clone();
    }
    if let Some(index) = profile.page_order.iter().position(|id| id == &page.id) {
        return format!("Page {}", index + 1);
    }
    for slot in profile.pages.iter().flat_map(|p| &p.slots) {
        if slot.uuid == OPEN_FOLDER
            && slot.settings["ProfileUUID"]
                .as_str()
                .is_some_and(|id| profile::canonical_page_id(id) == page.id)
            && !slot.title.is_empty()
        {
            return slot.title.clone();
        }
    }
    "Folder".into()
}
// Keep this host-only option in action metadata so profile export/import preserves it.
pub(super) fn pin_exclusions(slot: &Slot) -> Value {
    slot.raw
        .get("DeckforgePinExclusions")
        .filter(|v| v.is_array())
        .cloned()
        .unwrap_or_else(|| json!([]))
}

pub(super) fn remap_page_references(value: &mut Value, mapping: &HashMap<String, String>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                if key == "DeckforgePinExclusions" {
                    if let Some(ids) = value.as_array() {
                        *value = json!(
                            ids.iter()
                                .filter_map(|id| id.as_str().and_then(|id| mapping.get(id)))
                                .collect::<Vec<_>>()
                        );
                    }
                } else if key == "ProfileUUID"
                    && let Some(target) = value
                        .as_str()
                        .and_then(|v| mapping.get(&profile::canonical_page_id(v)))
                {
                    *value = json!(target);
                } else {
                    remap_page_references(value, mapping);
                }
            }
        }
        Value::Array(values) => {
            for value in values {
                remap_page_references(value, mapping);
            }
        }
        _ => {}
    }
}
fn renew_action_ids(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            if fields.contains_key("UUID") && fields.contains_key("ActionID") {
                fields.insert("ActionID".into(), json!(new_id()));
            }
            for value in fields.values_mut() {
                renew_action_ids(value);
            }
        }
        Value::Array(values) => {
            for value in values {
                renew_action_ids(value);
            }
        }
        _ => {}
    }
}

pub(super) fn duplicate_slot_identity(slot: &mut Slot, actions: &[Action]) -> Result<()> {
    let original = slot.clone();
    slot.children.clear();
    slot.context = new_id();
    renew_action_ids(&mut slot.raw);
    if slot.raw.as_object().is_some_and(|raw| !raw.is_empty()) {
        slot.raw["ActionID"] = json!(slot.context);
    }
    slot.hydrate_children(actions)?;
    // Raw archive tokens cannot represent runtime replacements or explicit
    // clears. The duplicated tree keeps the same positional structure.
    restore_resource_bindings(&original, slot);
    Ok(())
}

fn restore_resource_bindings(original: &Slot, duplicate: &mut Slot) {
    duplicate.resources = original.resources.clone();
    duplicate.asset_source = original.asset_source.clone();
    for (old_group, new_group) in original.children.iter().zip(&mut duplicate.children) {
        for (old, new) in old_group.iter().zip(new_group) {
            let context = new.context.clone();
            let child_id = new.child_id.clone();
            let action_id = new.raw.get("ActionID").cloned();
            let children = std::mem::take(&mut new.children);
            *new = old.clone();
            new.context = context;
            new.child_id = child_id;
            new.children = children;
            if let Some(id) = action_id {
                new.raw["ActionID"] = id;
            }
            restore_resource_bindings(old, new);
            new.sync_children_raw();
        }
    }
    duplicate.sync_children_raw();
}

pub(super) fn position_index(model: Model, controller: &str, column: u8, row: u8) -> Option<u8> {
    match controller {
        "Keypad" if column < model.columns() && row < model.rows() => {
            Some(row * model.columns() + column)
        }
        "Encoder" if column < model.encoder_columns() && row < model.encoder_rows() => {
            Some(row * model.encoder_columns() + column)
        }
        "Neo" if model == Model::Neo && column == 1 && row == 0 => Some(1),
        _ => None,
    }
}
pub(super) fn set_slot_model(slot: &mut Slot, model: Model) {
    slot.model = model;
    for child in slot.children.iter_mut().flatten() {
        child.index = slot.index;
        set_slot_model(child, model);
    }
}
fn restored_slot(item: profile::Slot, model: Model, index: u8) -> Result<Slot> {
    let state = item.raw["State"].as_u64().unwrap_or(0);
    anyhow::ensure!(
        state < 1024,
        "Saved raw action state exceeds supported state bound"
    );
    serde_json::from_value(json!({"model":model,"context":new_id(),"controller":item.controller,"index":index,"uuid":item.uuid,"name":item.raw["Name"].as_str().unwrap_or(&item.uuid),"settings":item.settings,"title":item.states[state as usize]["Title"].as_str().unwrap_or(""),"state":state,"feedback":{},"layout":if item.controller=="Neo" {"$Neo"} else {"$B1"},"states":item.states,"raw":item.raw,"background":null})).context("Restore profile control")
}

pub(super) fn copied_profile(
    original: &Profile,
    name: &str,
    actions: &[Action],
) -> Result<Profile> {
    let mut p = original.clone();
    p.id = new_id();
    p.name = name.to_owned();
    p.owner_plugin = None;
    p.readonly = false;
    let map: HashMap<_, _> = p.pages.iter().map(|p| (p.id.clone(), new_id())).collect();
    for page in &mut p.pages {
        page.id = map[&page.id].clone();
        page.manifest_path = page_path(&page.id);
        remap_page_references(&mut page.raw, &map);
        renew_action_ids(&mut page.raw);
        for slot in &mut page.slots {
            remap_page_references(&mut slot.settings, &map);
            remap_page_references(&mut slot.raw, &map);
            duplicate_slot_identity(slot, actions)?;
        }
    }
    p.pin_page = map[&p.pin_page].clone();
    p.page_order = p.page_order.iter().map(|id| map[id].clone()).collect();
    Ok(p)
}
impl Library {
    #[cfg(test)]
    pub fn legacy(slots: Vec<Slot>, device: &str) -> Self {
        Self::for_model(slots, device, Model::Plus)
    }
    pub fn for_model(mut slots: Vec<Slot>, device: &str, model: Model) -> Self {
        for slot in &mut slots {
            set_slot_model(slot, model);
        }
        let mut profile = native_profile("Default profile", device, model);
        profile.pages[0].slots = slots;
        Self {
            active_profile: profile.id.clone(),
            active_page: profile.page_order[0].clone(),
            profiles: vec![profile],
            ..Default::default()
        }
    }
    pub fn restore_models(&mut self) -> Result<()> {
        for profile in &mut self.profiles {
            let previous_model = profile.model;
            if let Some(model) = profile.raw["Device"]["Model"]
                .as_str()
                .and_then(Model::from_profile_model)
            {
                profile.model = model;
            }
            // Recover only a previously narrowed projection. Changing HID generation
            // with identical profile geometry must not resurrect deleted actions.
            let upgraded = !previous_model.profile_compatible(profile.model);
            for page in &mut profile.pages {
                for slot in &mut page.slots {
                    if slot.model != profile.model && slot.controller == "Keypad" {
                        let col = slot.index % slot.model.columns();
                        let row = slot.index / slot.model.columns();
                        slot.index = position_index(profile.model, "Keypad", col, row)
                            .context("Saved action does not fit its profile device model")?;
                    }
                    set_slot_model(slot, profile.model);
                }
                for item in if upgraded {
                    profile::page_slots(&page.raw)?
                } else {
                    vec![]
                } {
                    if let Some(index) =
                        position_index(profile.model, &item.controller, item.column, item.row)
                        && !page
                            .slots
                            .iter()
                            .any(|s| s.controller == item.controller && s.index == index)
                    {
                        page.slots.push(restored_slot(item, profile.model, index)?);
                    }
                }
            }
        }
        Ok(())
    }
    pub fn activate_model(&mut self, model: Model, device: &str) -> Result<()> {
        let id = if let Some(profile) = self
            .profiles
            .iter()
            .find(|p| p.model.profile_compatible(model) && p.device == device)
        {
            profile.id.clone()
        } else {
            let profile = native_profile(&format!("{} profile", model.name()), device, model);
            let id = profile.id.clone();
            self.profiles.push(profile);
            id
        };
        let profile = self.profiles.iter().find(|p| p.id == id).unwrap();
        self.active_page = self
            .cursors
            .get(&id)
            .filter(|page| profile.pages.iter().any(|p| &p.id == *page))
            .cloned()
            .unwrap_or_else(|| profile.page_order[0].clone());
        self.active_profile = id;
        self.folders.clear();
        Ok(())
    }
    pub fn validate(&self) -> Result<()> {
        let mut profiles = HashSet::new();
        let mut contexts = HashSet::new();
        for profile in &self.profiles {
            if !profiles.insert(&profile.id) {
                bail!("Duplicate profile identity");
            }
            let mut pages = HashSet::new();
            for page in &profile.pages {
                if !pages.insert(&page.id) {
                    bail!("Duplicate page identity");
                }
                let mut positions = HashSet::new();
                for slot in &page.slots {
                    for action in slot.flatten() {
                        if !contexts.insert(&action.context) {
                            bail!("Duplicate action context in profile library");
                        }
                    }
                    if !positions.insert((&slot.controller, slot.index)) {
                        bail!("Duplicate placement in page");
                    }
                }
            }
            if profile.page_order.is_empty()
                || profile.page_order.iter().any(|id| !pages.contains(id))
                || !pages.contains(&profile.pin_page)
            {
                bail!("Invalid profile page/default references");
            }
        }
        self.current()?;
        if !self
            .current()?
            .pages
            .iter()
            .any(|p| p.id == self.active_page)
        {
            bail!("Active page is missing");
        }
        Ok(())
    }
    pub fn current(&self) -> Result<&Profile> {
        self.profiles
            .iter()
            .find(|p| p.id == self.active_profile)
            .context("Active profile is missing")
    }
    pub fn current_mut(&mut self) -> Result<&mut Profile> {
        self.profiles
            .iter_mut()
            .find(|p| p.id == self.active_profile)
            .context("Active profile is missing")
    }
    pub fn slot(&self, context: &str) -> Option<&Slot> {
        self.profiles
            .iter()
            .flat_map(|p| &p.pages)
            .flat_map(|p| &p.slots)
            .find_map(|s| s.find(context))
    }
    pub fn update(&mut self, slot: &Slot) -> bool {
        for page in self.profiles.iter_mut().flat_map(|p| &mut p.pages) {
            if let Some(found) = page
                .slots
                .iter_mut()
                .find_map(|s| s.find_mut(&slot.context))
            {
                *found = slot.clone();
                found.pinned = false;
                return true;
            }
        }
        false
    }
    pub fn remove(&mut self, context: &str) {
        for page in self.profiles.iter_mut().flat_map(|p| &mut p.pages) {
            page.slots.retain(|s| s.context != context);
        }
    }
    pub fn place(&mut self, slot: Slot) -> Result<()> {
        let active = self.active_page.clone();
        let profile = self.current_mut()?;
        let page = profile
            .pages
            .iter_mut()
            .find(|p| p.id == active)
            .context("Page missing")?;
        page.slots
            .retain(|s| !(s.controller == slot.controller && s.index == slot.index));
        page.slots.push(slot);
        Ok(())
    }
    pub fn visible(&self) -> Result<Vec<Slot>> {
        let profile = self.current()?;
        let mut slots = BTreeMap::new();
        for page_id in [&profile.pin_page, &self.active_page] {
            let page = profile
                .pages
                .iter()
                .find(|p| &p.id == page_id)
                .context("Page missing")?;
            for slot in &page.slots {
                if page_id == &profile.pin_page
                    && self.active_page != profile.pin_page
                    && pin_exclusions(slot)
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|id| id.as_str() == Some(&self.active_page))
                {
                    continue;
                }
                let mut slot = slot.clone();
                slot.pinned = page_id == &profile.pin_page;
                slots.insert((slot.controller.clone(), slot.index), slot);
            }
        }
        Ok(slots.into_values().collect())
    }
    pub fn snapshot(&self) -> Value {
        let active_model = self.current().ok().map(|p| p.model);
        let active_device = self.current().ok().map(|p| p.device.as_str());
        json!({"active_profile":self.active_profile,"active_page":self.active_page,"folder_depth":self.folders.len(),
            "profiles":self.profiles.iter().filter(|p|Some(p.device.as_str())==active_device).map(|p|json!({"id":p.id,"name":p.name,"device":p.device,"model":p.model,"device_name":p.model.name(),"compatible":active_model.is_some_and(|model|p.model.profile_compatible(model)),"readonly":p.readonly,"app_identifier":p.raw["AppIdentifier"].as_str(),"pin_page":p.pin_page,"page_order":p.page_order,
                "pages":p.page_order.iter().filter_map(|id|p.pages.iter().find(|page| &page.id==id)).chain(p.pages.iter().filter(|page|page.id!=p.pin_page&&!p.page_order.contains(&page.id))).map(|page|json!({"id":page.id,"name":page_label(p,page),"folder":!p.page_order.contains(&page.id)})).collect::<Vec<_>>()})).collect::<Vec<_>>()})
    }
}

impl Library {
    fn navigate_profile(
        &mut self,
        id: &str,
        page: Option<&str>,
        device: &str,
        model: Model,
    ) -> Result<()> {
        let target = self
            .profiles
            .iter()
            .find(|p| p.id == id)
            .context("Profile not found")?;
        anyhow::ensure!(
            target.device == device,
            "This profile belongs to another device; copy it to this device first"
        );
        anyhow::ensure!(
            target.model.profile_compatible(model),
            "Profile is for {}; selected device is {}",
            target.model.name(),
            model.name()
        );
        let selected = page
            .map(str::to_owned)
            .or_else(|| self.cursors.get(id).cloned())
            .unwrap_or_else(|| target.page_order[0].clone());
        if !target.pages.iter().any(|p| p.id == selected) {
            bail!("Page not found in destination profile");
        }
        if self.active_profile != id {
            self.previous = Some((self.active_profile.clone(), self.active_page.clone()));
        }
        let folders = if page.is_none() {
            self.folder_paths.get(id).cloned().unwrap_or_default()
        } else {
            Vec::new()
        };
        self.active_profile = id.into();
        self.active_page = selected;
        self.folders = folders;
        Ok(())
    }
    fn navigate_page(&mut self, id: &str, folder: bool) -> Result<()> {
        let id = profile::canonical_page_id(id);
        if !self.current()?.pages.iter().any(|p| p.id == id) {
            bail!("Page not found");
        }
        if folder {
            if self.folders.len() >= 64 {
                bail!("Folder nesting limit reached");
            }
            self.folders.push(self.active_page.clone());
        } else {
            self.folders.clear();
        }
        self.active_page = id;
        Ok(())
    }
}

#[derive(Clone, Copy, Serialize)]
pub(super) struct PageNavigation {
    pub previous: bool,
    pub next: bool,
}

impl Host {
    /// Save profile/navigation/routing as one graph before emitting lifecycle
    /// changes. None keeps the stored routing preferences untouched.
    pub(super) fn commit_profile_change(
        &mut self,
        next: Library,
        smart: Option<smart_profiles::Config>,
    ) -> Result<()> {
        let refresh = next.active_profile != self.library.active_profile
            || next.active_page != self.library.active_page
            || next.folders != self.library.folders;
        self.commit_library_change(next, smart, refresh)
    }
    pub(super) fn commit_library_change(
        &mut self,
        next: Library,
        smart: Option<smart_profiles::Config>,
        refresh: bool,
    ) -> Result<()> {
        self.commit_library_change_with(next, smart, refresh, |_| {})
    }
    pub(super) fn commit_library_change_with(
        &mut self,
        mut next: Library,
        smart: Option<smart_profiles::Config>,
        refresh: bool,
        committed: impl FnOnce(&mut Self),
    ) -> Result<()> {
        // Navigation caches are part of the durable graph, not a later save
        // performed after releasing keys or announcing new plugin contexts.
        next.cursors
            .insert(next.active_profile.clone(), next.active_page.clone());
        next.folder_paths
            .insert(next.active_profile.clone(), next.folders.clone());
        next.validate()?;
        let slots = next.visible()?;
        let old_library = std::mem::replace(&mut self.library, next);
        let old_slots = std::mem::replace(&mut self.slots, slots);
        let old_smart = smart.map(|config| self.smart_profiles.insert(self.scope.clone(), config));
        let mode = std::mem::replace(&mut self.canonical_graph_update, true);
        if let Err(error) = self.persist() {
            self.library = old_library;
            self.slots = old_slots;
            self.canonical_graph_update = mode;
            match old_smart {
                Some(Some(config)) => {
                    self.smart_profiles.insert(self.scope.clone(), config);
                }
                Some(None) => {
                    self.smart_profiles.remove(&self.scope);
                }
                None => {}
            }
            return Err(error);
        }
        self.slots = old_slots;
        // The previous visible tree remains available for balanced cancellation.
        // Effects are forbidden before the graph has reached its commit point.
        committed(self);
        if !refresh {
            self.canonical_graph_update = mode;
            return Ok(());
        }
        let result = self
            .refresh_page_impl(false)
            .context("Profile change was saved, but refresh failed");
        self.canonical_graph_update = mode;
        result
    }
    pub(super) fn publish_profile_copy(
        &mut self,
        copy: Profile,
        binding: Option<smart_profiles::Binding>,
    ) -> Result<()> {
        anyhow::ensure!(
            copy.device == self.device && copy.model.profile_compatible(self.model),
            "Profile geometry is incompatible with the destination device"
        );
        self.sync_all_devices();
        let routing = binding.map(|binding| {
            let mut config = self
                .smart_profiles
                .get(&self.scope)
                .cloned()
                .unwrap_or_else(|| self.smart_config());
            config.bindings.insert(copy.id.clone(), binding);
            config
        });
        let id = copy.id.clone();
        let first = copy
            .page_order
            .first()
            .context("Copied profile has no page")?
            .clone();
        let mut next = self.library.clone();
        next.profiles.push(copy);
        next.previous = Some((next.active_profile.clone(), next.active_page.clone()));
        next.active_profile = id;
        next.active_page = first;
        next.folders.clear();
        self.commit_profile_change(next, routing)
    }
    /// Use the same root page as step_page when inside a folder.
    pub(super) fn page_navigation(&self) -> PageNavigation {
        let changes_page = |direction| {
            self.page_destination(direction)
                .is_ok_and(|target| target != self.library.active_page)
        };
        PageNavigation {
            previous: changes_page(-1),
            next: changes_page(1),
        }
    }
    pub(super) fn overflow_slots(&self) -> Vec<Value> {
        let Ok(profile) = self.library.current() else {
            return vec![];
        };
        let mut result = Vec::new();
        for page in profile
            .pages
            .iter()
            .filter(|p| p.id == self.library.active_page || p.id == profile.pin_page)
        {
            if let Ok(slots) = profile::page_slots(&page.raw) {
                for item in slots {
                    if position_index(profile.model, &item.controller, item.column, item.row)
                        .is_none()
                    {
                        result.push(json!({"controller":item.controller,"position":format!("{},{}",item.column,item.row),"column":item.column,"row":item.row,"uuid":item.uuid,"name":item.raw["Name"].as_str().unwrap_or(&item.uuid),"raw":item.raw,"copyable":false,"reason":"Outside this profile's device geometry; retained for export"}));
                    }
                }
            }
            if let Some(controllers) = page.raw["Controllers"].as_array() {
                for controller in controllers {
                    if !matches!(
                        controller["Type"].as_str(),
                        Some("Keypad" | "Encoder" | "Neo")
                    ) && controller["Actions"]
                        .as_object()
                        .is_some_and(|a| !a.is_empty())
                    {
                        result.push(json!({"controller":controller["Type"],"name":"Unsupported controller","raw":controller,"copyable":false,"reason":"Unsupported controller records retained for export"}));
                    }
                }
            }
        }
        result
    }
    pub(super) fn resolve_state_image(&mut self, slot: &Slot, state: u64) -> Option<DynamicImage> {
        if let Some(image) = appearance::pixels(slot, state) {
            return Some(image);
        }
        let action = self.actions.iter().find(|a| a.uuid == slot.uuid).cloned();
        let plugin = action
            .as_ref()
            .and_then(|a| self.plugins.iter().find(|p| p.id == a.plugin))
            .map(|p| p.root.clone());
        if !slot.appearances.get(&state).is_some_and(|a| a.image_reset)
            && let Some(image) = slot
                .states
                .get(state as usize)
                .and_then(|s| s["Image"].as_str())
                .filter(|s| !s.is_empty())
        {
            if let Some(origin) = self.asset_origin(slot) {
                let path = origin.source;
                let manifest = origin.manifest;
                if !self.profile_assets.contains_key(&path)
                    && let Ok(bundle) = profile::load_bundle(&path)
                {
                    self.profile_assets.insert(path.clone(), bundle);
                }
                if let Some(bundle) = self.profile_assets.get(&path)
                    && let Some(page) = bundle.pages.iter().find(|p| p.manifest_path() == manifest)
                    && let Ok(bytes) = page.asset(image)
                    && let Ok(decoded) = display::decode_image(&bytes, image.ends_with(".svg"))
                {
                    return Some(decoded);
                }
            }
            return plugin
                .as_ref()
                .and_then(|root| state_image(root, &slot.states, state));
        }
        action.and_then(|action| {
            plugin.and_then(|root| state_image(&root, &action.raw["States"], state))
        })
    }
    pub(super) fn sync_visible(&mut self) {
        for slot in &self.slots {
            self.library.update(slot);
        }
    }
    pub(super) fn editable(&self) -> Result<()> {
        if self.library.current()?.readonly {
            bail!("This bundled profile is read-only; duplicate it to edit");
        }
        Ok(())
    }
    #[cfg(test)]
    pub(super) fn refresh_page(&mut self) -> Result<()> {
        self.refresh_page_impl(true)
    }
    pub(super) fn refresh_page_impl(&mut self, save: bool) -> Result<()> {
        self.hydrate_library_children();
        self.hydrate_resources();
        let mut next = self.library.visible()?;
        let profile = self.library.current()?;
        let page_index = profile
            .page_order
            .iter()
            .position(|id| id == &self.library.active_page)
            .map(|i| i + 1);
        for slot in &mut next {
            if slot.uuid == "com.elgato.streamdeck.page.indicator" {
                slot.title = page_index
                    .map(|i| format!("{i} / {}", profile.page_order.len()))
                    .unwrap_or_else(|| "Folder".into());
            }
        }
        let old: HashSet<_> = self
            .slots
            .iter()
            .flat_map(Slot::visible_flatten)
            .map(|s| s.context.clone())
            .collect();
        let new: HashSet<_> = next
            .iter()
            .flat_map(Slot::visible_flatten)
            .map(|s| s.context.clone())
            .collect();
        let removed: Vec<_> = self
            .slots
            .iter()
            .flat_map(Slot::flatten)
            .filter(|slot| {
                !new.contains(&slot.context) && self.library.slot(&slot.context).is_none()
            })
            .map(|slot| (slot.context.clone(), slot.uuid.clone()))
            .collect();
        for (context, action) in removed {
            self.remember_removed(&context, &action);
        }
        // Container edits can retain the parent context while invalidating a
        // running child's address. Release against the old tree before swapping
        // projections, including legacy children whose IDs are positional.
        let changed: Vec<_> = self
            .slots
            .iter()
            .flat_map(Slot::visible_flatten)
            .filter(|s| multiaction::container(&s.uuid) || s.uuid == crate::dial_stack::UUID)
            .filter(|old| {
                next.iter()
                    .flat_map(Slot::visible_flatten)
                    .find(|s| s.context == old.context)
                    .is_some_and(|new| new.raw["Actions"] != old.raw["Actions"])
            })
            .map(|s| (s.context.clone(), s.uuid.clone()))
            .collect();
        for (context, uuid) in changed {
            if multiaction::container(&uuid) {
                self.cancel_multi(&context);
            } else {
                self.stack_gestures.remove(&context);
                self.stack_cooldown.remove(&context);
            }
        }
        self.cancel_changed_triggers(&next);
        self.cancel_departing_triggers(&new);
        self.cancel_departing_stacks(&new);
        self.cancel_departing_multi(&new);
        self.cancel_departing_inputs(&new);
        for context in old.difference(&new) {
            self.close_inspectors(Some(context));
        }
        for slot in self.slots.iter().flat_map(Slot::visible_flatten) {
            if !new.contains(&slot.context) {
                self.emit(slot, "willDisappear", json!({}));
            }
        }
        self.slots = next;
        self.retain_folder_exit();
        for index in 0..self.slots.len() {
            if self.slots[index].background.is_none() {
                let slot = self.slots[index].clone();
                self.slots[index].background = self.resolve_state_image(&slot, slot.state);
            }
        }
        for slot in self.slots.iter().flat_map(Slot::visible_flatten) {
            if !old.contains(&slot.context) {
                self.emit(slot, "willAppear", json!({}));
            }
        }
        self.library.cursors.insert(
            self.library.active_profile.clone(),
            self.library.active_page.clone(),
        );
        self.library.folder_paths.insert(
            self.library.active_profile.clone(),
            self.library.folders.clone(),
        );
        self.render()?;
        if save { self.persist() } else { Ok(()) }
    }
    pub(super) fn select_profile(&mut self, id: &str, page: Option<&str>) -> Result<()> {
        self.sync_all_devices();
        let mut next = self.library.clone();
        next.navigate_profile(id, page, &self.device, self.model)?;
        self.commit_profile_change(next, None)
    }
    pub(super) fn select_page(&mut self, id: &str, folder: bool) -> Result<()> {
        self.sync_all_devices();
        let mut next = self.library.clone();
        next.navigate_page(id, folder)?;
        self.commit_profile_change(next, None)
    }
    fn page_destination(&self, direction: i64) -> Result<String> {
        let profile = self.library.current()?;
        let base = self
            .library
            .folders
            .first()
            .unwrap_or(&self.library.active_page);
        let position = profile
            .page_order
            .iter()
            .position(|p| p == base)
            .unwrap_or(0);
        let next = (position as i64 + direction.signum())
            .clamp(0, profile.page_order.len() as i64 - 1) as usize;
        Ok(profile.page_order[next].clone())
    }
    pub(super) fn step_page(&mut self, direction: i64) -> Result<()> {
        let id = self.page_destination(direction)?;
        if id == self.library.active_page && self.library.folders.is_empty() {
            return Ok(());
        }
        self.select_page(&id, false)
    }
    pub(super) fn goto_page(&mut self, settings: &Value) -> Result<()> {
        // Elgato saves PageIndex as one-based; folder and pinned pages are
        // excluded from the numbered top-level page order.
        let number = match settings.get("PageIndex") {
            None => 1,
            Some(value) => value
                .as_u64()
                .context("PageIndex must be a positive integer")?,
        };
        let index = number
            .checked_sub(1)
            .and_then(|index| usize::try_from(index).ok())
            .context("PageIndex must be a positive integer")?;
        let id = self
            .library
            .current()?
            .page_order
            .get(index)
            .cloned()
            .context("PageIndex is outside the current profile's pages")?;
        self.select_page(&id, false)
    }
    pub(super) fn folder_back(&mut self) -> Result<()> {
        self.sync_all_devices();
        let mut next = self.library.clone();
        if let Some(id) = next.folders.pop() {
            next.active_page = id;
            self.commit_profile_change(next, None)?;
        }
        Ok(())
    }
    pub(super) fn import_library(
        &mut self,
        path: &Path,
        owner: Option<&str>,
        readonly: bool,
    ) -> Result<String> {
        self.import_bundle(profile::load_bundle(path)?, owner, readonly)
    }
    fn import_bundle(
        &mut self,
        bundle: profile::ProfileBundle,
        owner: Option<&str>,
        readonly: bool,
    ) -> Result<String> {
        let (profile, current) = self.prepare_bundle(bundle, owner, readonly)?;
        let id = profile.id.clone();
        self.library.profiles.push(profile);
        self.library.cursors.insert(id.clone(), current);
        Ok(id)
    }
    // Prepare assets and graph without publishing a profile or running actions.
    pub(super) fn prepare_bundle(
        &mut self,
        bundle: profile::ProfileBundle,
        owner: Option<&str>,
        readonly: bool,
    ) -> Result<(Profile, String)> {
        let action_defaults = crate::action_defaults::import_defaults(&bundle);
        let model = match bundle.raw["Device"]["Model"]
            .as_str()
            .filter(|s| !s.is_empty())
        {
            Some(id) => Model::from_profile_model(id).with_context(|| {
                format!("Unsupported profile device model {id}; source remains unchanged")
            })?,
            None => self.model,
        };
        let id = new_id();
        let directory = self
            .state_path
            .parent()
            .context("State directory missing")?
            .join("sources");
        fs::create_dir_all(&directory)?;
        let source = directory.join(format!("{id}.streamDeckProfile"));
        let root = bundle
            .manifest_path()
            .trim_end_matches("manifest.json")
            .to_owned();
        let mut pages = Vec::new();
        for imported in &bundle.pages {
            let page_id = if imported.page.is_empty() {
                new_id()
            } else {
                imported.page.clone()
            };
            let mut slots = Vec::new();
            for item in &imported.slots {
                if !self.actions.iter().any(|a| a.uuid == item.uuid) {
                    self.log(format!(
                        "Imported action {} is retained but unavailable",
                        item.uuid
                    ));
                }
                let Some(index) = position_index(model, &item.controller, item.column, item.row)
                else {
                    self.log(format!("Out-of-range or unsupported profile control {} {},{} retained in raw page data",item.controller,item.column,item.row));
                    continue;
                };
                let state = item.raw["State"].as_u64().unwrap_or(0);
                anyhow::ensure!(
                    state < MAX_ACTION_STATES,
                    "Action state index exceeds limit"
                );
                let name = item.raw["Name"].as_str().unwrap_or(&item.uuid).to_owned();
                let background = item.states[state as usize]["Image"]
                    .as_str()
                    .and_then(|path| bundle.asset(&imported.page, path).ok())
                    .and_then(|bytes| {
                        display::decode_image(
                            &bytes,
                            bytes.starts_with(b"<svg") || bytes.starts_with(b"<?xml"),
                        )
                        .ok()
                    });
                let layout = if item.controller == "Neo" {
                    "$Neo".to_owned()
                } else {
                    self.actions
                        .iter()
                        .find(|a| a.uuid == item.uuid)
                        .and_then(|a| a.raw["Encoder"]["layout"].as_str())
                        .unwrap_or("$B1")
                        .to_owned()
                };
                let mut raw = item.raw.clone();
                crate::action_defaults::materialize_action(&mut raw, action_defaults, 0);
                let settings = raw
                    .get("Settings")
                    .cloned()
                    .unwrap_or_else(|| item.settings.clone());
                slots.push(Slot {
                    model,
                    children: vec![],
                    child_id: String::new(),
                    resources: None,
                    asset_source: None,
                    appearances: Default::default(),
                    in_multi_action: false,
                    event_coordinates: None,
                    encoder_overrides: HashMap::new(),
                    context: new_id(),
                    controller: item.controller.clone(),
                    index,
                    uuid: item.uuid.clone(),
                    name: name.clone(),
                    settings,
                    title: item.states[state as usize]["Title"]
                        .as_str()
                        .unwrap_or_else(|| {
                            self.actions
                                .iter()
                                .find(|a| a.uuid == item.uuid)
                                .and_then(|a| a.raw["States"][state as usize]["Title"].as_str())
                                .unwrap_or(if self.actions.iter().any(|a| a.uuid == item.uuid) {
                                    ""
                                } else {
                                    &name
                                })
                        })
                        .into(),
                    state,
                    feedback: json!({}),
                    layout,
                    states: item.states.clone(),
                    background,
                    raw,
                    image_changed: false,
                    title_changed: false,
                    pinned: false,
                    layout_cache: None,
                    image_cache: HashMap::new(),
                    display_warnings: vec![],
                    preview: String::new(),
                    software_icon: String::new(),
                });
            }
            let original = imported.manifest_path();
            let target = if original == bundle.manifest_path() {
                page_path(&page_id)
            } else {
                original.strip_prefix(&root).unwrap_or(&original).to_owned()
            };
            pages.push(Page {
                id: page_id.clone(),
                name: imported.page_raw["Name"].as_str().unwrap_or("").into(),
                slots,
                raw: imported.page_raw.clone(),
                asset_source: None,
                source_manifest: Some(original),
                background_source: None,
                manifest_path: target,
            });
        }
        let mut order = bundle.page_order.clone();
        if order.is_empty() {
            order.push(
                pages
                    .iter()
                    .find(|p| p.id == bundle.current_page)
                    .unwrap_or(&pages[0])
                    .id
                    .clone(),
            );
        }
        let pin = if pages.iter().any(|p| p.id == bundle.default_page)
            && !order.contains(&bundle.default_page)
        {
            bundle.default_page.clone()
        } else {
            let pins = page("Pinned actions");
            let id = pins.id.clone();
            pages.push(pins);
            id
        };
        let current = if pages.iter().any(|p| p.id == bundle.current_page) {
            bundle.current_page.clone()
        } else {
            order[0].clone()
        };
        let temporary = tempfile::NamedTempFile::new_in(&directory)?;
        {
            let mut writer = zip::ZipWriter::new(temporary.as_file());
            for (name, bytes) in bundle.files() {
                writer.start_file(
                    name,
                    zip::write::SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Deflated),
                )?;
                writer.write_all(bytes)?;
            }
            writer.finish()?;
        }
        temporary.as_file().sync_all()?;
        temporary.persist_noclobber(&source).map_err(|e| e.error)?;
        let profile = Profile {
            model,
            id: id.clone(),
            name: bundle.name.clone(),
            device: self.device.clone(),
            pin_page: pin,
            page_order: order,
            pages,
            raw: bundle.raw.clone(),
            source: Some(source),
            owner_plugin: owner.map(str::to_owned),
            readonly,
        };
        for warning in bundle.warnings {
            self.log(warning);
        }
        Ok((profile, current))
    }

    fn rename_library_item(&mut self, id: &str, page: bool, name: String) -> Result<()> {
        fn name_mut<'a>(library: &'a mut Library, id: &str, page: bool) -> Result<&'a mut String> {
            if page {
                Ok(&mut library
                    .current_mut()?
                    .pages
                    .iter_mut()
                    .find(|p| p.id == id)
                    .context("Page missing")?
                    .name)
            } else {
                Ok(&mut library
                    .profiles
                    .iter_mut()
                    .find(|p| p.id == id)
                    .context("Profile missing")?
                    .name)
            }
        }
        let previous = std::mem::replace(name_mut(&mut self.library, id, page)?, name);
        if let Err(error) = self.persist() {
            *name_mut(&mut self.library, id, page).expect("rename preserves item identity") =
                previous;
            self.sync_all_devices();
            return Err(error);
        }
        Ok(())
    }

    pub(super) fn library_command(&mut self, r: &Value) -> Result<()> {
        self.sync_all_devices();
        let command = r["command"].as_str().unwrap_or("");
        let id = r["id"].as_str().unwrap_or("");
        if command.starts_with("profile_") && command != "profile_create" {
            let profile = self
                .library
                .profiles
                .iter()
                .find(|p| p.id == id)
                .context("Profile missing")?;
            anyhow::ensure!(
                profile.device == self.device,
                "Profile belongs to another device"
            );
        }
        match command {
            "profile_select" => return self.select_profile(id, None),
            "profile_rename" => {
                return self.rename_library_item(id, false, valid_name(&r["name"])?);
            }
            "profile_duplicate" => {
                let original = self
                    .library
                    .profiles
                    .iter()
                    .find(|p| p.id == id)
                    .context("Profile missing")?;
                let p = copied_profile(original, &valid_name(&r["name"])?, &self.actions)?;
                let binding = self.smart_config().bindings.get(id).cloned();
                return self.publish_profile_copy(p, binding);
            }
            "page_select" => {
                let folder = !self.library.current()?.page_order.iter().any(|p| p == id);
                return self.select_page(id, folder);
            }
            "page_step" => {
                return self.step_page(r["direction"].as_i64().context("Direction missing")?);
            }
            "folder_back" => return self.folder_back(),
            "page_rename" => {
                self.editable()?;
                return self.rename_library_item(id, true, valid_name(&r["name"])?);
            }
            _ => {}
        }
        let mut staged = self.library.clone();
        let mut smart = None;
        match command {
            "profile_create" => {
                let p = native_profile(&valid_name(&r["name"])?, &self.device, self.model);
                let id = p.id.clone();
                staged.profiles.push(p);
                staged.navigate_profile(&id, None, &self.device, self.model)?;
            }
            "profile_delete" => {
                let compatible = |p: &&Profile| {
                    p.device == self.device && p.model.profile_compatible(self.model)
                };
                if staged
                    .profiles
                    .iter()
                    .filter(compatible)
                    .all(|p| p.id == id)
                {
                    bail!("Create another profile before deleting the last one");
                }
                if !staged.profiles.iter().any(|p| p.id == id) {
                    bail!("Profile missing");
                }
                staged.profiles.retain(|p| p.id != id);
                if let Some(mut config) = self.smart_profiles.get(&self.scope).cloned() {
                    config.bindings.remove(id);
                    if config.fallback.as_deref() == Some(id) {
                        config.fallback = None;
                    }
                    smart = Some(config);
                }
                staged.cursors.remove(id);
                staged.folder_paths.remove(id);
                if staged
                    .previous
                    .as_ref()
                    .is_some_and(|(profile, _)| profile == id)
                {
                    staged.previous = None;
                }
                for bindings in staged.bundles.values_mut() {
                    for target in bindings.values_mut() {
                        if target.as_deref() == Some(id) {
                            *target = None;
                        }
                    }
                }
                if staged.active_profile == id {
                    let next = staged
                        .profiles
                        .iter()
                        .find(compatible)
                        .context("No remaining profile for this device")?
                        .id
                        .clone();
                    staged.navigate_profile(&next, None, &self.device, self.model)?;
                    staged.previous = None;
                }
            }
            "page_create" => {
                self.editable()?;
                let p = page(&valid_name(&r["name"])?);
                let id = p.id.clone();
                let profile = staged.current_mut()?;
                profile.page_order.push(id.clone());
                profile.pages.push(p);
                staged.navigate_page(&id, false)?;
            }
            "page_duplicate" => {
                self.editable()?;
                let mut p = staged
                    .current()?
                    .pages
                    .iter()
                    .find(|p| p.id == id)
                    .context("Page missing")?
                    .clone();
                p.id = new_id();
                p.name = valid_name(&r["name"])?;
                p.manifest_path = page_path(&p.id);
                renew_action_ids(&mut p.raw);
                for slot in &mut p.slots {
                    duplicate_slot_identity(slot, &self.actions)?;
                }
                let id = p.id.clone();
                let profile = staged.current_mut()?;
                profile.page_order.push(id.clone());
                profile.pages.push(p);
                staged.navigate_page(&id, false)?;
            }
            "page_delete" => {
                self.editable()?;
                let profile = staged.current_mut()?;
                if id == profile.pin_page {
                    bail!("The pinned page cannot be deleted");
                }
                if !profile.pages.iter().any(|p| p.id == id) {
                    bail!("Page missing");
                }
                if profile.page_order.len() == 1 && profile.page_order[0] == id {
                    bail!("The last top-level page cannot be deleted");
                }
                profile.pages.retain(|p| p.id != id);
                profile.page_order.retain(|p| p != id);
                for page in &mut profile.pages {
                    for slot in &mut page.slots {
                        if let Some(ids) = slot
                            .raw
                            .get_mut("DeckforgePinExclusions")
                            .and_then(Value::as_array_mut)
                        {
                            ids.retain(|v| v.as_str() != Some(id));
                        }
                    }
                    page.slots.retain(|slot| !opens_page(slot, id));
                    for slot in &mut page.slots {
                        transfer::nested::prune_matching_children(slot, &self.actions, &|slot| {
                            opens_page(slot, id)
                        })?;
                    }
                }
                let fallback = profile.page_order[0].clone();
                staged.folders.retain(|p| p != id);
                if staged.active_page == id {
                    staged.active_page = fallback;
                    staged.folders.clear();
                }
            }
            "page_move" => {
                self.editable()?;
                let order = &mut staged.current_mut()?.page_order;
                let index = order
                    .iter()
                    .position(|p| p == id)
                    .context("Only top-level pages can be reordered")?;
                let next = (index as i64
                    + r["direction"]
                        .as_i64()
                        .context("Direction missing")?
                        .signum())
                .clamp(0, order.len() as i64 - 1) as usize;
                order.swap(index, next);
            }
            "slot_pin_exclusions" => {
                self.editable()?;
                let context = r["context"].as_str().context("Context missing")?;
                let exclusions: Vec<String> =
                    serde_json::from_value(r["excluded_pages"].clone())
                        .context("Excluded pages must be a list of page IDs")?;
                let profile = staged.current_mut()?;
                anyhow::ensure!(
                    exclusions.len() <= profile.pages.len(),
                    "Too many excluded pages"
                );
                let mut unique = HashSet::new();
                for id in &exclusions {
                    anyhow::ensure!(
                        id != &profile.pin_page
                            && profile.pages.iter().any(|p| &p.id == id)
                            && unique.insert(id),
                        "Choose distinct pages in the active profile"
                    );
                }
                let slot = profile
                    .pages
                    .iter_mut()
                    .find(|p| p.id == profile.pin_page)
                    .context("Pinned page missing")?
                    .slots
                    .iter_mut()
                    .find(|s| s.context == context)
                    .context("Pin the action before choosing excluded pages")?;
                anyhow::ensure!(
                    r["expected"] == pin_exclusions(slot),
                    "Page exclusions changed; refresh before saving"
                );
                slot.raw
                    .as_object_mut()
                    .context("Invalid action metadata")?
                    .insert("DeckforgePinExclusions".into(), json!(exclusions));
            }
            "slot_pin" => {
                self.editable()?;
                let context = r["context"].as_str().context("Context missing")?;
                let mut slot = self
                    .slots
                    .iter()
                    .find(|s| s.context == context)
                    .context("Action missing")?
                    .clone();
                let pinned = r["pinned"].as_bool().context("Pinned must be boolean")?;
                if pinned == slot.pinned {
                    return Ok(());
                }
                let page_id = if pinned {
                    staged.current()?.pin_page.clone()
                } else if staged.active_page == staged.current()?.pin_page {
                    staged
                        .folders
                        .last()
                        .cloned()
                        .unwrap_or_else(|| staged.current().unwrap().page_order[0].clone())
                } else {
                    staged.active_page.clone()
                };
                if staged
                    .current()?
                    .pages
                    .iter()
                    .find(|p| p.id == page_id)
                    .context("Page missing")?
                    .slots
                    .iter()
                    .any(|s| s.controller == slot.controller && s.index == slot.index)
                {
                    bail!("A different pinned action already occupies this position");
                }
                staged.remove(context);
                slot.pinned = false;
                let page = staged
                    .current_mut()?
                    .pages
                    .iter_mut()
                    .find(|p| p.id == page_id)
                    .context("Page missing")?;
                page.slots.push(slot);
            }
            "folder_create" => {
                self.editable()?;
                let index = u8::try_from(r["index"].as_u64().context("Key index missing")?)?;
                if index >= self.model.key_count() {
                    bail!("Key index out of range");
                }
                let mut folder = page(&valid_name(&r["name"])?);
                let id = folder.id.clone();
                folder.slots.push(navigation_slot(
                    BACK_FOLDER,
                    "Back",
                    0,
                    json!({}),
                    self.model,
                ));
                staged.current_mut()?.pages.push(folder);
                staged.place(navigation_slot(
                    OPEN_FOLDER,
                    &valid_name(&r["name"])?,
                    index,
                    json!({"ProfileUUID":id}),
                    self.model,
                ))?;
            }
            _ => bail!("Unknown profile command"),
        }
        self.commit_library_change_with(staged, smart, true, |host| {
            if command == "profile_delete" {
                host.evict_profile_assets();
                host.invalidate_smart_scope(&host.scope.clone());
            }
        })
    }

    pub(super) fn evict_profile_assets(&mut self) {
        let referenced: HashSet<_> = self
            .live_asset_sources()
            .into_iter()
            .map(Path::to_owned)
            .collect();
        self.profile_assets
            .retain(|path, _| referenced.contains(path));
    }

    pub(super) fn install_bundled_profiles(&mut self, activate: bool) -> Result<()> {
        let mut install = Vec::new();
        for plugin in &self.plugins {
            if !self.plugin_enabled(plugin) {
                continue;
            }
            for entry in plugin.manifest["Profiles"].as_array().into_iter().flatten() {
                let Some(name) = entry["Name"].as_str() else {
                    continue;
                };
                if entry["DeviceType"] != self.model.sdk_type() || entry["AutoInstall"] == false {
                    continue;
                }
                if self
                    .library
                    .bundles
                    .get(&plugin.id)
                    .is_some_and(|m| m.contains_key(name))
                {
                    continue;
                }
                let path = safe_file(&plugin.root, &format!("{name}.streamDeckProfile"))?;
                install.push((
                    plugin.id.clone(),
                    name.to_owned(),
                    path,
                    entry["Readonly"].as_bool().unwrap_or(false),
                    entry["DontAutoSwitchWhenInstalled"] != true,
                ));
            }
        }
        for (owner, name, path, readonly, switch) in install {
            let id = self.import_library(&path, Some(&owner), readonly)?;
            self.library
                .bundles
                .entry(owner)
                .or_default()
                .insert(name, Some(id.clone()));
            if activate && switch {
                if self
                    .library
                    .profiles
                    .iter()
                    .find(|p| p.id == id)
                    .is_some_and(|p| !p.model.profile_compatible(self.model))
                {
                    self.log("Imported profile retained for its own device model; active profile unchanged");
                    self.persist()
                } else {
                    self.select_profile(&id, None)
                }?;
            }
        }
        self.persist()
    }

    pub(super) fn plugin_switch_profile(
        &mut self,
        plugin_index: usize,
        message: &Value,
    ) -> Result<()> {
        let plugin = &self.plugins[plugin_index];
        if message["context"] != plugin.registration {
            bail!("Profile switching requires the registered plugin context");
        }
        if message.get("device").is_some_and(|d| d != &self.device) {
            bail!("Requested device is not managed by this host");
        }
        let payload = &message["payload"];
        let page_index = payload
            .get("page")
            .map(|index| {
                usize::try_from(index.as_u64().context("Page must be a nonnegative index")?)
                    .map_err(anyhow::Error::from)
            })
            .transpose()?;
        if payload
            .get("profile")
            .is_some_and(|value| !value.is_string() && !value.is_null())
        {
            bail!("Profile name must be text");
        }
        let Some(name) = payload.get("profile").and_then(Value::as_str) else {
            let id = self
                .library
                .previous
                .as_ref()
                .map(|(id, _)| id.clone())
                .unwrap_or_else(|| self.library.active_profile.clone());
            let page = page_index
                .map(|index| {
                    self.library
                        .profiles
                        .iter()
                        .find(|p| p.id == id)
                        .context("Previous profile is missing")?
                        .page_order
                        .get(index)
                        .cloned()
                        .context("Page index out of range")
                })
                .transpose()?;
            self.sync_all_devices();
            let mut next = self.library.clone();
            next.navigate_profile(&id, page.as_deref(), &self.device, self.model)?;
            next.previous = None;
            return self.commit_profile_change(next, None);
        };
        let entry = plugin.manifest["Profiles"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|entry| entry["Name"] == name && entry["DeviceType"] == self.model.sdk_type())
            .cloned()
            .context("Plugin may only switch to its declared profile for this device")?;
        let owner = plugin.id.clone();
        let root = plugin.root.clone();
        self.sync_all_devices();
        let mut next = self.library.clone();
        let mut source = None;
        let existing = next
            .bundles
            .get(&owner)
            .and_then(|m| m.get(name))
            .and_then(Clone::clone)
            .filter(|id| next.profiles.iter().any(|p| p.id == *id));
        let id = if let Some(id) = existing {
            id
        } else {
            let path = safe_file(&root, &format!("{name}.streamDeckProfile"))?;
            let bundle = profile::load_bundle(&path)?;
            if page_index.is_some_and(|index| index >= bundle.page_order.len().max(1)) {
                bail!("Page index out of range");
            }
            let (profile, current) = self.prepare_bundle(
                bundle,
                Some(&owner),
                entry["Readonly"].as_bool().unwrap_or(false),
            )?;
            source = profile.source.clone();
            let id = profile.id.clone();
            next.profiles.push(profile);
            next.cursors.insert(id.clone(), current);
            next.bundles
                .entry(owner)
                .or_default()
                .insert(name.into(), Some(id.clone()));
            id
        };
        let result = (|| {
            let page = page_index
                .map(|index| {
                    next.profiles
                        .iter()
                        .find(|p| p.id == id)
                        .context("Profile missing")?
                        .page_order
                        .get(index)
                        .cloned()
                        .context("Page index out of range")
                })
                .transpose()?;
            next.navigate_profile(&id, page.as_deref(), &self.device, self.model)?;
            self.commit_profile_change(next, None)
        })();
        if result.is_err()
            && !self.library.profiles.iter().any(|p| p.id == id)
            && let Some(source) = source
        {
            // A source prepared by this request is disposable only before its
            // profile is committed. Keep it if a later display refresh fails.
            let _ = fs::remove_file(source);
        }
        result
    }
}
fn navigation_slot(uuid: &str, name: &str, index: u8, settings: Value, model: Model) -> Slot {
    Slot {
        model,
        children: vec![],
        child_id: String::new(),
        resources: None,
        asset_source: None,
        appearances: Default::default(),
        in_multi_action: false,
        event_coordinates: None,
        encoder_overrides: HashMap::new(),
        context: new_id(),
        controller: "Keypad".into(),
        index,
        uuid: uuid.into(),
        name: name.into(),
        settings,
        title: name.into(),
        state: 0,
        feedback: json!({}),
        layout: "$B1".into(),
        states: json!([{"Title":name}]),
        raw: json!({}),
        image_changed: false,
        title_changed: false,
        pinned: false,
        background: None,
        layout_cache: None,
        image_cache: HashMap::new(),
        display_warnings: vec![],
        preview: String::new(),
        software_icon: String::new(),
    }
}

#[cfg(test)]
mod resource_duplication_tests {
    use super::*;

    fn check_duplicate(command: &str) {
        let temp = tempfile::tempdir().unwrap();
        let mut host = super::super::tests::fixture(temp.path());
        host.actions.push(stack::action());
        host.actions.push(trigger::action());
        host.actions.extend(multiaction::definitions());
        host.assign("Encoder", 0, crate::dial_stack::UUID).unwrap();
        let context = host
            .slots
            .iter()
            .find(|s| s.uuid == crate::dial_stack::UUID)
            .unwrap()
            .context
            .clone();
        host.save_stack(
            &context,
            json!({
                "Settings":{"CurrentIdx":0},
                "Actions":[{
                    "UUID":crate::action_trigger::UUID,"ActionID":"trigger",
                    "Actions":[
                        {"UUID":"test.action","ActionID":"replace","Resources":{"file":"old-reference"}},
                        {"UUID":multiaction::ROUTINE,"ActionID":"sequence","Actions":[
                            {"Actions":[{"UUID":"test.action","ActionID":"clear","Resources":{"file":"cleared-reference"}}]},
                            {"Actions":[{"UUID":"missing.action","ActionID":"unknown","Resources":{"file":"unknown-reference"}}]}
                        ]},
                        {"Actions":[]}
                    ]
                }]
            }),
        )
        .unwrap();
        let parent = host.visible_slot(&context).unwrap().clone();
        let replaced = parent
            .flatten()
            .into_iter()
            .find(|s| s.raw["ActionID"] == "replace")
            .unwrap();
        let replacement = temp.path().join("replacement.txt");
        fs::write(&replacement, b"replacement resource").unwrap();
        host.set_resources(replaced, json!({"file":replacement}))
            .unwrap();
        let cleared = parent
            .flatten()
            .into_iter()
            .find(|s| s.raw["ActionID"] == "clear")
            .unwrap();
        host.set_resources(cleared, json!({})).unwrap();
        let original = host.visible_slot(&context).unwrap().clone();
        let id = if command == "page_duplicate" {
            host.library.active_page.clone()
        } else {
            host.library.active_profile.clone()
        };
        host.library_command(&json!({"command":command,"id":id,"name":"Resource copy"}))
            .unwrap();
        // Rehydrate again to catch explicit clears reverting to old archive IDs.
        host.refresh_page().unwrap();
        let copied = host
            .slots
            .iter()
            .find(|s| s.uuid == crate::dial_stack::UUID)
            .unwrap();
        let old_tree = original.flatten();
        let new_tree = copied.flatten();
        assert_eq!(old_tree.len(), new_tree.len());
        for (old, new) in old_tree.iter().zip(&new_tree) {
            assert_ne!(old.context, new.context);
            assert_ne!(old.raw["ActionID"], new.raw["ActionID"]);
            assert_eq!(old.resources, new.resources);
            assert_eq!(old.raw.get("Resources"), new.raw.get("Resources"));
            assert_eq!(
                host.library.slot(&old.context).unwrap().resources,
                old.resources
            );
        }
        let leaves: Vec<_> = new_tree
            .iter()
            .filter(|s| s.raw.get("Resources").is_some())
            .collect();
        assert_eq!(leaves.len(), 3);
        assert_eq!(
            leaves[0].resources.as_ref().unwrap()["file"],
            temp.path().join("replacement.txt").to_str().unwrap()
        );
        assert_eq!(leaves[1].resources, Some(BTreeMap::new()));
        assert_eq!(leaves[2].resources, None);
        host.library.validate().unwrap();
    }

    #[test]
    fn identifying_2017_transport_does_not_restore_deleted_profile_actions() {
        let mut library = Library::for_model(vec![], "classic", Model::Classic);
        let profile = library.current_mut().unwrap();
        profile.raw["Device"] = json!({"Model":"20GAA9901"});
        profile.pages[0].raw = json!({"Controllers":[{"Type":"Keypad","Actions":{"0,0":{"UUID":"com.test.deleted","States":[{}]}}}]});
        library.restore_models().unwrap();
        let profile = library.current().unwrap();
        assert_eq!(profile.model, Model::Classic2017);
        assert!(profile.pages[0].slots.is_empty());
        assert!(profile.model.profile_compatible(Model::Classic));
    }

    #[test]
    fn page_duplicate_preserves_nested_replacements_and_explicit_clears() {
        check_duplicate("page_duplicate");
    }

    #[test]
    fn profile_duplicate_preserves_nested_replacements_and_explicit_clears() {
        check_duplicate("profile_duplicate");
    }
}

#[cfg(test)]
mod model_tests {
    use super::*;
    #[test]
    fn legacy_xl_profile_recovers_full_raw_geometry_only_once() {
        let temp = tempfile::tempdir().unwrap();
        let mut host = super::super::tests::fixture(temp.path());
        let profile = host.library.current_mut().unwrap();
        profile.raw["Device"] = json!({"Model":"20GAT9901"});
        let page = &mut profile.pages[0];
        let actions:serde_json::Map<String,Value>=(0..32).map(|index|(format!("{},{}",index%8,index/8),json!({"UUID":"unknown.action","ActionID":format!("a{index}"),"Settings":{"index":index},"States":[{}]}))).collect();
        page.raw = json!({"Controllers":[{"Type":"Keypad","Actions":actions}]});
        let original = page.slots[0].context.clone();
        host.library.restore_models().unwrap();
        let profile = host.library.current().unwrap();
        assert_eq!(profile.model, Model::Xl);
        assert_eq!(profile.pages[0].slots.len(), 32);
        assert!(host.library.slot(&original).is_some());
        let removed = profile.pages[0]
            .slots
            .iter()
            .find(|s| s.index == 31)
            .unwrap()
            .context
            .clone();
        host.library.remove(&removed);
        host.library.restore_models().unwrap();
        assert!(host.library.slot(&removed).is_none());
        assert_eq!(host.library.current().unwrap().pages[0].slots.len(), 31);
    }
    #[test]
    fn device_coordinates_do_not_alias_outside_declared_columns() {
        for model in Model::all() {
            assert_eq!(
                position_index(*model, "Keypad", model.columns() - 1, model.rows() - 1),
                Some(model.key_count() - 1)
            );
            assert_eq!(position_index(*model, "Keypad", model.columns(), 0), None);
        }
        assert_eq!(position_index(Model::Neo, "Neo", 1, 0), Some(1));
        assert_eq!(position_index(Model::Neo, "Encoder", 0, 0), None);
        assert_eq!(position_index(Model::Galleon, "Encoder", 0, 1), Some(2));
        assert_eq!(position_index(Model::Galleon, "Encoder", 1, 1), Some(3));
        assert_eq!(position_index(Model::Galleon, "Encoder", 2, 0), None);
        assert_eq!(position_index(Model::Galleon, "Encoder", 0, 2), None);
    }
}

#[cfg(test)]
mod transaction_tests;
