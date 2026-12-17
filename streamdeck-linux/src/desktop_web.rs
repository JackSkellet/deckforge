//! Native WebKit editor shell. Devices, profiles and plugin policy stay in Host.
#[path = "desktop_canvas.rs"]
mod canvas;
use crate::{host::Controller, instance::Command, window::Window};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::run_return::EventLoopExtRunReturn,
    window::{Theme, WindowBuilder},
};
use wry::{PageLoadEvent, WebViewBuilder};

const MAX_IPC: usize = 1024 * 1024;
const POLL: Duration = Duration::from_millis(200);
const IDLE_POLL: Duration = Duration::from_secs(1);
const REDRAW_MIN_INTERVAL: Duration = Duration::from_millis(50);
const BRIDGE: &str = r#"(() => {
if (window !== window.top || window.deckforge) return;
let next=0,lastSnapshot=null;const pending=new Map(),listeners=new Set();
Object.defineProperty(window,'__deckforgeReceive',{value:message=>{
 const item=pending.get(message.id);if(!item)return;pending.delete(message.id);clearTimeout(item.timer);
 if(message.error!==undefined)item.reject(new Error(message.error));else item.resolve(message.result);
}});
Object.defineProperty(window,'__deckforgeSnapshot',{value:snapshot=>{
 lastSnapshot=snapshot;for(const listener of listeners){try{listener(snapshot)}catch(error){console.error(error)}}
}});
const api=Object.freeze({
 request(method,payload={}){
  if(pending.size>=128)return Promise.reject(new Error('Too many pending editor requests'));
  const id=++next;return new Promise((resolve,reject)=>{
   const timer=setTimeout(()=>{pending.delete(id);reject(new Error('Editor request timed out'))},300000);
   pending.set(id,{resolve,reject,timer});
   try{const body=JSON.stringify({id,method,payload});if(new TextEncoder().encode(body).length>1048576)throw new Error('Editor request exceeds 1 MiB');window.ipc.postMessage(body)}catch(error){clearTimeout(timer);pending.delete(id);reject(error)}
  });
 },
 onSnapshot(listener){listeners.add(listener);if(lastSnapshot!==null)listener(lastSnapshot);return()=>listeners.delete(listener)}
});
Object.defineProperty(window,'deckforge',{value:api});
window.addEventListener('deckforge-ready',()=>api.request('ui_ready').catch(console.error));
})();"#;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    id: Value,
    method: String,
    #[serde(default)]
    payload: Value,
}
#[derive(Clone)]
enum UiEvent {
    Wake,
    Snapshot,
    Reply {
        generation: u64,
        script: String,
    },
    Loaded(u64),
    Ready(u64),
    TestDone {
        generation: u64,
        result: Value,
    },
    CaptureDone(std::result::Result<(), String>),
    FileDrag {
        generation: u64,
        event: wry::DragDropEvent,
    },
}
struct Latest {
    snapshot: Value,
    script: String,
}
struct Shared {
    latest: Mutex<Latest>,
    proxy: Mutex<Option<EventLoopProxy<UiEvent>>>,
    ui_state: Mutex<Value>,
    file_notice: Mutex<Option<Value>>,
    action_files: Mutex<crate::desktop_action_file::Manager>,
    backup_files: Mutex<crate::desktop_backup_file::Manager>,
    stop: AtomicBool,
    running: AtomicBool,
    editor_open: AtomicBool,
    refresh_queued: AtomicBool,
    snapshot_queued: AtomicBool,
    picker: AtomicBool,
    importing_reference: AtomicBool,
    looking_up_plugin: AtomicBool,
    obs_busy: AtomicBool,
}
impl Shared {
    fn notify(&self, event: UiEvent) {
        if let Some(proxy) = self.proxy.lock().unwrap().as_ref() {
            let _ = proxy.send_event(event);
        }
    }
}
enum Job {
    Request {
        generation: u64,
        request: Request,
    },
    ApplicationIcon {
        generation: u64,
        id: Value,
        path: std::result::Result<Option<PathBuf>, String>,
    },
    Refresh,
    OpenFile(PathBuf),
}
struct Worker {
    sender: mpsc::SyncSender<Job>,
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        let _ = self.sender.try_send(Job::Refresh);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
impl Worker {
    fn start(
        controller: Controller,
        state: &Path,
        window: Window,
        initial_file: Option<&Path>,
    ) -> Result<Self> {
        let (sender, receiver) = mpsc::sync_channel(64);
        let shared = Arc::new(Shared {
            latest: Mutex::new(Latest {
                snapshot: Value::Null,
                script: String::new(),
            }),
            proxy: Mutex::new(None),
            ui_state: Mutex::new(canvas::load(state)),
            file_notice: Mutex::new(None),
            action_files: Mutex::new(Default::default()),
            backup_files: Mutex::new(Default::default()),
            stop: AtomicBool::new(false),
            running: AtomicBool::new(true),
            editor_open: AtomicBool::new(false),
            refresh_queued: AtomicBool::new(false),
            snapshot_queued: AtomicBool::new(false),
            picker: AtomicBool::new(false),
            importing_reference: AtomicBool::new(false),
            looking_up_plugin: AtomicBool::new(false),
            obs_busy: AtomicBool::new(false),
        });
        let redraw = shared.clone();
        let redraw_sender = sender.clone();
        controller.on_redraw(move || {
            if !redraw.refresh_queued.swap(true, Ordering::AcqRel)
                && redraw_sender.try_send(Job::Refresh).is_err()
            {
                redraw.refresh_queued.store(false, Ordering::Release);
            }
        });
        let work = shared.clone();
        let state = state.to_owned();
        let initial_file = initial_file.map(Path::to_owned);
        let thread = std::thread::Builder::new()
            .name("desktop-bridge".into())
            .spawn(move || {
                let mut icon_watch=crate::icon_pack_watch::Watch::new(state.join("icon-packs"));
                if let Some(path)=initial_file {
                    let result=open_file(&controller,&work,&path,None);
                    let message=match &result {Ok(m)=>m.clone(),Err(e)=>format!("Could not open file: {e}")};
                    *work.file_notice.lock().unwrap()=Some(json!({"id":uuid::Uuid::new_v4().to_string(),"error":result.is_err(),"message":message}));
                }
                let mut next_refresh_at = Instant::now();
                let mut deferred_refresh = false;
                if work.editor_open.load(Ordering::Acquire) {
                    refresh(&controller, &work, &window, &mut icon_watch);
                    next_refresh_at = Instant::now() + REDRAW_MIN_INTERVAL;
                } else {
                    refresh_running(&controller, &work, &window);
                }
                while !work.stop.load(Ordering::Acquire) {
                    let editor_open = work.editor_open.load(Ordering::Acquire);
                    let wait = if !editor_open {
                        deferred_refresh = false;
                        IDLE_POLL
                    } else if deferred_refresh {
                        next_refresh_at.saturating_duration_since(Instant::now())
                    } else {
                        POLL
                    };
                    let mut force_refresh = false;
                    let mut wants_refresh = false;
                    match receiver.recv_timeout(wait) {
                        Ok(Job::ApplicationIcon { generation, id, path }) => {
                            let result = path.map_err(anyhow::Error::msg).and_then(|path| {
                                path.map(|p| crate::system_app::icon_png(&p)).transpose()
                            }).map(|icon| json!(icon));
                            reply(&work, generation, id, result);
                        }
                        Ok(Job::Request {
                            generation,
                            request,
                        }) => {
                            if request.method == "pick_file" {
                                if work.picker.swap(true, Ordering::AcqRel) {
                                    reply(
                                        &work,
                                        generation,
                                        request.id,
                                        Err(anyhow::anyhow!("A file dialog is already open")),
                                    );
                                    continue;
                                }
                                let picker = work.clone();
                                std::thread::spawn(move || {
                                    let result = pick_file(&request.payload);
                                    picker.picker.store(false, Ordering::Release);
                                    reply(&picker, generation, request.id, result);
                                });
                            } else if request.method == "obs_bridge" {
                                if work.obs_busy.swap(true, Ordering::AcqRel) {
                                    reply(&work, generation, request.id, Err(anyhow::anyhow!("An OBS request is already running")));
                                    continue;
                                }
                                let obs = work.clone();
                                let id = request.id.clone();
                                let spawned = std::thread::Builder::new().name("obs-bridge".into()).spawn(move || {
                                    let result = crate::obs_bridge::request(&request.payload);
                                    obs.obs_busy.store(false, Ordering::Release);
                                    reply(&obs, generation, request.id, result);
                                });
                                if let Err(error) = spawned {
                                    work.obs_busy.store(false, Ordering::Release);
                                    reply(&work, generation, id, Err(error.into()));
                                }
                            } else if request.method == "missing_plugin_lookup" {
                                if work.looking_up_plugin.swap(true, Ordering::AcqRel) {
                                    reply(&work, generation, request.id, Err(anyhow::anyhow!("A plugin lookup is already running")));
                                    continue;
                                }
                                let lookup = work.clone();
                                let lookup_controller = controller.clone();
                                let request_id = request.id.clone();
                                let spawned = std::thread::Builder::new().name("missing-plugin-lookup".into()).spawn(move || {
                                    let result = lookup_controller.missing_plugin_lookup(request.payload);
                                    lookup.looking_up_plugin.store(false, Ordering::Release);
                                    reply(&lookup, generation, request.id, result);
                                });
                                if let Err(error) = spawned {
                                    work.looking_up_plugin.store(false, Ordering::Release);
                                    reply(&work, generation, request_id, Err(error.into()));
                                }
                            } else if matches!(
                                request.method.as_str(),
                                "reference_import"
                                    | "plugin_update_prepare"
                                    | "plugin_rollback_prepare"
                            ) {
                                if work.importing_reference.swap(true, Ordering::AcqRel) {
                                    reply(
                                        &work,
                                        generation,
                                        request.id,
                                        Err(anyhow::anyhow!(
                                            "An installer or package is already being inspected"
                                        )),
                                    );
                                    continue;
                                }
                                let importer = work.clone();
                                let importer_controller = controller.clone();
                                let request_id = request.id.clone();
                                let spawned = std::thread::Builder::new()
                                    .name("reference-import".into())
                                    .spawn(move || {
                                        let result = if request.method == "reference_import" {
                                            import_reference(&importer_controller, request.payload)
                                        } else {
                                            importer_controller.prepare_plugin_update(
                                                request.payload,
                                                request.method == "plugin_rollback_prepare",
                                            )
                                        };
                                        importer
                                            .importing_reference
                                            .store(false, Ordering::Release);
                                        reply(&importer, generation, request.id, result);
                                    });
                                if let Err(error) = spawned {
                                    work.importing_reference.store(false, Ordering::Release);
                                    reply(&work, generation, request_id, Err(error.into()));
                                }
                            } else {
                                let result = dispatch(
                                    &controller,
                                    &state,
                                    &window,
                                    &work,
                                    &request.method,
                                    request.payload,
                                );
                                reply(&work, generation, request.id, result);
                                if request.method == "ui_ready" {
                                    work.notify(UiEvent::Ready(generation));
                                }
                                force_refresh = true;
                            }
                        }
                        Ok(Job::OpenFile(path)) => {
                            let result = open_file(&controller, &work, &path, None);
                            let message = match &result { Ok(message)=>message.clone(),Err(error)=>format!("Could not open file: {error}") };
                            *work.file_notice.lock().unwrap() = Some(json!({"id":uuid::Uuid::new_v4().to_string(),"error":result.is_err(),"message":message}));
                            force_refresh = true;
                        }
                        Ok(Job::Refresh) => {
                            work.refresh_queued.store(false, Ordering::Release);
                            wants_refresh = true;
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            wants_refresh = true;
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                    if !work.editor_open.load(Ordering::Acquire) {
                        deferred_refresh = false;
                        refresh_running(&controller, &work, &window);
                    } else if force_refresh {
                        deferred_refresh = false;
                        refresh(&controller, &work, &window, &mut icon_watch);
                        next_refresh_at = Instant::now() + REDRAW_MIN_INTERVAL;
                    } else if wants_refresh {
                        let now = Instant::now();
                        if now >= next_refresh_at {
                            deferred_refresh = false;
                            refresh(&controller, &work, &window, &mut icon_watch);
                            next_refresh_at = now + REDRAW_MIN_INTERVAL;
                        } else {
                            deferred_refresh = true;
                        }
                    }
                }
            })?;
        Ok(Self {
            sender,
            shared,
            thread: Some(thread),
        })
    }
}
fn refresh_running(controller: &Controller, shared: &Shared, window: &Window) -> bool {
    let running = controller.is_running();
    shared.running.store(running, Ordering::Release);
    if !running {
        window.request(Command::Quit);
    }
    running
}
fn refresh(
    controller: &Controller,
    shared: &Shared,
    window: &Window,
    icons: &mut crate::icon_pack_watch::Watch,
) {
    if !refresh_running(controller, shared, window) {
        return;
    }
    let mut snapshot = controller.snapshot();
    snapshot["icon_library"] = json!(icons.poll());
    snapshot["pending_action_file"] = shared.action_files.lock().unwrap().snapshot();
    snapshot["pending_backup_review"] = shared.backup_files.lock().unwrap().snapshot();
    if let Some(notice) = shared.file_notice.lock().unwrap().as_ref() {
        snapshot["file_open"] = notice.clone();
    }
    let mut latest = shared.latest.lock().unwrap();
    if latest.snapshot != snapshot {
        latest.script = format!("window.__deckforgeSnapshot({});", js_json(&snapshot));
        latest.snapshot = snapshot;
        drop(latest);
        if !shared.snapshot_queued.swap(true, Ordering::AcqRel) {
            shared.notify(UiEvent::Snapshot);
        }
    }
}
fn reply(shared: &Shared, generation: u64, id: Value, result: Result<Value>) {
    let response = match result {
        Ok(result) => json!({"id":id,"result":result}),
        Err(error) => json!({"id":id,"error":error.to_string()}),
    };
    shared.notify(UiEvent::Reply {
        generation,
        script: format!("window.__deckforgeReceive({});", js_json(&response)),
    });
}
fn js_json(value: &Value) -> String {
    serde_json::to_string(value)
        .unwrap()
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}
fn trusted_document(uri: &str) -> bool {
    uri == "about:blank" || uri.starts_with("about:blank#")
}
fn valid_request_id(id: &Value) -> bool {
    id.as_u64().is_some() || id.as_str().is_some_and(|s| s.len() <= 128)
}

fn rejected_request_id(origin: &str, body: &str) -> Option<Value> {
    if !trusted_document(origin) || body.len() > MAX_IPC {
        return None;
    }
    let mut message: Value = serde_json::from_str(body).ok()?;
    let id = message.get_mut("id")?.take();
    valid_request_id(&id).then_some(id)
}

fn clear_restored_drafts(state: &mut Value) {
    let contexts: Vec<String> = state["drafts"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    if let Some(drafts) = state["textDrafts"].as_object_mut() {
        drafts.retain(|key, _| key.starts_with("global-font-settings:"));
    }
    if let Some(drafts) = state["formDrafts"].as_object_mut() {
        drafts.retain(|key, _| {
            key == "icon-composer:global"
                || (!key.starts_with("icon-composer:")
                    && !contexts.iter().any(|context| key.contains(context)))
        });
    }
}

fn parse_request(origin: &str, body: &str) -> Result<Request> {
    ensure!(
        trusted_document(origin),
        "Editor request came from an untrusted document"
    );
    ensure!(body.len() <= MAX_IPC, "Editor request exceeds 1 MiB");
    let request: Request = serde_json::from_str(body).context("Invalid editor request")?;
    ensure!(valid_request_id(&request.id), "Invalid editor request ID");
    ensure!(request.method.len() <= 64, "Invalid editor method");
    Ok(request)
}
fn import_reference(controller: &Controller, payload: Value) -> Result<Value> {
    let path = payload["path"].as_str().context("Installer path missing")?;
    let expected: Option<PathBuf> = serde_json::from_value(payload["expected"].clone())
        .context("Previous reference selection missing")?;
    Ok(serde_json::to_value(
        controller.import_reference(Path::new(path), expected.as_deref())?,
    )?)
}

fn open_file(
    controller: &Controller,
    shared: &Shared,
    path: &Path,
    device: Option<&str>,
) -> Result<String> {
    let device = device.map(str::to_owned).unwrap_or_else(|| {
        controller.snapshot()["device"]
            .as_str()
            .unwrap_or("")
            .to_owned()
    });
    if crate::file_open::kind(path)? == crate::file_open::Kind::Backup {
        ensure!(
            shared.action_files.lock().unwrap().snapshot().is_null()
                && controller.snapshot()["pending_icon_pack_review"].is_null(),
            "Finish or cancel the current import review before opening a backup"
        );
        shared
            .backup_files
            .lock()
            .unwrap()
            .prepare(controller, path, None)?;
        Ok("Review the backup before replacing profiles.".into())
    } else {
        ensure!(
            shared.backup_files.lock().unwrap().snapshot().is_null(),
            "Finish or cancel the backup review before opening another file"
        );
        if crate::file_open::kind(path)? == crate::file_open::Kind::Action {
            shared
                .action_files
                .lock()
                .unwrap()
                .prepare(controller, path, device, None)
        } else {
            controller.open_desktop_file_on(path, &device)
        }
    }
}

fn dispatch(
    controller: &Controller,
    state: &Path,
    window: &Window,
    shared: &Shared,
    method: &str,
    payload: Value,
) -> Result<Value> {
    match method {
        "snapshot" => {
            let cached = shared.latest.lock().unwrap().snapshot.clone();
            if cached.is_null() {
                Ok(controller.snapshot())
            } else {
                Ok(cached)
            }
        }
        "icon_packs" => controller.icon_packs(&payload),
        "icon_composer" => controller.icon_composer(&payload),
        "command_output" => controller.command_output(&payload),
        "application_catalog" => Ok(serde_json::to_value(crate::system_app::catalog())?),
        "profile_backups" => {
            let result = match payload["operation"].as_str() {
                Some("inspect") => shared.backup_files.lock().unwrap().prepare(
                    controller,
                    Path::new(payload["path"].as_str().context("Backup path missing")?),
                    payload["review_id"].as_str(),
                )?,
                Some("restore") => shared
                    .backup_files
                    .lock()
                    .unwrap()
                    .restore(controller, &payload)?,
                Some("cancel") => {
                    shared.backup_files.lock().unwrap().cancel(
                        payload["review_id"]
                            .as_str()
                            .context("Backup review missing")?,
                    )?;
                    *shared.file_notice.lock().unwrap() = Some(
                        json!({"id":uuid::Uuid::new_v4().to_string(),"error":false,"message":"Backup restore cancelled."}),
                    );
                    Value::Null
                }
                _ => controller.profile_backups(&payload)?,
            };
            if result["restored"] == true {
                let mut state = shared.ui_state.lock().unwrap();
                clear_restored_drafts(&mut state);
                state["drafts"] = json!({});
                state["selections"] = json!({});
                for key in [
                    "selected",
                    "libraryEdit",
                    "copyProfile",
                    "cropEdit",
                    "smartEdit",
                    "actionFileChoice",
                    "childAppearance",
                ] {
                    state[key] = Value::Null;
                }
                state["formDrafts"]["profile-backup-review"] = Value::Null;
            }
            Ok(result)
        }
        "bundled_plugins" => Ok(serde_json::to_value(crate::bundled_plugins::list()?)?),
        "fonts" => Ok(serde_json::to_value(crate::appearance::font_families()?)?),
        "marketplace" => {
            controller.marketplace_request(
                payload["action"]
                    .as_str()
                    .context("Marketplace action missing")?,
                None,
            )?;
            Ok(Value::Null)
        }
        "open_file" => {
            let path =
                crate::file_open::parse(payload["path"].as_str().context("File path missing")?)?;
            Ok(json!(open_file(
                controller,
                shared,
                &path,
                payload["device"].as_str()
            )?))
        }
        "action_file_prepare" => {
            let path = Path::new(payload["path"].as_str().context("Action file missing")?);
            let destination = serde_json::from_value(payload["destination"].clone())
                .context("Action destination missing")?;
            let device = payload["device"]
                .as_str()
                .context("Device missing")?
                .to_owned();
            Ok(json!(shared.action_files.lock().unwrap().prepare(
                controller,
                path,
                device,
                Some(destination)
            )?))
        }
        "action_file_choose" => {
            let result = shared.action_files.lock().unwrap().choose(
                controller,
                payload["id"].as_str().context("Pending import missing")?,
                usize::try_from(payload["root"].as_u64().context("Root selection missing")?)?,
            );
            let message = match &result {
                Ok(message) => message.clone(),
                Err(e) => e.to_string(),
            };
            *shared.file_notice.lock().unwrap() = Some(
                json!({"id":uuid::Uuid::new_v4().to_string(),"error":result.is_err(),"message":message}),
            );
            result.map(Value::String)
        }
        "action_file_cancel" => {
            shared
                .action_files
                .lock()
                .unwrap()
                .cancel(payload["id"].as_str().context("Pending import missing")?)?;
            *shared.file_notice.lock().unwrap() = Some(
                json!({"id":uuid::Uuid::new_v4().to_string(),"error":false,"message":"Action import cancelled."}),
            );
            Ok(Value::Null)
        }
        "appearance_preview" => controller.appearance_preview(payload),
        "image_crop" => {
            let result = controller.image_crop(payload.clone())?;
            if payload["mode"] == "save" {
                // Completion also clears the draft when its WebView was hidden
                // before receiving the reply; reopening must not revive it.
                let mut state = shared.ui_state.lock().unwrap();
                if state["cropEdit"]["context"] == payload["context"] {
                    state["cropEdit"] = Value::Null;
                }
            }
            Ok(result)
        }
        "mixer_control" => controller.mixer_control(payload),
        "command" => {
            ensure!(payload.is_object(), "Host command must be an object");
            let smart_save = (payload["command"] == "smart_config").then(|| payload.clone());
            controller.command(payload)?;
            if let Some(saved) = smart_save {
                let mut state = shared.ui_state.lock().unwrap();
                if state["smartEdit"]["device"] == saved["device"]
                    && state["smartEdit"]["expected"] == saved["expected"]
                {
                    state["smartEdit"] = Value::Null;
                }
            }
            Ok(Value::Null)
        }
        "action_icon" => {
            let uuid = payload["uuid"].as_str().context("Missing action UUID")?;
            ensure!(uuid.len() <= 512, "Invalid action UUID");
            let generation = payload
                .get("generation")
                .filter(|value| !value.is_null())
                .map(|value| value.as_u64().context("Invalid action generation"))
                .transpose()?;
            Ok(controller
                .action_icon(uuid, generation)?
                .map_or(Value::Null, Value::String))
        }
        "ui_state_get" => Ok(shared.ui_state.lock().unwrap().clone()),
        "ui_state_set" => {
            let value = payload.get("state").context("Missing editor state")?;
            ensure!(
                serde_json::to_vec(value)?.len() <= MAX_IPC,
                "Editor drafts exceed 1 MiB"
            );
            let mut ui_state = shared.ui_state.lock().unwrap();
            canvas::save(state, &ui_state, value).context("Save audio canvas layout")?;
            *ui_state = value.clone();
            Ok(Value::Null)
        }
        "window" => {
            let command = match payload["action"].as_str() {
                Some("hide") => Command::Hide,
                Some("quit") => Command::Quit,
                _ => bail!("Unknown window action"),
            };
            window.request(command);
            Ok(Value::Null)
        }
        "startup_status" | "startup_set" => {
            let simulate = {
                let latest = shared.latest.lock().unwrap();
                if latest.snapshot.is_null() {
                    drop(latest);
                    controller.snapshot()["simulate"] == true
                } else {
                    latest.snapshot["simulate"] == true
                }
            };
            let startup = crate::startup::Startup::current(state, simulate)?;
            let status = if method == "startup_set" {
                startup.set_enabled(
                    payload["enabled"]
                        .as_bool()
                        .context("Missing startup enabled flag")?,
                )?
            } else {
                startup.status()?
            };
            Ok(serde_json::to_value(status)?)
        }
        "open_url" => {
            let url = external_url(&payload)?;
            crate::external_url::open(&url)?;
            Ok(Value::Null)
        }
        "ui_ready" => Ok(Value::Null),
        _ => bail!("Unknown editor method: {method}"),
    }
}
fn external_url(payload: &Value) -> Result<String> {
    crate::external_url::validate(payload["url"].as_str().context("Missing link URL")?)
}

fn pick_file(payload: &Value) -> Result<Value> {
    let dialog = rfd::FileDialog::new();
    let path = match payload["kind"]
        .as_str()
        .context("Missing file dialog kind")?
    {
        "reference_installer" => dialog
            .add_filter("Stream Deck macOS installer", &["pkg"])
            .pick_file(),
        "icon_pack" => dialog
            .add_filter("Stream Deck icon pack", &["streamDeckIconPack"])
            .pick_file(),
        "plugin" => dialog
            .add_filter("Stream Deck plugin", &["streamDeckPlugin"])
            .pick_file(),
        "profile" => dialog
            .add_filter("Stream Deck profile", &["streamDeckProfile"])
            .pick_file(),
        "profile_backup" => dialog
            .add_filter("Stream Deck profiles backup", &["streamDeckProfilesBackup"])
            .pick_file(),
        "export_backup" => dialog
            .add_filter("Stream Deck profiles backup", &["streamDeckProfilesBackup"])
            .set_file_name("Profiles.streamDeckProfilesBackup")
            .save_file(),
        "action" => dialog
            .add_filter("Stream Deck action", &["streamDeckAction"])
            .pick_file(),
        "export_action" => dialog
            .add_filter("Stream Deck action", &["streamDeckAction"])
            .set_file_name("Action.streamDeckAction")
            .save_file(),
        "export_icon" => dialog
            .add_filter("PNG image", &["png"])
            .set_file_name("icon.png")
            .save_file(),
        "image" => dialog
            .add_filter(
                "Image",
                &["png", "jpg", "jpeg", "gif", "svg", "webp", "apng"],
            )
            .pick_file(),
        "audio" => dialog
            .add_filter("Audio", &["wav", "mp3", "ogg", "flac", "m4a"])
            .pick_file(),
        "directory" => dialog.pick_folder(),
        "export_profile" => dialog
            .add_filter("Stream Deck profile", &["streamDeckProfile"])
            .set_file_name("Profile.streamDeckProfile")
            .save_file(),
        "file" => dialog.pick_file(),
        _ => bail!("Unknown file dialog kind"),
    };
    path.map(|path| {
        path.to_str()
            .map(str::to_owned)
            .context("Selected path is not UTF-8")
    })
    .transpose()
    .map(|path| path.map_or(Value::Null, Value::String))
}
fn protected_html(html: &str) -> String {
    let policy = r#"<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'">"#;
    if let Some(index) = html.find("<head>") {
        let at = index + 6;
        format!("{}{}{}", &html[..at], policy, &html[at..])
    } else {
        format!("{policy}{html}")
    }
}

/// Runs on the process main thread. HTML is embedded by the caller; no editor
/// HTTP listener or external browser is created. Background start creates no GUI.
pub fn run(
    controller: Controller,
    state: &Path,
    background: bool,
    html: &str,
    initial_file: Option<&Path>,
) -> Result<()> {
    let window = Window::new(!background);
    window.track_smart_visibility(controller.smart_visibility());
    controller.set_editor_visible(!background);
    let endpoint = window.clone();
    let link_window = window.clone();
    let link_controller = controller.clone();
    let visibility_controller = controller.clone();
    let worker = Worker::start(controller, state, window.clone(), initial_file)?;
    let file_sender = worker.sender.clone();
    let file_window = window.clone();
    let _instance = crate::instance::spawn_with_files(
        state,
        Arc::new(move |command| Ok(endpoint.request(command))),
        Arc::new(move |uri| {
            let link = crate::deep_link::DeepLink::parse(uri)?;
            let delivery = link_controller.deliver_deep_link(uri);
            if !link.hidden {
                link_window.request(Command::Show);
            }
            delivery?;
            Ok(serde_json::json!({"accepted": true}))
        }),
        Arc::new(move |path| {
            file_sender
                .try_send(Job::OpenFile(path.to_owned()))
                .context("Editor is busy; try opening the file again")?;
            file_window.request(Command::Show);
            Ok(json!({"accepted":true,"queued":true}))
        }),
    )?;
    let tray_window = window.clone();
    let _tray = match crate::tray::spawn(Arc::new(move |event| tray_window.tray(event))) {
        Ok(tray) => Some(tray),
        Err(error) => {
            window.tray(crate::tray::Event::Error(error.to_string()));
            None
        }
    };
    let capture = std::env::var_os("DECKFORGE_CAPTURE").map(PathBuf::from);
    ensure!(
        !background || capture.is_none(),
        "A screenshot requires a visible editor"
    );
    let test_script = std::env::var_os("DECKFORGE_WEBVIEW_TEST_SCRIPT")
        .map(PathBuf::from)
        .map(fs::read_to_string)
        .transpose()
        .context("Read editor fixture script")?;
    ensure!(
        test_script.as_ref().is_none_or(|s| s.len() <= MAX_IPC),
        "Editor fixture script exceeds 1 MiB"
    );
    let test_result = std::env::var_os("DECKFORGE_WEBVIEW_TEST_RESULT").map(PathBuf::from);
    ensure!(
        test_script.is_none() || test_result.is_some(),
        "Editor fixture script requires a result path"
    );
    let mut event_loop = None;
    let mut capture_result = None;
    let html = protected_html(html);
    eprintln!("Native background host ready");
    while worker.shared.running.load(Ordering::Acquire) && !window.quitting() {
        if !window.wait() {
            continue;
        }
        visibility_controller.set_editor_visible(true);
        worker.shared.editor_open.store(true, Ordering::Release);
        if !worker.shared.refresh_queued.swap(true, Ordering::AcqRel)
            && worker.sender.try_send(Job::Refresh).is_err()
        {
            worker.shared.refresh_queued.store(false, Ordering::Release);
        }
        if event_loop.is_none() {
            event_loop = Some(EventLoopBuilder::<UiEvent>::with_user_event().build());
        }
        let event_loop = event_loop.as_mut().unwrap();
        let proxy = event_loop.create_proxy();
        *worker.shared.proxy.lock().unwrap() = Some(proxy.clone());
        let native = WindowBuilder::new()
            .with_title("Deckforge · Stream Deck+")
            .with_window_icon(Some(crate::window::icon()?))
            .with_theme(Some(Theme::Dark))
            .with_inner_size(LogicalSize::new(1180.0, 850.0))
            .with_min_inner_size(LogicalSize::new(760.0, 620.0))
            .build(event_loop)
            .context("Create native editor window")?;
        let generation = window.request(Command::Status)["editor_generation"]
            .as_u64()
            .unwrap_or(0)
            + 1;
        let sender = worker.sender.clone();
        let ipc_proxy = proxy.clone();
        let load_proxy = proxy.clone();
        let drag_proxy = proxy.clone();
        let testing = test_script.is_some();
        let builder = WebViewBuilder::new()
            .with_html(&html)
            .with_background_color((19, 23, 29, 255))
            .with_initialization_script(BRIDGE)
            .with_navigation_handler(|uri| trusted_document(&uri))
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_ipc_handler(move |request| {
                match parse_request(&request.uri().to_string(), request.body()) {
                    Ok(request) if testing && request.method == "_test_progress" => {
                        eprintln!("Native fixture progress: {}", js_json(&request.payload));
                        let _ = ipc_proxy.send_event(UiEvent::Reply {
                            generation,
                            script: format!(
                                "window.__deckforgeReceive({});",
                                js_json(&json!({"id":request.id,"result":null}))
                            ),
                        });
                    }
                    Ok(request) if testing && request.method == "_test_result" => {
                        let _ = ipc_proxy.send_event(UiEvent::TestDone {
                            generation,
                            result: request.payload,
                        });
                    }
                    Ok(request) => {
                        let id = request.id.clone();
                        let job = if request.method == "application_icon" {
                            Job::ApplicationIcon {
                                generation,
                                id: id.clone(),
                                path: crate::system_app::icon_path(
                                    request.payload["desktop"].as_str().unwrap_or(""),
                                )
                                .map_err(|e| e.to_string()),
                            }
                        } else {
                            Job::Request {
                                generation,
                                request,
                            }
                        };
                        if sender.try_send(job).is_err() {
                            let _ = ipc_proxy.send_event(UiEvent::Reply {
                                generation,
                                script: format!(
                                    "window.__deckforgeReceive({});",
                                    js_json(
                                        &json!({"id":id,"error":"Editor worker is busy; try again"})
                                    )
                                ),
                            });
                        }
                    }
                    Err(error) => {
                        if let Some(id) =
                            rejected_request_id(&request.uri().to_string(), request.body())
                        {
                            let _ = ipc_proxy.send_event(UiEvent::Reply {
                                generation,
                                script: format!(
                                    "window.__deckforgeReceive({});",
                                    js_json(&json!({"id":id,"error":error.to_string()}))
                                ),
                            });
                        } else {
                            eprintln!("Editor bridge rejected request: {error}");
                        }
                    }
                }
            })
            .with_on_page_load_handler(move |event, url| {
                if matches!(event, PageLoadEvent::Finished) && trusted_document(&url) {
                    let _ = load_proxy.send_event(UiEvent::Loaded(generation));
                }
            });
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let webview = builder
            .build_gtk(
                native
                    .default_vbox()
                    .context("Native editor has no GTK container")?,
            )
            .context("Create native editor WebKit view")?;
        use wry::WebViewExtUnix;
        crate::desktop_file_drop::connect(&webview.webview(), move |event| {
            let _ = drag_proxy.send_event(UiEvent::FileDrag { generation, event });
        });
        let wake_proxy = proxy.clone();
        window.attach_wakeup(Arc::new(move || {
            let _ = wake_proxy.send_event(UiEvent::Wake);
        }));
        let mut loaded = false;
        let mut ready = false;
        let mut tested = false;
        let mut capture_at = None;
        let mut capturing = false;
        let started = Instant::now();
        eprintln!("Native editor ready");
        let exit=event_loop.run_return(|event,_,flow|{
            *flow=ControlFlow::WaitUntil(Instant::now()+POLL);
            match event {
                Event::UserEvent(UiEvent::Wake)=>{},
                Event::UserEvent(UiEvent::Snapshot)=>{
                    worker.shared.snapshot_queued.store(false,Ordering::Release);
                    if loaded {let script=worker.shared.latest.lock().unwrap().script.clone();if !script.is_empty(){let _=webview.evaluate_script(&script);}}
                }
                Event::UserEvent(UiEvent::Reply{generation:reply_generation,script}) if reply_generation==generation=>{let _=webview.evaluate_script(&script);}
                Event::UserEvent(UiEvent::Loaded(current)) if current==generation=>{
                    loaded=true;worker.shared.snapshot_queued.store(false,Ordering::Release);
                    let script=worker.shared.latest.lock().unwrap().script.clone();if !script.is_empty(){let _=webview.evaluate_script(&script);}
                }
                Event::UserEvent(UiEvent::Ready(current)) if current==generation&&!ready=>{
                    ready=true;
                    if let Some(script)=&test_script {
                        // Explicit local fixture code runs through native evaluation;
                        // the application CSP still forbids JavaScript eval.
                        let wrapper=format!("(async()=>{{\n{script}\n}})().then(result=>window.deckforge.request('_test_result',{{ok:true,result}}),error=>window.deckforge.request('_test_result',{{ok:false,error:String(error)}}));");
                        let _=webview.evaluate_script(&wrapper);
                    }else{tested=true;capture_at=Some(Instant::now()+Duration::from_millis(500));}
                }
                Event::UserEvent(UiEvent::TestDone{generation:current,result}) if current==generation=>{
                    tested=true;capture_at=Some(Instant::now()+Duration::from_millis(500));
                    if let Some(path)=test_result.clone(){std::thread::spawn(move||{if let Err(error)=fs::write(path,serde_json::to_vec_pretty(&result).unwrap()){eprintln!("Editor fixture result: {error}");}});}
                }
                Event::UserEvent(UiEvent::FileDrag{generation:current,event}) if current==generation&&ready=>{
                    use webkit2gtk::WebViewExt;
                    use wry::WebViewExtUnix;
                    let data=crate::desktop_file_drop::payload(&event,webview.webview().zoom_level());
                    let _=webview.evaluate_script(&format!("window.dispatchEvent(new CustomEvent('deckforge-file-drag',{{detail:{}}}));",js_json(&data)));
                }
                Event::UserEvent(UiEvent::CaptureDone(result))=>{capture_result=Some(result);window.request(Command::Quit);}
                Event::WindowEvent{window_id,event:WindowEvent::CloseRequested,..} if window_id==native.id()=>{window.request(Command::Hide);}
                _=>{}
            }
            if capture.is_some()&&loaded&&ready&&tested&&!capturing&&capture_at.is_some_and(|at|Instant::now()>=at) {
                capturing=true;capture_webkit(&webview,capture.clone().unwrap(),proxy.clone());
            }
            if capture.is_some()&&started.elapsed()>Duration::from_secs(20)&&capture_result.is_none(){capture_result=Some(Err("Native WebKit screenshot timed out before the editor rendered".into()));window.request(Command::Quit);}
            window.minimized(native.is_minimized());
            let (keep_open,focus)=window.presentation();
            if !keep_open||!worker.shared.running.load(Ordering::Acquire){*flow=ControlFlow::Exit;}
            else if focus{window.minimized(false);native.set_minimized(false);native.set_focus();}
        });
        *worker.shared.proxy.lock().unwrap() = None;
        worker.shared.editor_open.store(false, Ordering::Release);
        worker
            .shared
            .snapshot_queued
            .store(false, Ordering::Release);
        {
            let mut latest = worker.shared.latest.lock().unwrap();
            latest.snapshot = Value::Null;
            latest.script.clear();
        }
        visibility_controller.set_editor_visible(false);
        {
            use webkit2gtk::WebViewExt;
            use wry::WebViewExtUnix;
            webview.webview().terminate_web_process();
        }
        drop(webview);
        drop(native);
        // The GTK loop has stopped. Drain queued GTK/GLib/WebKit teardown
        // callbacks and flush surface destruction before sleeping in background
        // mode, so WebKitWebProcess, VBlankMonitor, and ghost KWin surfaces do
        // not linger while hidden.
        drain_gtk_teardown();
        window.detach();
        ensure!(
            exit == 0,
            "Native editor event loop exited with code {exit}"
        );
    }
    if capture.is_some() {
        capture_result
            .context("Editor closed before screenshot completed")?
            .map_err(anyhow::Error::msg)?;
    }
    Ok(())
}
fn drain_gtk_teardown() {
    let context = gtk::glib::MainContext::default();
    let deadline = Instant::now() + Duration::from_millis(250);
    let mut idle_rounds = 0u8;
    while Instant::now() < deadline {
        let mut progressed = false;
        while context.iteration(false) {
            progressed = true;
        }
        if let Some(display) = gtk::gdk::Display::default() {
            display.flush();
        }
        if progressed {
            idle_rounds = 0;
        } else {
            idle_rounds += 1;
            if idle_rounds >= 5 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
fn capture_webkit(view: &wry::WebView, path: PathBuf, proxy: EventLoopProxy<UiEvent>) {
    use webkit2gtk::WebViewExt;
    use wry::WebViewExtUnix;
    view.webview().snapshot(
        webkit2gtk::SnapshotRegion::Visible,
        webkit2gtk::SnapshotOptions::empty(),
        None::<&webkit2gtk::gio::Cancellable>,
        move |result| {
            let result = result
                .map_err(|error| error.to_string())
                .and_then(|surface| {
                    let mut bytes = Vec::new();
                    surface
                        .write_to_png(&mut bytes)
                        .map_err(|error| error.to_string())?;
                    Ok(bytes)
                });
            std::thread::spawn(move || {
                let result = result
                    .and_then(|bytes| fs::write(path, bytes).map_err(|error| error.to_string()));
                let _ = proxy.send_event(UiEvent::CaptureDone(result));
            });
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejected_editor_messages_correlate_errors_only_for_valid_ids() {
        let body = r#"{"id":17,"method":false}"#;
        assert!(parse_request("about:blank", body).is_err());
        assert_eq!(rejected_request_id("about:blank", body), Some(json!(17)));
        assert_eq!(rejected_request_id("https://example.com", body), None);
        assert_eq!(rejected_request_id("about:blank", r#"{"id":[]}"#), None);
    }

    #[test]
    fn restore_keeps_global_drafts_and_clears_child_contexts() {
        let mut state = json!({
            "drafts":{"known-child":{}},
            "textDrafts":{"child:unknown":1,"global-font-settings:family":2},
            "formDrafts":{"icon-composer:global":3,"icon-composer:unknown-child":4,"edit:known-child":5,"independent":6}
        });
        clear_restored_drafts(&mut state);
        assert_eq!(
            state["textDrafts"],
            json!({"global-font-settings:family":2})
        );
        assert_eq!(
            state["formDrafts"],
            json!({"icon-composer:global":3,"independent":6})
        );
    }

    #[test]
    fn bridge_rejects_remote_documents_large_bodies_and_invalid_ids() {
        let body = r#"{"id":1,"method":"snapshot","payload":{}}"#;
        assert!(parse_request("about:blank", body).is_ok());
        assert!(parse_request("https://example.com", body).is_err());
        assert!(parse_request("about:blank.attacker", body).is_err());
        assert!(parse_request("about:blank", &"x".repeat(MAX_IPC + 1)).is_err());
        assert!(parse_request("about:blank", r#"{"id":{},"method":"snapshot"}"#).is_err());
    }
    #[test]
    fn external_links_are_not_shell_commands_or_local_files() {
        assert_eq!(
            external_url(&json!({"url":"https://docs.elgato.com/streamdeck/"})).unwrap(),
            "https://docs.elgato.com/streamdeck/"
        );
        for url in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,test",
            "https:\n",
        ] {
            assert!(external_url(&json!({"url":url})).is_err());
        }
    }
    #[test]
    fn replies_keep_source_looking_settings_as_data() {
        let value = json!({"id":7,"result":"\";window.close();\u{2028}x"});
        let encoded = js_json(&value);
        assert_eq!(serde_json::from_str::<Value>(&encoded).unwrap(), value);
        assert!(encoded.contains("\\u2028"));
    }
    #[test]
    fn editor_policy_blocks_remote_code_frames_and_connections() {
        let html = protected_html("<!doctype html><html><head></head><body>Editor</body></html>");
        assert!(html.contains("connect-src 'none'"));
        assert!(html.contains("frame-src 'none'"));
        assert!(html.find("Content-Security-Policy").unwrap() < html.find("</head>").unwrap());
    }
}
