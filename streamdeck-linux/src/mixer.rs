//! Original opt-in audio matrix using PulseAudio's generic graph primitives.
//! No Wave Link settings/curve compatibility is claimed. Percentages represent
//! linear amplitude. System default devices are never modified.
#[path = "mixer/backend.rs"]
mod backend;
#[path = "mixer/control.rs"]
pub mod control;
#[path = "mixer/discovery.rs"]
mod discovery;
#[path = "mixer/patchbay.rs"]
pub mod patchbay;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub connections: Vec<patchbay::Connection>,
    pub monitoring: Monitoring,
    pub fade_ms: u32,
    pub enabled: bool,
    pub channels: Vec<Channel>,
    pub mixes: Vec<Mix>,
    pub routes: Vec<Route>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            connections: vec![],
            monitoring: Monitoring::default(),
            fade_ms: 0,
            enabled: false,
            channels: vec![],
            mixes: vec![
                Mix {
                    id: "monitor".into(),
                    name: "Monitor".into(),
                    ..Mix::default()
                },
                Mix {
                    id: "stream".into(),
                    name: "Stream".into(),
                    ..Mix::default()
                },
            ],
            routes: vec![],
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Monitoring {
    pub output: Option<String>,
    pub mix: Option<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Channel {
    pub capture_unassigned: bool,
    pub linked: bool,
    pub id: String,
    pub name: String,
    pub apps: Vec<AppSelector>,
    pub sources: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Mix {
    pub output_controls: BTreeMap<String, OutputControl>,
    pub id: String,
    pub name: String,
    pub outputs: Vec<String>,
    pub volume: f64,
    pub muted: bool,
}
impl Default for Mix {
    fn default() -> Self {
        Self {
            output_controls: BTreeMap::new(),
            id: String::new(),
            name: String::new(),
            outputs: vec![],
            volume: 100.0,
            muted: false,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct OutputControl {
    pub volume: f64,
    pub muted: bool,
}
impl Default for OutputControl {
    fn default() -> Self {
        Self {
            volume: 100.0,
            muted: false,
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Level {
    pub peak: f32,
    pub available: bool,
}
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Levels {
    pub channels: BTreeMap<String, Level>,
    pub mixes: BTreeMap<String, Level>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(tag = "field", content = "value", rename_all = "snake_case")]
pub enum AppSelector {
    ApplicationId(String),
    ProcessBinary(String),
    DesktopApplication(String),
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Route {
    pub channel: String,
    pub mix: String,
    pub volume: f64,
    pub muted: bool,
}
impl Default for Route {
    fn default() -> Self {
        Self {
            channel: String::new(),
            mix: String::new(),
            volume: 100.0,
            muted: false,
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Device {
    pub channels: Vec<String>,
    pub muted: bool,
    pub name: String,
    pub description: String,
    pub owned: bool,
    pub monitor: bool,
}
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct App {
    pub index: u32,
    pub name: String,
    pub application_id: Option<String>,
    pub process_binary: Option<String>,
    pub desktop_application: Option<String>,
    pub sink: String,
}
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct InstalledApplication {
    pub id: String,
    pub name: String,
    pub detected: bool,
}
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Snapshot {
    pub recording_sources: BTreeMap<String, String>,
    pub applications: Vec<InstalledApplication>,
    pub levels: Levels,
    pub fading: bool,
    pub config: Config,
    pub connected: bool,
    pub active: bool,
    pub sinks: Vec<Device>,
    pub sources: Vec<Device>,
    pub apps: Vec<App>,
    pub warnings: Vec<String>,
    pub error: Option<String>,
}
impl Config {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.fade_ms <= 10_000,
            "Fade duration must be 0–10000 milliseconds"
        );
        ensure!(
            self.channels.len() <= 128,
            "At most 128 mixer channels are supported"
        );
        ensure!(self.mixes.len() <= 64, "At most 64 mixes are supported");
        let mut channels = BTreeSet::new();
        let mut mixes = BTreeSet::new();

        for c in &self.channels {
            valid_id(&c.id)?;
            valid_label(&c.name)?;
            ensure!(channels.insert(&c.id), "Duplicate channel ID");
            let mut selectors = BTreeSet::new();
            let mut sources = BTreeSet::new();
            for a in &c.apps {
                let v = match a {
                    AppSelector::ApplicationId(v)
                    | AppSelector::ProcessBinary(v)
                    | AppSelector::DesktopApplication(v) => v,
                };
                valid_external(v)?;
                ensure!(selectors.insert(a), "Duplicate app selector in one channel");
            }
            for source in &c.sources {
                valid_external(source)?;
                ensure!(
                    !source.starts_with('@'),
                    "Select an exact source, not a default-device alias"
                );
                ensure!(
                    !source.starts_with("deckforge."),
                    "Mixer outputs cannot feed mixer inputs"
                );
                ensure!(sources.insert(source), "Duplicate source in one channel");
            }
        }
        for m in &self.mixes {
            valid_id(&m.id)?;
            valid_label(&m.name)?;
            valid_volume(m.volume)?;
            ensure!(
                m.output_controls.len() <= 128,
                "Too many saved output controls"
            );
            for (output, control) in &m.output_controls {
                valid_external(output)?;
                ensure!(
                    !output.starts_with('@') && !output.starts_with("deckforge."),
                    "Output controls require an exact external output"
                );
                valid_volume(control.volume)?;
            }
            ensure!(mixes.insert(&m.id), "Duplicate mix ID");
            let mut outputs = BTreeSet::new();
            for output in &m.outputs {
                valid_external(output)?;
                ensure!(
                    !output.starts_with('@'),
                    "Select an exact output, not a default-device alias"
                );
                ensure!(
                    !output.starts_with("deckforge."),
                    "Mixer outputs cannot target mixer sinks"
                );
                ensure!(outputs.insert(output), "Duplicate output assignment");
            }
        }
        if let Some(output) = &self.monitoring.output {
            valid_external(output)?;
            ensure!(
                !output.starts_with('@') && !output.starts_with("deckforge."),
                "Listening requires an exact external output"
            );
        }
        if let Some(mix) = &self.monitoring.mix {
            ensure!(mixes.contains(mix), "Listening refers to an unknown mix");
        }
        let mut routes = BTreeSet::new();
        ensure!(self.routes.len() <= 4096, "Too many mixer routes");
        for r in &self.routes {
            ensure!(
                channels.contains(&r.channel) && mixes.contains(&r.mix),
                "Route refers to an unknown channel or mix"
            );
            ensure!(routes.insert((&r.channel, &r.mix)), "Duplicate mixer route");
            valid_volume(r.volume)?;
        }
        patchbay::validate(self)?;
        Ok(())
    }
}
fn valid_id(id: &str) -> Result<()> {
    ensure!(
        !id.is_empty()
            && id.len() <= 40
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c)),
        "IDs must contain 1–40 ASCII letters, digits, hyphens or underscores"
    );
    Ok(())
}
fn valid_label(label: &str) -> Result<()> {
    ensure!(
        !label.is_empty() && label.len() <= 160 && !label.chars().any(char::is_control),
        "Invalid mixer display name"
    );
    Ok(())
}
fn valid_external(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty() && name.len() <= 1024 && !name.chars().any(char::is_control),
        "Invalid audio identity"
    );
    Ok(())
}
fn valid_volume(value: f64) -> Result<()> {
    ensure!(
        value.is_finite() && (0.0..=100.0).contains(&value),
        "Mixer volume must be 0–100 percent"
    );
    Ok(())
}
pub fn channel_sink(namespace: &str, id: &str) -> String {
    format!("deckforge.{namespace}.channel.{id}")
}
pub fn mix_sink(namespace: &str, id: &str) -> String {
    format!("deckforge.{namespace}.mix.{id}")
}
pub fn mix_source(namespace: &str, id: &str) -> String {
    // PipeWire's Pulse protocol treats every trailing .monitor as a sink
    // monitor selector, even when an Audio/Source with that exact name exists.
    // IDs contain no dots: this escape cannot collide with another mix ID.
    if id == "monitor" {
        format!("deckforge.{namespace}.source.monitor.input")
    } else {
        format!("deckforge.{namespace}.source.{id}")
    }
}

struct Update {
    config: Config,
    changes: BTreeMap<control::Target, Duration>,
    immediate: bool,
}

pub struct Worker {
    pending: Arc<Mutex<Option<Update>>>,
    state: Arc<Mutex<Snapshot>>,
    wake: mpsc::SyncSender<()>,
    reports: mpsc::Receiver<()>,
    meters_active: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Worker {
    #[cfg(test)]
    pub fn new(namespace: String, config: Config) -> Result<Self> {
        Self::new_with_meters(namespace, config, true)
    }
    pub fn new_with_meters(
        namespace: String,
        config: Config,
        initial_meters_active: bool,
    ) -> Result<Self> {
        valid_id(&namespace)?;
        config.validate()?;
        let pending = Arc::new(Mutex::new(Some(Update {
            config,
            changes: BTreeMap::new(),
            immediate: true,
        })));
        let state = Arc::new(Mutex::new(Snapshot::default()));
        let meters_active = Arc::new(AtomicBool::new(initial_meters_active));
        let stop = Arc::new(AtomicBool::new(false));
        let (wake, commands) = mpsc::sync_channel(1);
        let (reporter, reports) = mpsc::sync_channel(4);
        let desired = pending.clone();
        let shared = state.clone();
        let meters = meters_active.clone();
        let stopped = stop.clone();
        let thread = thread::Builder::new()
            .name("deckforge-mixer".into())
            .spawn(move || {
                let clock = Instant::now();
                let mut timeline = control::Fades::new(Config::default());
                let mut engine = backend::Engine::new(namespace);
                let mut accepted = Config::default();
                let mut submitted = None;
                let mut inventory_at = Instant::now();
                let mut snapshot = Snapshot::default();
                let mut last_report = None;
                let mut last_meters_active = meters.load(Ordering::Acquire);
                while !stopped.load(Ordering::Acquire) {
                    let meters_on = meters.load(Ordering::Acquire);
                    let meters_toggled = meters_on != last_meters_active;
                    last_meters_active = meters_on;
                    if meters_toggled && !meters_on {
                        engine.pause_meters(&stopped);
                    }
                    let update = desired.lock().unwrap().take();
                    let requested = update.is_some();
                    if let Some(update) = update
                        && let Err(error) = timeline.submit(
                            update.config,
                            update.changes,
                            update.immediate,
                            clock.elapsed(),
                        )
                    {
                        snapshot.error = Some(error.to_string());
                    }
                    let current = timeline.sample(clock.elapsed());
                    let inventory_interval = if meters_on {
                        Duration::from_millis(500)
                    } else {
                        Duration::from_secs(1)
                    };
                    let due = Instant::now() >= inventory_at || (meters_toggled && meters_on);
                    if due
                        || (submitted.as_ref() != Some(&current)
                            && (snapshot.error.is_none() || requested))
                    {
                        snapshot = if !due {
                            engine.update_controls(&current, meters_on, &stopped)
                        } else {
                            None
                        }
                        .unwrap_or_else(|| {
                            inventory_at = Instant::now() + inventory_interval;
                            engine.update(&current, meters_on, &stopped)
                        });
                        if snapshot.error.is_none() {
                            accepted = current.clone();
                        } else {
                            snapshot.config = accepted.clone();
                        }
                        submitted = Some(current);
                    }
                    snapshot.fading = timeline.active() && snapshot.error.is_none();
                    snapshot.levels = if meters_on {
                        engine.poll_levels(&stopped)
                    } else {
                        Levels::default()
                    };
                    {
                        let mut guard = shared.lock().unwrap();
                        if *guard != snapshot {
                            *guard = snapshot.clone();
                        }
                    }
                    // Meter-only changes update the UI's shared snapshot without
                    // redrawing every physical key or filling the report queue.
                    let mut report = snapshot.clone();
                    report.levels = Levels::default();
                    if last_report.as_ref() != Some(&report) {
                        let _ = reporter.try_send(());
                        last_report = Some(report);
                    }
                    let sleep = if timeline.active() || (timeline.target().enabled && meters_on) {
                        Duration::from_millis(20)
                    } else {
                        inventory_at
                            .saturating_duration_since(Instant::now())
                            .min(inventory_interval)
                    };
                    if let Err(mpsc::RecvTimeoutError::Disconnected) = commands.recv_timeout(sleep)
                    {
                        break;
                    }
                }
                engine.shutdown();
            })?;
        Ok(Self {
            pending,
            state,
            wake,
            reports,
            meters_active,
            stop,
            thread: Some(thread),
        })
    }
    pub fn set_meters_active(&self, active: bool) {
        if self.meters_active.swap(active, Ordering::AcqRel) != active {
            let _ = self.wake.try_send(());
        }
    }
    pub fn submit(&self, config: Config) -> Result<()> {
        self.enqueue(config, BTreeMap::new(), true)
    }
    pub fn submit_controls(
        &self,
        config: Config,
        changes: BTreeMap<control::Target, Duration>,
    ) -> Result<()> {
        let immediate = !config.enabled;
        self.enqueue(config, changes, immediate)
    }
    fn enqueue(
        &self,
        config: Config,
        changes: BTreeMap<control::Target, Duration>,
        immediate: bool,
    ) -> Result<()> {
        config.validate()?;
        for target in changes.keys() {
            control::read(&config, target)?;
        }
        ensure!(
            !self.stop.load(Ordering::Acquire),
            "Mixer worker has stopped"
        );
        let mut pending = self.pending.lock().unwrap();
        if immediate {
            *pending = Some(Update {
                config,
                changes,
                immediate,
            });
        } else if let Some(previous) = pending.as_mut() {
            // A configuration edit with no requested fade applies its changed
            // levels immediately. Keep queued durations only for untouched levels.
            previous.changes.retain(|target, _| {
                changes.contains_key(target)
                    || control::read(&previous.config, target)
                        .ok()
                        .map(|v| v.volume)
                        == control::read(&config, target).ok().map(|v| v.volume)
            });
            previous.config = config;
            previous.changes.extend(changes);
            previous
                .changes
                .retain(|target, _| control::read(&previous.config, target).is_ok());
        } else {
            *pending = Some(Update {
                config,
                changes,
                immediate,
            });
        }
        drop(pending);
        let _ = self.wake.try_send(());
        Ok(())
    }
    pub fn snapshot(&self) -> Snapshot {
        self.state.lock().unwrap().clone()
    }
    pub fn drain(&self) -> Vec<Snapshot> {
        if self.reports.try_iter().count() > 0 {
            vec![self.snapshot()]
        } else {
            vec![]
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = self.wake.try_send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Config {
        Config {
            enabled: true,
            channels: vec![Channel {
                id: "music".into(),
                name: "Music".into(),
                ..Channel::default()
            }],
            routes: vec![Route {
                channel: "music".into(),
                mix: "monitor".into(),
                volume: 50.0,
                muted: false,
            }],
            ..Config::default()
        }
    }
    #[test]
    fn recording_source_names_escape_only_reserved_monitor_suffix() {
        assert_eq!(
            mix_source("fixture", "monitor"),
            "deckforge.fixture.source.monitor.input"
        );
        assert_eq!(
            mix_source("fixture", "stream"),
            "deckforge.fixture.source.stream"
        );
        assert_eq!(
            mix_source("fixture", "my-monitor"),
            "deckforge.fixture.source.my-monitor"
        );
        assert!(valid_id("monitor.input").is_err());
    }
    #[test]
    fn listening_preferences_are_opt_in_validated_and_backward_compatible() {
        let mut config: Config = serde_json::from_value(serde_json::json!({})).unwrap();
        assert_eq!(config.monitoring, Monitoring::default());
        assert!(!config.enabled);
        config.monitoring = Monitoring {
            output: Some("Headphones with spaces".into()),
            mix: Some("monitor".into()),
        };
        config.validate().unwrap();
        assert!(!config.enabled);
        let restored: Config =
            serde_json::from_value(serde_json::to_value(&config).unwrap()).unwrap();
        assert_eq!(config, restored);
        for output in [
            "",
            "@DEFAULT_SINK@",
            "deckforge.other.mix.monitor",
            "line\nbreak",
        ] {
            config.monitoring.output = Some(output.into());
            assert!(config.validate().is_err());
        }
        config.monitoring.output = Some("Headphones".into());
        config.monitoring.mix = Some("missing".into());
        assert!(config.validate().is_err());
        config.monitoring.mix = None;
        config.validate().unwrap();
        config.mixes[1].outputs.push("Headphones".into());
        config.validate().unwrap(); // Multiple mixes may feed the listening device too.
    }
    #[test]
    fn pending_controls_preserve_metadata_ramps_but_clear_overridden_levels() {
        let (wake, commands) = mpsc::sync_channel(1);
        let (_reporter, reports) = mpsc::channel();
        let worker = Worker {
            pending: Arc::new(Mutex::new(None)),
            state: Arc::new(Mutex::new(Snapshot::default())),
            wake,
            reports,
            meters_active: Arc::new(AtomicBool::new(true)),
            stop: Arc::new(AtomicBool::new(false)),
            thread: None,
        };
        worker.set_meters_active(true);
        assert!(commands.try_recv().is_err());
        worker.set_meters_active(false);
        assert!(commands.try_recv().is_ok());
        worker.set_meters_active(false);
        assert!(commands.try_recv().is_err());
        worker.set_meters_active(true);
        assert!(commands.try_recv().is_ok());
        let target = control::Target::Route {
            channel: "music".into(),
            mix: "monitor".into(),
        };
        let mut config = sample();
        config.routes[0].volume = 20.0;
        worker
            .submit_controls(
                config.clone(),
                BTreeMap::from([(target.clone(), Duration::from_secs(1))]),
            )
            .unwrap();
        config.channels[0].name = "Renamed".into();
        config.routes[0].muted = true;
        worker
            .submit_controls(config.clone(), BTreeMap::new())
            .unwrap();
        assert_eq!(
            worker
                .pending
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .changes
                .len(),
            1
        );
        config.routes[0].volume = 50.0;
        worker
            .submit_controls(config.clone(), BTreeMap::new())
            .unwrap();
        assert!(
            worker
                .pending
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .changes
                .is_empty()
        );
        config.enabled = false;
        worker
            .submit_controls(config, BTreeMap::from([(target, Duration::from_secs(1))]))
            .unwrap();
        assert!(worker.pending.lock().unwrap().as_ref().unwrap().immediate);
    }

    #[test]
    fn default_is_opt_in_and_has_no_members() {
        let c = Config::default();
        c.validate().unwrap();
        assert!(!c.enabled);
        assert!(c.channels.is_empty());
        assert!(c.mixes.iter().all(|m| m.outputs.is_empty()));
    }
    #[test]
    fn reject_ambiguous_members_and_feedback() {
        let mut c = sample();
        c.channels[0].sources = vec!["deckforge.other.source.stream".into()];
        assert!(c.validate().is_err());
        c.channels[0].sources.clear();
        c.channels[0].apps = vec![
            AppSelector::ProcessBinary("browser".into()),
            AppSelector::ProcessBinary("browser".into()),
        ];
        assert!(c.validate().is_err());
    }
    #[test]
    fn bounds_and_missing_routes() {
        let mut c = sample();
        c.routes[0].volume = f64::NAN;
        assert!(c.validate().is_err());
        c.routes[0].volume = 50.;
        c.routes[0].mix = "missing".into();
        assert!(c.validate().is_err());
        c.routes.clear();
        for i in 0..64 {
            c.mixes.push(Mix {
                id: format!("mix{i}"),
                name: "Mix".into(),
                ..Mix::default()
            });
        }
        assert!(c.validate().is_err());
    }
    #[test]
    fn names_with_spaces_are_valid_but_control_bytes_are_not() {
        let mut c = sample();
        c.mixes[0].outputs = vec!["Microphone FX".into()];
        c.validate().unwrap();
        c.mixes[0].outputs[0].push('\n');
        assert!(c.validate().is_err());
    }
    #[test]
    fn app_and_output_lists_have_no_small_fixed_cap() {
        let mut c = sample();
        c.channels[0].apps = (0..64)
            .map(|i| AppSelector::ProcessBinary(format!("app-{i}")))
            .collect();
        c.channels[0].sources = (0..16).map(|i| format!("source-{i}")).collect();
        c.mixes[0].outputs = (0..16).map(|i| format!("output-{i}")).collect();
        c.validate().unwrap();
    }
}
