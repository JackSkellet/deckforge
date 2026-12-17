//! Independent native Discord plugin. No Discord connection exists before Connect.
mod actions;
mod auth;
mod auth_error;
mod avatars;
mod config;
mod graphics;
mod ipc;
mod widget;

use actions::{ActionEngine, Effect};
use anyhow::{Context, Result, bail, ensure};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    time::{Duration, Instant},
};
use tokio::{sync::mpsc, task::JoinHandle};
use tokio_tungstenite::tungstenite::Message;

struct Options {
    host: String,
    uuid: String,
    registration: String,
    config: PathBuf,
    ipc: Vec<PathBuf>,
    oauth: String,
    widget: String,
    avatars: String,
}
struct Pending {
    cmd: String,
    context: Option<String>,
    since: Instant,
    args: Option<Value>,
    subscription_event: Option<String>,
    voice_revision: u64,
}
struct OAuthResult {
    generation: u64,
    refresh: bool,
    result: Result<config::Token>,
}
struct AvatarResult {
    generation: u64,
    request: uuid::Uuid,
    key: String,
    image: Option<String>,
}
struct WidgetResult {
    generation: u64,
    guild_id: String,
    presence: Option<u64>,
}
struct AbortTask(JoinHandle<()>);
impl Drop for AbortTask {
    fn drop(&mut self) {
        self.0.abort();
    }
}
struct Runtime {
    engine: ActionEngine,
    saved: Option<config::Config>,
    config_path: PathBuf,
    paths: Vec<PathBuf>,
    oauth_endpoint: String,
    widget_endpoint: String,
    allow_authorize: bool,
    force_authorize: bool,
    candidate_token: Option<(config::Token, bool)>,
    refresh_attempted: bool,
    saved_token_rejected: bool,
    auth_notice: Option<String>,
    auth_nonce: Option<String>,
    http: reqwest::Client,
    outgoing: mpsc::Sender<Value>,
    rpc: Option<mpsc::Sender<ipc::Command>>,
    rpc_queue: VecDeque<ipc::Command>,
    events: mpsc::Receiver<ipc::Event>,
    task: Option<AbortTask>,
    oauth_results: mpsc::Receiver<OAuthResult>,
    oauth_sender: mpsc::Sender<OAuthResult>,
    oauth_task: Option<AbortTask>,
    generation: u64,
    widget_sender: mpsc::Sender<WidgetResult>,
    widget_results: mpsc::Receiver<WidgetResult>,
    widget_tasks: HashMap<String, AbortTask>,
    avatar_endpoint: String,
    avatar_sender: mpsc::Sender<AvatarResult>,
    avatar_results: mpsc::Receiver<AvatarResult>,
    avatar_tasks: HashMap<String, (uuid::Uuid, AbortTask)>,
    sent_server_images: HashMap<(String, u64), Value>,
    pending: HashMap<String, Pending>,
    inspectors: HashMap<String, String>,
    actions: HashMap<String, String>,
    connected: bool,
    authenticated: bool,
    message: String,
    voice_channel: Option<String>,
    voice_revision: u64,
}
impl Runtime {
    fn new(options: &Options, outgoing: mpsc::Sender<Value>) -> Result<Self> {
        let (saved, message)=match config::load(&options.config) {Ok(c)=>(c,"Not connected. Configure your Discord application, then choose Connect.".to_owned()),Err(_)=>(None,"Private Discord configuration could not be read. Check its ownership and permissions.".to_owned())};
        let (_, events) = mpsc::channel(1);
        let (oauth_sender, oauth_results) = mpsc::channel(8);
        let (widget_sender, widget_results) = mpsc::channel(32);
        let (avatar_sender, avatar_results) = mpsc::channel(8);
        Ok(Self {
            engine: ActionEngine::new(),
            saved,
            config_path: options.config.clone(),
            paths: options.ipc.clone(),
            oauth_endpoint: options.oauth.clone(),
            widget_endpoint: options.widget.clone(),
            allow_authorize: false,
            force_authorize: false,
            candidate_token: None,
            refresh_attempted: false,
            saved_token_rejected: false,
            auth_notice: None,
            auth_nonce: None,
            http: reqwest::Client::builder()
                .user_agent(concat!("DeckforgeDiscord/", env!("CARGO_PKG_VERSION")))
                .timeout(Duration::from_secs(20))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            outgoing,
            rpc: None,
            rpc_queue: VecDeque::new(),
            events,
            task: None,
            oauth_results,
            oauth_sender,
            oauth_task: None,
            generation: 0,
            widget_sender,
            widget_results,
            widget_tasks: HashMap::new(),
            avatar_endpoint: options.avatars.clone(),
            avatar_sender,
            avatar_results,
            avatar_tasks: HashMap::new(),
            sent_server_images: HashMap::new(),
            pending: HashMap::new(),
            inspectors: HashMap::new(),
            actions: HashMap::new(),
            connected: false,
            authenticated: false,
            message,
            voice_channel: None,
            voice_revision: 0,
        })
    }
    async fn host(&self, value: Value) -> Result<()> {
        self.outgoing
            .send(value)
            .await
            .context("Host connection closed")
    }
    async fn status(&self) -> Result<()> {
        for (context, action) in &self.inspectors {
            self.host(json!({"event":"sendToPropertyInspector","context":context,"action":action,"payload":{"auth":{"configured":self.saved.is_some(),"connected":self.connected,"authenticated":self.authenticated,"message":self.message}}})).await?;
        }
        Ok(())
    }
    fn sync_images(&mut self) {
        if !self.authenticated {
            self.avatar_tasks.clear();
            return;
        }
        let keys = self.engine.image_requests();
        self.avatar_tasks.retain(|key, _| keys.contains(key));
        for key in keys {
            if self.avatar_tasks.len() >= 4 {
                break;
            }
            if self.avatar_tasks.contains_key(&key) {
                continue;
            }
            let client = self.http.clone();
            let base = self.avatar_endpoint.clone();
            let sender = self.avatar_sender.clone();
            let generation = self.generation;
            let identity = key.clone();
            let request = uuid::Uuid::new_v4();
            let task = tokio::spawn(async move {
                let image = avatars::load(&client, &base, &identity).await.ok();
                let _ = sender
                    .send(AvatarResult {
                        generation,
                        request,
                        key: identity,
                        image,
                    })
                    .await;
            });
            self.avatar_tasks.insert(key, (request, AbortTask(task)));
        }
    }
    async fn on_avatar(&mut self, result: AvatarResult) -> Result<()> {
        if result.generation != self.generation
            || !self.authenticated
            || self
                .avatar_tasks
                .get(&result.key)
                .is_none_or(|(id, _)| *id != result.request)
        {
            return Ok(());
        }
        self.avatar_tasks.remove(&result.key);
        let effects = self.engine.image_ready(result.key, result.image);
        self.effects(effects).await
    }
    async fn effects(&mut self, effects: Vec<Effect>) -> Result<()> {
        self.sync_images();
        for effect in effects {
            match effect {
                Effect::Host(value) => {
                    if value["event"] == "setImage"
                        && let (Some(context), Some(state)) = (
                            value["context"].as_str(),
                            value["payload"]["state"].as_u64(),
                        )
                        && self.actions.get(context).is_some_and(|a| {
                            matches!(
                                a.as_str(),
                                "com.elgato.discord.channel.voice"
                                    | "com.elgato.discord.serverstats"
                            )
                        })
                    {
                        let key = (context.to_owned(), state);
                        let image = value["payload"]["image"].clone();
                        if self.sent_server_images.get(&key) == Some(&image) {
                            continue;
                        }
                        self.sent_server_images.insert(key, image);
                    }
                    self.host(value).await?
                }
                Effect::Subscription {
                    event,
                    args,
                    context,
                    subscribe,
                } => {
                    if self.authenticated {
                        let channel = args["channel_id"].as_str().map(str::to_owned);
                        self.request(
                            if subscribe {
                                "SUBSCRIBE"
                            } else {
                                "UNSUBSCRIBE"
                            },
                            args,
                            context,
                            Some(&event),
                        )?;
                        if event == "MESSAGE_CREATE"
                            && let Some(channel) = channel
                        {
                            self.engine.message_subscription_queued(channel, subscribe);
                        }
                    }
                }
                Effect::GuildWidget { guild_id } => {
                    if self.authenticated && !self.widget_tasks.contains_key(&guild_id) {
                        ensure!(
                            self.widget_tasks.len() < 32,
                            "Too many pending guild widget requests"
                        );
                        let client = self.http.clone();
                        let endpoint = self.widget_endpoint.clone();
                        let tx = self.widget_sender.clone();
                        let generation = self.generation;
                        let id = guild_id.clone();
                        let task = tokio::spawn(async move {
                            let presence = widget::presence(&client, &endpoint, &id).await.ok();
                            let _ = tx
                                .send(WidgetResult {
                                    generation,
                                    guild_id: id,
                                    presence,
                                })
                                .await;
                        });
                        self.widget_tasks.insert(guild_id, AbortTask(task));
                    }
                }
                Effect::Rpc { cmd, args, context } => {
                    if self.authenticated {
                        self.request(&cmd, args, context, None)?;
                    }
                }
            }
        }
        Ok(())
    }
    fn request(
        &mut self,
        cmd: &str,
        args: Value,
        context: Option<String>,
        evt: Option<&str>,
    ) -> Result<()> {
        const MAX_PENDING_RPC: usize = 4096;
        let sender = self.rpc.as_ref().context("Discord transport unavailable")?;
        ensure!(!sender.is_closed(), "Discord transport closed");
        ensure!(
            self.pending.len() < MAX_PENDING_RPC && self.rpc_queue.len() < MAX_PENDING_RPC,
            "Too many pending Discord RPC requests"
        );
        let nonce = uuid::Uuid::new_v4().to_string();
        let echoed_args =
            matches!(cmd, "GET_CHANNELS" | "SUBSCRIBE" | "UNSUBSCRIBE").then(|| args.clone());
        let mut frame = json!({"cmd":cmd,"args":args,"nonce":nonce});
        if let Some(evt) = evt {
            frame["evt"] = json!(evt);
        }
        // Preserve command order. If the transport is full, the event loop
        // resumes sending while it continues to receive Discord replies.
        let command = ipc::Command::Frame(frame);
        if self.rpc_queue.is_empty() {
            match sender.try_send(command) {
                Ok(()) => {}
                Err(tokio::sync::mpsc::error::TrySendError::Full(command)) => {
                    self.rpc_queue.push_back(command);
                }
                Err(tokio::sync::mpsc::error::TrySendError::Closed(_)) => {
                    anyhow::bail!("Discord transport closed");
                }
            }
        } else {
            self.rpc_queue.push_back(command);
        }
        if matches!(cmd, "AUTHORIZE" | "AUTHENTICATE") {
            self.auth_nonce = Some(nonce.clone());
        }
        self.pending.insert(
            nonce,
            Pending {
                cmd: cmd.into(),
                context,
                since: Instant::now(),
                args: echoed_args,
                subscription_event: evt.map(str::to_owned),
                voice_revision: self.voice_revision,
            },
        );
        Ok(())
    }
    async fn stop(&mut self, message: &str) -> Result<()> {
        let effects = self.engine.connection(false);
        let mut releases = Vec::new();
        let mut updates = Vec::new();
        for effect in effects {
            match effect {
                Effect::Rpc { .. } => releases.push(effect),
                Effect::Host(value) => updates.push(value),
                _ => {} // Closing the IPC session removes its subscriptions.
            }
        }
        // One deadline fits inside the host's 750 ms SIGTERM grace. UI failures
        // must never interrupt physical held-control releases or their flush.
        let cleanup_ok =
            if self.connected && !releases.is_empty() {
                matches!(
                tokio::time::timeout(Duration::from_millis(500), async {
                    for effect in releases {
                        if let Effect::Rpc { cmd, args, context } = effect {
                            self.request(&cmd, args, context, None)?;
                        }
                    }
                    let sender = self.rpc.as_ref().context("Discord transport stopped")?;
                    let (done, receipt) = tokio::sync::oneshot::channel();
                    self.rpc_queue.push_back(ipc::Command::Flush(done));
                    let flush = async {
                        while let Some(command) = self.rpc_queue.pop_front() {
                            sender.send(command).await.context("Discord transport stopped")?;
                        }
                        receipt.await.context("Discord release flush failed")
                    };
                    tokio::pin!(flush);
                    // A full inbound channel can block the transport from
                    // reaching the release and flush during shutdown.
                    loop {
                        tokio::select! {
                            biased;
                            result = &mut flush => break result,
                            event = self.events.recv(), if self.task.is_some() => {
                                match event {
                                    Some(ipc::Event::Frame(_)) => {},
                                    _ => break Err(anyhow::anyhow!("Discord transport stopped")),
                                }
                            }
                        }
                    }
                })
                .await,
                Ok(Ok(()))
            )
            } else {
                true
            };
        self.rpc_queue.clear();
        self.generation = self.generation.wrapping_add(1);
        self.task = None;
        self.oauth_task = None;
        self.widget_tasks.clear();
        self.avatar_tasks.clear();
        self.rpc = None;
        self.pending.clear();
        self.candidate_token = None;
        self.refresh_attempted = false;
        self.saved_token_rejected = false;
        self.auth_notice = None;
        self.auth_nonce = None;
        self.connected = false;
        self.authenticated = false;
        self.voice_channel = None;
        self.message = if cleanup_ok {
            message.into()
        } else {
            format!("{message} Discord did not accept all held-control release requests.")
        };
        for value in updates {
            let _ = self.outgoing.try_send(value);
        }
        for (context, action) in &self.inspectors {
            let _ = self.outgoing.try_send(json!({"event":"sendToPropertyInspector","context":context,"action":action,"payload":{"auth":{"configured":self.saved.is_some(),"connected":false,"authenticated":false,"message":self.message}}}));
        }
        Ok(())
    }
    fn connect_config(&self, payload: &Value, explicit: bool) -> Result<config::Config> {
        let get = |key: &str| {
            payload
                .get(key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned()
        };
        let mut candidate = self.saved.clone().unwrap_or(config::Config {
            enabled: false,
            client_id: String::new(),
            client_secret: String::new(),
            redirect_uri: String::new(),
            scopes: vec![
                "rpc".into(),
                "identify".into(),
                "rpc.voice.read".into(),
                "rpc.voice.write".into(),
            ],
            token: None,
        });
        for key in ["client_id", "client_secret", "redirect_uri"] {
            let value = get(key);
            if !value.is_empty() {
                match key {
                    "client_id" => candidate.client_id = value,
                    "client_secret" => candidate.client_secret = value,
                    _ => candidate.redirect_uri = value,
                }
            }
        }
        if let Some(scopes) = payload.get("scopes") {
            candidate.scopes = if let Some(array) = scopes.as_array() {
                array
                    .iter()
                    .map(|s| s.as_str().unwrap_or("").to_owned())
                    .collect()
            } else if let Some(text) = scopes.as_str() {
                text.split(|c: char| c.is_whitespace() || c == ',')
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect()
            } else {
                bail!("Scopes must be text or an array")
            };
        }
        if explicit && payload["permissions_for_actions"] == true {
            for scope in self.engine.required_scopes() {
                if !candidate.scopes.contains(&scope) {
                    candidate.scopes.push(scope);
                }
            }
        }
        candidate.scopes.sort();
        candidate.scopes.dedup();
        config::validate(&candidate)?;
        // A scope/secret/redirect edit does not revoke an existing same-app token.
        if self
            .saved
            .as_ref()
            .is_none_or(|old| old.client_id != candidate.client_id)
        {
            candidate.token = None;
        }
        Ok(candidate)
    }
    async fn on_host(&mut self, event: Value) -> Result<()> {
        let kind = event["event"].as_str().unwrap_or("");
        let context = event["context"].as_str().unwrap_or("");
        let action = event["action"].as_str().unwrap_or("");
        if matches!(kind, "willAppear" | "willDisappear") {
            self.sent_server_images
                .retain(|(owner, _), _| owner != context);
        }
        if kind == "willAppear" {
            self.actions.insert(context.into(), action.into());
        }
        if kind == "willDisappear" {
            self.actions.remove(context);
            self.inspectors.remove(context);
        }
        if kind == "propertyInspectorDidAppear" {
            self.inspectors.insert(context.into(), action.into());
        }
        if kind == "propertyInspectorDidDisappear" {
            self.inspectors.remove(context);
        }
        if kind == "sendToPlugin" {
            let command = event["payload"]["command"].as_str().unwrap_or("");
            if command == "status" {
                self.inspectors.insert(context.into(), action.into());
                let effects = self.engine.host_event(&event);
                self.effects(effects).await?;
                return self.status().await;
            }
            if ["connect", "disconnect", "forget"].contains(&command) {
                ensure!(
                    self.actions
                        .get(context)
                        .is_some_and(|a| a.starts_with("com.elgato.discord.")),
                    "Unknown Discord action context"
                );
                let result = match command {
                    "connect" => self.connect(event["payload"].clone(), true).await,
                    "disconnect" => {
                        let persisted = if let Some(config) = self.saved.as_mut() {
                            config.enabled = false;
                            config::save(&self.config_path, config)
                        } else {
                            Ok(())
                        };
                        self.stop("Disconnected. Choose Connect to reconnect.")
                            .await?;
                        persisted
                    }
                    _ => {
                        self.stop("Disconnected; removing saved credentials.")
                            .await?;
                        let result = config::forget(&self.config_path);
                        if result.is_ok() {
                            self.saved = None;
                            self.message = "Saved Discord credentials removed.".into();
                        }
                        result
                    }
                };
                if let Err(error) = result {
                    self.message = error.to_string();
                }
                return self.status().await;
            }
        }
        let effects = self.engine.host_event(&event);
        self.effects(effects).await?;
        if kind == "propertyInspectorDidAppear" {
            self.status().await?;
        }
        Ok(())
    }
    async fn connect(&mut self, payload: Value, explicit: bool) -> Result<()> {
        let mut config = self.connect_config(&payload, explicit)?;
        let scopes_changed = self.saved.as_ref().is_some_and(|old| {
            let mut scopes = old.scopes.clone();
            scopes.sort();
            scopes.dedup();
            scopes != config.scopes
        });
        let force_authorize = explicit && (payload["reauthorize"] == true || scopes_changed);
        config.enabled = true;
        config::save(&self.config_path, &config)?;
        self.stop("Connecting to Discord desktop…").await?;
        self.saved = Some(config.clone());
        self.allow_authorize = explicit;
        self.force_authorize = force_authorize;
        self.auth_notice = None;
        let (events, received) = mpsc::channel(64);
        self.events = received;
        self.task = Some(AbortTask(tokio::spawn(ipc::supervise(
            self.paths.clone(),
            config.client_id,
            events,
        ))));
        self.status().await
    }
    fn exchange(&mut self, code: String, refresh: bool) -> Result<()> {
        let config = self
            .saved
            .clone()
            .context("Discord application not configured")?;
        let endpoint = self.oauth_endpoint.clone();
        let client = self.http.clone();
        let tx = self.oauth_sender.clone();
        let generation = self.generation;
        self.oauth_task = Some(AbortTask(tokio::spawn(async move {
            let result = auth::exchange(&client, &endpoint, &config, &code, refresh).await;
            let _ = tx
                .send(OAuthResult {
                    generation,
                    refresh,
                    result,
                })
                .await;
        })));
        Ok(())
    }
    fn refresh_saved_token(&mut self) -> Result<bool> {
        if self.refresh_attempted {
            return Ok(false);
        }
        let refresh_token = self
            .saved
            .as_ref()
            .and_then(|saved| saved.token.as_ref())
            .map(|token| &token.refresh_token)
            .filter(|token| !token.is_empty())
            .cloned();
        let Some(refresh_token) = refresh_token else {
            return Ok(false);
        };
        self.refresh_attempted = true;
        self.auth_notice = None;
        self.message = "Refreshing Discord authorization…".into();
        self.exchange(refresh_token, true)?;
        Ok(true)
    }
    async fn ready(&mut self) -> Result<()> {
        if self.auth_nonce.is_some() || self.oauth_task.is_some() || self.authenticated {
            return Ok(());
        }
        let token = self.saved.as_ref().and_then(|saved| saved.token.as_ref());
        if self.force_authorize {
            self.authorize().await?;
        } else if let Some(token) = token
            && !self.saved_token_rejected
            && token.expires_at > config::now() + 60
        {
            self.message = "Authenticating saved Discord session…".into();
            self.request(
                "AUTHENTICATE",
                json!({"access_token":token.access_token}),
                None,
                None,
            )?;
        } else if !self.refresh_saved_token()? {
            self.authorize().await?;
        }
        self.status().await
    }
    async fn authorize(&mut self) -> Result<()> {
        if !self.allow_authorize {
            self.message =
                "Discord needs new authorization. Choose Connect to approve access.".into();
            return Ok(());
        }
        let saved = self
            .saved
            .as_ref()
            .context("Discord application not configured")?;
        let args = json!({"client_id":saved.client_id,"scopes":saved.scopes});
        self.message =
            "Approve this application in Discord. RPC scopes may require Discord approval.".into();
        self.request("AUTHORIZE", args, None, None)
    }
    fn subscriptions(&mut self, channel: Option<String>) -> Result<()> {
        if self.voice_channel == channel {
            return Ok(());
        }
        ensure!(self.rpc.is_some(), "Discord transport unavailable");
        self.voice_revision = self.voice_revision.wrapping_add(1);
        let old = self.voice_channel.clone();
        for (command, id) in [("UNSUBSCRIBE", old), ("SUBSCRIBE", channel.clone())] {
            if let Some(id) = id {
                for event in [
                    "VOICE_STATE_CREATE",
                    "VOICE_STATE_UPDATE",
                    "VOICE_STATE_DELETE",
                    "SPEAKING_START",
                    "SPEAKING_STOP",
                ] {
                    self.request(command, json!({"channel_id":id}), None, Some(event))?;
                }
            }
        }
        self.voice_channel = channel;
        Ok(())
    }
    async fn on_rpc(&mut self, event: ipc::Event) -> Result<()> {
        match event {
            ipc::Event::Connected(sender) => {
                self.rpc = Some(sender);
                self.connected = true;
                self.message = "Discord IPC connected; awaiting ready event…".into();
                self.status().await?;
            }
            ipc::Event::Offline(message) => {
                self.generation = self.generation.wrapping_add(1);
                self.oauth_task = None;
                self.candidate_token = None;
                self.refresh_attempted = false;
                self.saved_token_rejected = false;
                self.auth_notice = None;
                self.auth_nonce = None;
                self.force_authorize = false;
                self.widget_tasks.clear();
                self.avatar_tasks.clear();
                self.pending.clear();
                self.rpc_queue.clear();
                self.rpc = None;
                self.connected = false;
                self.authenticated = false;
                self.voice_channel = None;
                self.message = message;
                let effects = self.engine.connection(false);
                self.effects(effects).await?;
                self.status().await?;
            }
            ipc::Event::Frame(mut frame) => {
                if let Some(object) = frame.as_object_mut() {
                    for internal in ["_context", "_args", "_subscription_event"] {
                        object.remove(internal);
                    }
                }
                let cmd = frame["cmd"].as_str().unwrap_or("").to_owned();
                let evt = frame["evt"].as_str().unwrap_or("").to_owned();
                if evt == "READY" {
                    self.ready().await?;
                    return Ok(());
                }
                if let Some(nonce) = frame["nonce"].as_str() {
                    let Some(pending) = self.pending.remove(nonce) else {
                        return Ok(());
                    };
                    ensure!(cmd == pending.cmd, "Discord RPC response command mismatch");
                    if matches!(cmd.as_str(), "GET_SELECTED_VOICE_CHANNEL" | "GET_CHANNEL")
                        && pending.voice_revision != self.voice_revision
                    {
                        return Ok(());
                    }
                    if matches!(cmd.as_str(), "AUTHORIZE" | "AUTHENTICATE") {
                        if self.auth_nonce.as_deref() != Some(nonce) {
                            return Ok(());
                        }
                        self.auth_nonce = None;
                    }
                    if let Some(event) = pending.subscription_event {
                        frame["_subscription_event"] = json!(event);
                    }
                    if let Some(args) = pending.args {
                        frame["_args"] = args;
                    }
                    if let Some(context) = pending.context {
                        frame["_context"] = json!(context);
                    }
                } else if cmd != "DISPATCH" {
                    return Ok(());
                }
                if evt == "ERROR" && ["AUTHORIZE", "AUTHENTICATE"].contains(&cmd.as_str()) {
                    let candidate = self.candidate_token.take();
                    let message = auth_error::describe(&cmd, &frame["data"]);
                    self.authenticated = false;
                    self.auth_notice = None;
                    let effects = self.engine.connection(false);
                    self.effects(effects).await?;
                    if cmd == "AUTHENTICATE"
                        && candidate.is_none()
                        && frame["data"]["code"].as_i64() == Some(4009)
                    {
                        self.saved_token_rejected = true;
                        if !self.refresh_saved_token()? {
                            self.reauthorize_or_report(message).await?;
                        }
                    } else if candidate.as_ref().is_some_and(|(_, refresh)| *refresh) {
                        self.reauthorize_or_report(message).await?;
                    } else if (cmd != "AUTHORIZE" && candidate.is_none())
                        || !self.restore_previous_authorization(&message)?
                    {
                        self.force_authorize = false;
                        self.message = message;
                    }
                    self.status().await?;
                    return Ok(());
                }
                if cmd == "AUTHORIZE" {
                    let code = frame["data"]["code"]
                        .as_str()
                        .context("Discord did not return an authorization code")?;
                    self.message = "Exchanging user-approved Discord authorization…".into();
                    self.exchange(code.into(), false)?;
                    self.status().await?;
                    return Ok(());
                }
                if cmd == "AUTHENTICATE" {
                    if let Some((token, _)) = self.candidate_token.take() {
                        let config = self.saved.as_mut().context("Discord config missing")?;
                        config.token = Some(token);
                        config::save(&self.config_path, config)?;
                    }
                    self.force_authorize = false;
                    self.authenticated = true;
                    self.saved_token_rejected = false;
                    self.message = self
                        .auth_notice
                        .take()
                        .unwrap_or_else(|| "Connected to Discord.".into());
                    for event in [
                        "VOICE_SETTINGS_UPDATE",
                        "VOICE_CHANNEL_SELECT",
                        "GUILD_CREATE",
                        "CHANNEL_CREATE",
                    ] {
                        self.request("SUBSCRIBE", json!({}), None, Some(event))?;
                    }
                    if frame["data"]["scopes"]
                        .as_array()
                        .is_some_and(|scopes| scopes.iter().any(|s| s == "rpc.notifications.read"))
                    {
                        self.request("SUBSCRIBE", json!({}), None, Some("NOTIFICATION_CREATE"))?;
                    }
                    let effects = self.engine.connection(true);
                    self.effects(effects).await?;
                    self.status().await?;
                }
                if self.authenticated {
                    let channel = if evt == "ERROR" {
                        None
                    } else if matches!(
                        cmd.as_str(),
                        "GET_SELECTED_VOICE_CHANNEL" | "SELECT_VOICE_CHANNEL"
                    ) {
                        Some(frame["data"]["id"].as_str().map(str::to_owned))
                    } else if evt == "VOICE_CHANNEL_SELECT" {
                        Some(frame["data"]["channel_id"].as_str().map(str::to_owned))
                    } else {
                        None
                    };
                    if let Some(channel) = channel {
                        self.subscriptions(channel)?;
                    }
                    let effects = self.engine.rpc_event(&frame);
                    self.effects(effects).await?;
                }
            }
        }
        Ok(())
    }
    async fn reauthorize_or_report(&mut self, message: String) -> Result<()> {
        self.force_authorize = false;
        if self.allow_authorize {
            self.authorize().await
        } else {
            self.message = message;
            Ok(())
        }
    }
    fn restore_previous_authorization(&mut self, reason: &str) -> Result<bool> {
        self.force_authorize = false;
        if self.saved_token_rejected {
            return Ok(false);
        }
        let token = self
            .saved
            .as_ref()
            .and_then(|config| config.token.as_ref())
            .filter(|token| token.expires_at > config::now() + 60)
            .cloned();
        let Some(token) = token else {
            return Ok(false);
        };
        self.auth_notice = Some(format!(
            "{reason} Restored the previous authorized permissions."
        ));
        self.message = "Restoring the previous authorized Discord session…".into();
        self.request(
            "AUTHENTICATE",
            json!({"access_token":token.access_token}),
            None,
            None,
        )?;
        Ok(true)
    }
    async fn on_oauth(&mut self, result: OAuthResult) -> Result<()> {
        if result.generation != self.generation || self.task.is_none() {
            return Ok(());
        }
        self.oauth_task = None;
        match result.result {
            Ok(token) => {
                // Commit the replacement only after Discord accepts AUTHENTICATE.
                // A refused upgrade must not destroy the working token on disk.
                let access_token = token.access_token.clone();
                self.candidate_token = Some((token, result.refresh));
                self.request(
                    "AUTHENTICATE",
                    json!({"access_token":access_token}),
                    None,
                    None,
                )?;
                self.message = "Authenticating Discord RPC…".into();
            }
            Err(error) => {
                let message = error.to_string();
                self.authenticated = false;
                let effects = self.engine.connection(false);
                self.effects(effects).await?;
                if result.refresh {
                    self.reauthorize_or_report(message).await?;
                } else if !self.restore_previous_authorization(&message)? {
                    self.message = message;
                }
            }
        }
        self.status().await
    }
}

async fn run(options: Options) -> Result<()> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    run_until(options, async move {
        tokio::select! {_=terminate.recv()=>{},_=interrupt.recv()=>{}}
    })
    .await
}
async fn run_until(
    options: Options,
    shutdown: impl std::future::Future<Output = ()>,
) -> Result<()> {
    tokio::pin!(shutdown);
    let (socket, _) = tokio_tungstenite::connect_async(&options.host)
        .await
        .context("Connect to Deckforge loopback WebSocket")?;
    let (mut writer, mut reader) = socket.split();
    writer
        .send(Message::Text(
            json!({"event":options.registration,"uuid":options.uuid})
                .to_string()
                .into(),
        ))
        .await?;
    let (outgoing, mut received) = mpsc::channel::<Value>(128);
    let _writer = AbortTask(tokio::spawn(async move {
        while let Some(value) = received.recv().await {
            if writer
                .send(Message::Text(value.to_string().into()))
                .await
                .is_err()
            {
                return;
            }
        }
    }));
    let mut runtime = Runtime::new(&options, outgoing)?;
    if runtime.saved.as_ref().is_some_and(|config| config.enabled)
        && let Err(error) = runtime.connect(json!({}), false).await
    {
        runtime.message = error.to_string();
    }

    let mut tick = tokio::time::interval(Duration::from_secs(1));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let sender = runtime.rpc.clone();
        let result = tokio::select! {
            permit = async { sender.expect("active command queue").reserve_owned().await },
                if !runtime.rpc_queue.is_empty() && runtime.rpc.as_ref().is_some_and(|sender| !sender.is_closed()) =>
            {
                if let Ok(permit) = permit {
                    permit.send(runtime.rpc_queue.pop_front().expect("queued Discord command"));
                }
                Ok(())
            }
            _=&mut shutdown=>break,
            message=reader.next()=>{
                match message {Some(Ok(Message::Text(text)))=>{match serde_json::from_str::<Value>(&text){Ok(event)=>runtime.on_host(event).await,Err(_)=>Ok(())}},Some(Ok(Message::Close(_)))|None=>break,Some(Err(_))=>break,_=>Ok(())}
            }
            event=runtime.events.recv(), if runtime.task.is_some()=>{match event{Some(event)=>runtime.on_rpc(event).await,None=>runtime.stop("Discord transport stopped. Choose Connect.").await}}
            result=runtime.oauth_results.recv()=>{match result{Some(result)=>runtime.on_oauth(result).await,None=>Ok(())}}
            result=runtime.widget_results.recv()=>{
                if let Some(result)=result && result.generation==runtime.generation && runtime.authenticated {
                    runtime.widget_tasks.remove(&result.guild_id);
                    let effects=runtime.engine.rpc_event(&json!({"cmd":"DECKFORGE_GUILD_WIDGET","data":{"guild_id":result.guild_id,"presence_count":result.presence}}));
                    runtime.effects(effects).await
                } else { Ok(()) }
            }
            result=runtime.avatar_results.recv()=>{match result {Some(result)=>runtime.on_avatar(result).await,None=>Ok(())}}
            _=tick.tick()=>{
                runtime.pending.retain(|_, p| p.since.elapsed() < Duration::from_secs(600));
                let effects=runtime.engine.tick();
                runtime.effects(effects).await
            }
        };
        if let Err(error) = result {
            runtime.message = error.to_string();
            if runtime.status().await.is_err() {
                break;
            }
        }
    }
    runtime.stop("Host disconnected.").await.ok();
    Ok(())
}
fn options() -> Result<Options> {
    let mut arguments = std::env::args().skip(1);
    let mut values = HashMap::new();
    while let Some(key) = arguments.next() {
        let value = arguments
            .next()
            .context("Missing plugin launch argument value")?;
        values.insert(key.trim_start_matches('-').to_owned(), value);
    }
    let port: u16 = values.get("port").context("Missing -port")?.parse()?;
    Ok(Options {
        host: format!("ws://127.0.0.1:{port}"),
        uuid: values.remove("pluginUUID").context("Missing -pluginUUID")?,
        registration: values
            .remove("registerEvent")
            .context("Missing -registerEvent")?,
        config: config::path()?,
        ipc: ipc::paths(),
        oauth: "https://discord.com/api/oauth2/token".into(),
        widget: "https://discord.com/api/guilds".into(),
        avatars: "https://cdn.discordapp.com".into(),
    })
}
#[tokio::main]
async fn main() {
    if let Err(error) = async { run(options()?).await }.await {
        eprintln!("Discord plugin stopped: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod integration {
    use super::*;
    use tokio::net::{TcpListener, UnixListener, UnixStream};
    type HostSocket = tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>;
    async fn send(host: &mut HostSocket, event: Value) {
        host.send(Message::Text(event.to_string().into()))
            .await
            .unwrap();
    }
    async fn rpc_read(peer: &mut UnixStream) -> Value {
        let (op, bytes) = ipc::read_frame(peer).await.unwrap();
        assert_eq!(op, 1);
        serde_json::from_slice(&bytes).unwrap()
    }
    async fn reply(peer: &mut UnixStream, request: &Value, data: Value) {
        ipc::write_frame(
            peer,
            1,
            &serde_json::to_vec(
                &json!({"cmd":request["cmd"],"nonce":request["nonce"],"data":data}),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    }
    async fn next_command(peer: &mut UnixStream, command: &str) -> Value {
        for _ in 0..32 {
            let request = rpc_read(peer).await;
            if request["cmd"] == command {
                return request;
            }
            reply(peer, &request, json!({})).await;
        }
        panic!("Expected fixture RPC command was not sent")
    }
    #[tokio::test]
    async fn real_host_websocket_requires_connect_routes_nonce_and_flushes_held_release() {
        tokio::time::timeout(Duration::from_secs(10), async {
            let dir=tempfile::tempdir().unwrap();let socket_path=dir.path().join("fixture.ipc");let listener=UnixListener::bind(&socket_path).unwrap();
            let config_path=dir.path().join("private/auth.json");
            config::save(&config_path,&config::Config{enabled:false,client_id:"123456789012345678".into(),client_secret:"fixture-secret".into(),redirect_uri:String::new(),scopes:vec!["rpc".into()],token:Some(config::Token{access_token:"fixture-access".into(),refresh_token:"fixture-refresh".into(),expires_at:config::now()+3600})}).unwrap();
            let server=TcpListener::bind("127.0.0.1:0").await.unwrap();
            let options=Options{host:format!("ws://{}",server.local_addr().unwrap()),uuid:"fixture-plugin".into(),registration:"registerPlugin".into(),config:config_path.clone(),ipc:vec![socket_path],oauth:"http://127.0.0.1:1/unused-fixture-endpoint".into(),widget:"http://127.0.0.1:1/unused-widget".into(),avatars:"http://127.0.0.1:1".into()};
            let plugin=tokio::spawn(run(options));
            let (tcp,_)=server.accept().await.unwrap();let mut host=tokio_tungstenite::accept_async(tcp).await.unwrap();
            let registration=host.next().await.unwrap().unwrap();assert_eq!(serde_json::from_str::<Value>(registration.to_text().unwrap()).unwrap(),json!({"event":"registerPlugin","uuid":"fixture-plugin"}));
            let appear=json!({"event":"willAppear","action":"com.elgato.discord.mute","context":"mute-slot","payload":{"controller":"Keypad","settings":{}}});
            send(&mut host,appear).await;
            assert!(tokio::time::timeout(Duration::from_millis(80),listener.accept()).await.is_err(),"No Discord connection before explicit Connect");
            send(&mut host,json!({"event":"sendToPlugin","action":"com.elgato.discord.mute","context":"mute-slot","payload":{"command":"connect"}})).await;
            let (mut peer,_)=listener.accept().await.unwrap();let (op,bytes)=ipc::read_frame(&mut peer).await.unwrap();assert_eq!(op,0);assert_eq!(serde_json::from_slice::<Value>(&bytes).unwrap()["client_id"],"123456789012345678");
            ipc::write_frame(&mut peer,1,br#"{"cmd":"DISPATCH","evt":"READY","data":{}}"#).await.unwrap();
            let auth=next_command(&mut peer,"AUTHENTICATE").await;assert_eq!(auth["args"]["access_token"],"fixture-access");reply(&mut peer,&auth,json!({"user":{"id":"fixture-user"},"scopes":["rpc","rpc.notifications.read","messages.read"]})).await;
            let voice=next_command(&mut peer,"GET_VOICE_SETTINGS").await;reply(&mut peer,&voice,json!({"mute":false,"deaf":false,"mode":{"type":"VOICE_ACTIVITY"},"input":{"volume":100},"output":{"volume":100}})).await;
            loop {
                let message = host.next().await.unwrap().unwrap();
                let event: Value = serde_json::from_str(message.to_text().unwrap()).unwrap();
                if event["event"] == "sendToPropertyInspector" && event["payload"]["voice"]["mute"] == false { break; }
            }
            send(&mut host,json!({"event":"keyDown","context":"mute-slot","action":"com.elgato.discord.mute","payload":{}})).await;
            let mute=next_command(&mut peer,"SET_VOICE_SETTINGS").await;assert_eq!(mute["args"]["mute"],true);
            ipc::write_frame(&mut peer,1,&serde_json::to_vec(&json!({"cmd":"SET_VOICE_SETTINGS","evt":"ERROR","nonce":mute["nonce"],"data":{"code":5000,"message":"fixture-secret-must-not-be-echoed"}})).unwrap()).await.unwrap();
            loop {let message=host.next().await.unwrap().unwrap();let text=message.to_text().unwrap();assert!(!text.contains("fixture-secret"));let event:Value=serde_json::from_str(text).unwrap();if event["event"]=="showAlert" && event["context"]=="mute-slot"{break;}}
            send(&mut host,json!({"event":"willAppear","context":"notification-slot","action":"com.elgato.discord.notifications","payload":{"controller":"Keypad","settings":{"select-press":"open"}}})).await;
            ipc::write_frame(&mut peer,1,br#"{"cmd":"DISPATCH","evt":"NOTIFICATION_CREATE","data":{"channel_id":"notice-channel","message":{"id":"notice"}}}"#).await.unwrap();
            loop {let message=host.next().await.unwrap().unwrap();let event:Value=serde_json::from_str(message.to_text().unwrap()).unwrap();if event["event"]=="setTitle"&&event["context"]=="notification-slot"&&event["payload"]["title"]=="1"{break;}}
            send(&mut host,json!({"event":"keyDown","context":"notification-slot","action":"com.elgato.discord.notifications","payload":{}})).await;
            send(&mut host,json!({"event":"keyUp","context":"notification-slot","action":"com.elgato.discord.notifications","payload":{}})).await;
            let open=next_command(&mut peer,"SELECT_TEXT_CHANNEL").await;assert_eq!(open["args"]["channel_id"],"notice-channel");reply(&mut peer,&open,json!({})).await;
            // The queue was cleared by Open. A second press reports an empty queue
            // through the real host socket, without sending another RPC navigation.
            send(&mut host,json!({"event":"keyDown","context":"notification-slot","action":"com.elgato.discord.notifications","payload":{}})).await;
            send(&mut host,json!({"event":"keyUp","context":"notification-slot","action":"com.elgato.discord.notifications","payload":{}})).await;
            loop {let message=host.next().await.unwrap().unwrap();let event:Value=serde_json::from_str(message.to_text().unwrap()).unwrap();if event["event"]=="showAlert"&&event["context"]=="notification-slot"{break;}}
            send(&mut host,json!({"event":"willAppear","context":"stats-slot","action":"com.elgato.discord.serverstats","payload":{"controller":"Keypad","settings":{"server":"123","select-press":"open","select-messages":"display","select-users":"active"}}})).await;
            let channels=next_command(&mut peer,"GET_CHANNELS").await;assert_eq!(channels["args"]["guild_id"],"123");reply(&mut peer,&channels,json!({"channels":[{"id":"text-channel","type":0},{"id":"voice-channel","type":2}]})).await;
            let subscription=next_command(&mut peer,"SUBSCRIBE").await;assert_eq!(subscription["evt"],"MESSAGE_CREATE");assert_eq!(subscription["args"]["channel_id"],"text-channel");reply(&mut peer,&subscription,json!({})).await;
            ipc::write_frame(&mut peer,1,br#"{"cmd":"DISPATCH","evt":"MESSAGE_CREATE","data":{"channel_id":"text-channel","message":{"author":{"id":"fixture-author"}}}}"#).await.unwrap();
            loop {
                use base64::{Engine as _,engine::general_purpose::STANDARD};
                let message=host.next().await.unwrap().unwrap();let event:Value=serde_json::from_str(message.to_text().unwrap()).unwrap();
                if event["event"]=="setImage"&&event["context"]=="stats-slot"&&let Some(image)=event["payload"]["image"].as_str().and_then(|uri|uri.strip_prefix("data:image/svg+xml;base64,")) {
                    let svg=String::from_utf8(STANDARD.decode(image).unwrap()).unwrap();if svg.contains("Messages: 1</title>")&&svg.contains("Active: 1</title>"){break;}
                }
            }
            send(&mut host,json!({"event":"keyDown","context":"stats-slot","action":"com.elgato.discord.serverstats","payload":{}})).await;
            send(&mut host,json!({"event":"keyUp","context":"stats-slot","action":"com.elgato.discord.serverstats","payload":{}})).await;
            let open=next_command(&mut peer,"SELECT_TEXT_CHANNEL").await;assert_eq!(open["args"]["channel_id"],"text-channel");reply(&mut peer,&open,json!({})).await;
            send(&mut host,json!({"event":"willAppear","context":"held-slot","action":"com.elgato.discord.pushto.mute","payload":{"controller":"Keypad","settings":{}}})).await;
            send(&mut host,json!({"event":"keyDown","context":"held-slot","action":"com.elgato.discord.pushto.mute","payload":{}})).await;
            let held=next_command(&mut peer,"SET_VOICE_SETTINGS").await;assert_eq!(held["args"]["mute"],true);reply(&mut peer,&held,json!({"mute":true})).await;
            send(&mut host,json!({"event":"sendToPlugin","context":"mute-slot","action":"com.elgato.discord.mute","payload":{"command":"disconnect"}})).await;
            let release=next_command(&mut peer,"SET_VOICE_SETTINGS").await;assert_eq!(release["args"]["mute"],false);
            // Disconnect can also flush subscription removals before closing.
            while let Ok((_, bytes)) = ipc::read_frame(&mut peer).await {
                let frame:Value=serde_json::from_slice(&bytes).unwrap();assert_eq!(frame["cmd"],"UNSUBSCRIBE");
            }
            assert!(!config::load(&config_path).unwrap().unwrap().enabled);
            assert!(tokio::time::timeout(Duration::from_millis(80),listener.accept()).await.is_err(),"Disconnect must stop automatic reconnect");
            host.close(None).await.unwrap();assert!(plugin.await.unwrap().is_ok());
        }).await.unwrap();
    }
    #[tokio::test]
    async fn enabled_sessions_resume_but_never_open_new_consent_on_startup() {
        tokio::time::timeout(Duration::from_secs(10), async {
            let dir = tempfile::tempdir().unwrap();
            let config_path = dir.path().join("private/auth.json");
            for saved_token in [true, false] {
                config::save(
                    &config_path,
                    &config::Config {
                        enabled: true,
                        client_id: "123456789012345678".into(),
                        client_secret: "fixture-secret".into(),
                        redirect_uri: String::new(),
                        scopes: vec!["rpc".into()],
                        token: saved_token.then(|| config::Token {
                            access_token: "fixture-access".into(),
                            refresh_token: "fixture-refresh".into(),
                            expires_at: config::now() + 3600,
                        }),
                    },
                )
                .unwrap();
                let path = dir.path().join(if saved_token {
                    "resume.ipc"
                } else {
                    "consent.ipc"
                });
                let ipc = UnixListener::bind(&path).unwrap();
                let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
                let options = Options {
                    host: format!("ws://{}", server.local_addr().unwrap()),
                    uuid: "fixture-plugin".into(),
                    registration: "registerPlugin".into(),
                    config: config_path.clone(),
                    ipc: vec![path],
                    oauth: "http://127.0.0.1:1/unused-token".into(),
                    widget: "http://127.0.0.1:1/unused-widget".into(),
                    avatars: "http://127.0.0.1:1".into(),
                };
                let plugin = tokio::spawn(run(options));
                let (tcp, _) = server.accept().await.unwrap();
                let mut host = tokio_tungstenite::accept_async(tcp).await.unwrap();
                let _ = host.next().await.unwrap().unwrap();
                let (mut peer, _) = ipc.accept().await.unwrap();
                assert_eq!(ipc::read_frame(&mut peer).await.unwrap().0, 0);
                ipc::write_frame(
                    &mut peer,
                    1,
                    br#"{"cmd":"DISPATCH","evt":"READY","data":{}}"#,
                )
                .await
                .unwrap();
                if saved_token {
                    let frame = rpc_read(&mut peer).await;
                    assert_eq!(frame["cmd"], "AUTHENTICATE");
                    assert_eq!(frame["args"]["access_token"], "fixture-access");
                } else {
                    assert!(
                        tokio::time::timeout(
                            Duration::from_millis(100),
                            ipc::read_frame(&mut peer)
                        )
                        .await
                        .is_err(),
                        "Restart must not show a new AUTHORIZE prompt"
                    );
                }
                host.close(None).await.unwrap();
                assert!(plugin.await.unwrap().is_ok());
                assert!(
                    config::load(&config_path).unwrap().unwrap().enabled,
                    "Host restart must retain prior Connect authorization"
                );
            }
        })
        .await
        .unwrap();
    }
    fn runtime_fixture() -> (
        Runtime,
        mpsc::Receiver<ipc::Command>,
        mpsc::Receiver<Value>,
        tempfile::TempDir,
    ) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("private/auth.json");
        config::save(
            &path,
            &config::Config {
                enabled: true,
                client_id: "123456789012345678".into(),
                client_secret: "fixture-secret".into(),
                redirect_uri: String::new(),
                scopes: vec!["rpc".into()],
                token: Some(config::Token {
                    access_token: "old-valid-token".into(),
                    refresh_token: "old-refresh".into(),
                    expires_at: config::now() + 3600,
                }),
            },
        )
        .unwrap();
        let (outgoing, host) = mpsc::channel(128);
        let options = Options {
            host: String::new(),
            uuid: String::new(),
            registration: String::new(),
            config: path,
            ipc: vec![],
            oauth: "http://127.0.0.1:1/unused".into(),
            widget: "http://127.0.0.1:1/unused".into(),
            avatars: "http://127.0.0.1:1".into(),
        };
        let mut runtime = Runtime::new(&options, outgoing).unwrap();
        let (sender, rpc) = mpsc::channel(64);
        runtime.rpc = Some(sender);
        runtime.connected = true;
        (runtime, rpc, host, dir)
    }
    async fn queued_frame(receiver: &mut mpsc::Receiver<ipc::Command>) -> Value {
        match receiver.recv().await.unwrap() {
            ipc::Command::Frame(value) => value,
            ipc::Command::Flush(done) => {
                let _ = done.send(());
                panic!("unexpected fixture flush")
            }
        }
    }
    async fn reject_token(runtime: &mut Runtime, frame: &Value) {
        runtime
            .on_rpc(ipc::Event::Frame(json!({
                "cmd":"AUTHENTICATE", "evt":"ERROR", "nonce":frame["nonce"], "data":{"code":4009}
            })))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn rejected_saved_token_refreshes_once_then_requests_new_consent() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        tokio::time::timeout(Duration::from_secs(5), async {
            let (mut runtime, mut rpc, _host, _dir) = runtime_fixture();
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            runtime.oauth_endpoint = format!("http://{}/token", listener.local_addr().unwrap());
            runtime.allow_authorize = true;
            runtime.task = Some(AbortTask(tokio::spawn(std::future::pending())));
            runtime.ready().await.unwrap();
            let saved = queued_frame(&mut rpc).await;
            assert_eq!(saved["args"]["access_token"], "old-valid-token");
            reject_token(&mut runtime, &saved).await;

            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"refresh_token=old-refresh") {
                assert_ne!(socket.read_buf(&mut request).await.unwrap(), 0);
            }
            assert!(
                String::from_utf8(request)
                    .unwrap()
                    .contains("grant_type=refresh_token")
            );
            socket
                .write_all(
                    b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                )
                .await
                .unwrap();
            let result = runtime.oauth_results.recv().await.unwrap();
            runtime.on_oauth(result).await.unwrap();
            let consent = queued_frame(&mut rpc).await;
            assert_eq!(consent["cmd"], "AUTHORIZE");
            assert_eq!(consent["args"]["scopes"], json!(["rpc"]));

            runtime
                .on_rpc(ipc::Event::Frame(json!({
                    "cmd":"AUTHORIZE", "evt":"ERROR", "nonce":consent["nonce"], "data":{"code":4008}
                })))
                .await
                .unwrap();
            assert!(runtime.message.contains("AUTHORIZE failed"));
            assert!(rpc.try_recv().is_err());
            assert!(runtime.oauth_task.is_none());
            assert_eq!(
                config::load(&runtime.config_path)
                    .unwrap()
                    .unwrap()
                    .token
                    .unwrap()
                    .access_token,
                "old-valid-token"
            );
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn rejected_token_without_refresh_requires_explicit_connect_for_consent() {
        for explicit in [false, true] {
            let (mut runtime, mut rpc, _host, _dir) = runtime_fixture();
            runtime.allow_authorize = explicit;
            runtime
                .saved
                .as_mut()
                .unwrap()
                .token
                .as_mut()
                .unwrap()
                .refresh_token
                .clear();
            runtime.ready().await.unwrap();
            let saved = queued_frame(&mut rpc).await;
            reject_token(&mut runtime, &saved).await;
            if explicit {
                assert_eq!(
                    rpc.try_recv()
                        .map(|command| match command {
                            ipc::Command::Frame(frame) => frame["cmd"].clone(),
                            _ => Value::Null,
                        })
                        .unwrap(),
                    "AUTHORIZE"
                );
            } else {
                assert!(rpc.try_recv().is_err());
                assert!(runtime.message.contains("Use Connect"));
            }
        }
    }

    #[tokio::test]
    async fn rejected_refreshed_token_requests_consent_without_repeating_refresh() {
        let (mut runtime, mut rpc, _host, _dir) = runtime_fixture();
        runtime.allow_authorize = true;
        runtime.task = Some(AbortTask(tokio::spawn(std::future::pending())));
        runtime.ready().await.unwrap();
        let saved = queued_frame(&mut rpc).await;
        reject_token(&mut runtime, &saved).await;
        runtime
            .on_oauth(OAuthResult {
                generation: runtime.generation,
                refresh: true,
                result: Ok(config::Token {
                    access_token: "refreshed-token".into(),
                    refresh_token: "rotated-refresh".into(),
                    expires_at: config::now() + 3600,
                }),
            })
            .await
            .unwrap();
        let refreshed = queued_frame(&mut rpc).await;
        assert_eq!(refreshed["args"]["access_token"], "refreshed-token");
        reject_token(&mut runtime, &refreshed).await;
        assert_eq!(queued_frame(&mut rpc).await["cmd"], "AUTHORIZE");
        assert!(runtime.oauth_task.is_none());
    }

    #[tokio::test]
    async fn stop_offline_or_without_held_controls_does_not_flush() {
        for connected in [false, true] {
            let (mut runtime, mut rpc, mut host, _dir) = runtime_fixture();
            runtime.connected = connected;
            runtime
                .inspectors
                .insert("held".into(), "com.elgato.discord.pushto.mute".into());
            if !connected {
                // Exercise the offline guard even if a held gesture has yet to be cleared.
                runtime.engine.connection(true);
                runtime.engine.host_event(&json!({"event":"willAppear","context":"held","action":"com.elgato.discord.pushto.mute","payload":{"settings":{}}}));
                runtime.engine.host_event(&json!({"event":"keyDown","context":"held","action":"com.elgato.discord.pushto.mute","payload":{}}));
            }
            tokio::time::timeout(Duration::from_millis(100), runtime.stop("Stopped"))
                .await
                .expect("stop should return without waiting on the idle transport")
                .unwrap();
            assert!(rpc.try_recv().is_err());
            assert_eq!(runtime.message, "Stopped");
            assert!(
                std::iter::from_fn(|| host.try_recv().ok())
                    .any(|event| event["payload"]["auth"]["message"] == "Stopped")
            );
        }
    }

    #[tokio::test]
    async fn voice_switch_keeps_previous_channel_if_batch_cannot_be_queued() {
        let (mut runtime, _rpc, _host, _dir) = runtime_fixture();
        runtime.voice_channel = Some("old".into());
        runtime.rpc = None;
        assert!(runtime.subscriptions(Some("new".into())).is_err());
        assert_eq!(runtime.voice_channel.as_deref(), Some("old"));
        assert_eq!(runtime.voice_revision, 0);
        let (sender, mut receiver) = mpsc::channel(1);
        runtime.rpc = Some(sender);
        runtime.subscriptions(Some("new".into())).unwrap();
        assert_eq!(runtime.voice_channel.as_deref(), Some("new"));
        assert_eq!(runtime.voice_revision, 1);
        let first = queued_frame(&mut receiver).await;
        let frames = std::iter::once(first)
            .chain(runtime.rpc_queue.drain(..).map(|command| {
                let ipc::Command::Frame(frame) = command else {
                    panic!("unexpected flush")
                };
                frame
            }))
            .collect::<Vec<_>>();
        assert_eq!(frames.len(), 10);
        assert!(
            frames[..5]
                .iter()
                .all(|frame| frame["cmd"] == "UNSUBSCRIBE" && frame["args"]["channel_id"] == "old")
        );
        assert!(
            frames[5..]
                .iter()
                .all(|frame| frame["cmd"] == "SUBSCRIBE" && frame["args"]["channel_id"] == "new")
        );
    }

    #[tokio::test]
    async fn large_guild_subscription_burst_delivers_all_message_updates() {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        use std::collections::HashSet;

        const CHANNELS: usize = 240;
        tokio::time::timeout(Duration::from_secs(8), async {
            let (fixture, _, _, dir) = runtime_fixture();
            let socket_path = dir.path().join("burst.ipc");
            let listener = UnixListener::bind(&socket_path).unwrap();
            let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let options = Options {
                host: format!("ws://{}", server.local_addr().unwrap()),
                uuid: "fixture-plugin".into(),
                registration: "registerPlugin".into(),
                config: fixture.config_path,
                ipc: vec![socket_path],
                oauth: fixture.oauth_endpoint,
                widget: fixture.widget_endpoint,
                avatars: fixture.avatar_endpoint,
            };
            let plugin = tokio::spawn(run_until(options, std::future::pending()));
            let (tcp, _) = server.accept().await.unwrap();
            let mut host = tokio_tungstenite::accept_async(tcp).await.unwrap();
            host.next().await.unwrap().unwrap();
            let (mut peer, _) = listener.accept().await.unwrap();
            assert_eq!(ipc::read_frame(&mut peer).await.unwrap().0, 0);
            ipc::write_frame(&mut peer, 1, br#"{"cmd":"DISPATCH","evt":"READY","data":{}}"#).await.unwrap();
            let auth = next_command(&mut peer, "AUTHENTICATE").await;
            reply(&mut peer, &auth, json!({"scopes":["rpc","messages.read"]})).await;
            send(&mut host, json!({"event":"willAppear","context":"stats","action":"com.elgato.discord.serverstats","payload":{"settings":{"server":"guild","select-messages":"display"}}})).await;
            let query = next_command(&mut peer, "GET_CHANNELS").await;
            assert_eq!(query["args"]["guild_id"], "guild");
            let channels: Vec<_> = (0..CHANNELS).map(|id| json!({"id": id.to_string(), "type": 0})).collect();
            reply(&mut peer, &query, json!({"channels": channels})).await;

            let traffic = async {
                let mut subscribed = HashSet::new();
                for _ in 0..CHANNELS {
                    let frame = next_command(&mut peer, "SUBSCRIBE").await;
                    assert_eq!(frame["evt"], "MESSAGE_CREATE");
                    let channel = frame["args"]["channel_id"].as_str().unwrap().parse::<usize>().unwrap();
                    assert!(channel < CHANNELS && subscribed.insert(channel));
                    reply(&mut peer, &frame, json!({})).await;
                    let dispatch = json!({"cmd":"DISPATCH","evt":"MESSAGE_CREATE","data":{"channel_id":channel.to_string()}});
                    ipc::write_frame(&mut peer, 1, &serde_json::to_vec(&dispatch).unwrap()).await.unwrap();
                }
            };
            let ui = async {
                let mut channel_list_seen = false;
                let mut message_counts = HashSet::new();
                while message_counts.len() < CHANNELS || !channel_list_seen {
                    let event: Value = serde_json::from_str(host.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
                    if event["context"] != "stats" { continue; }
                    if let Some(channels) = event["payload"]["channels"].as_array() {
                        assert_eq!(channels.len(), CHANNELS);
                        channel_list_seen = true;
                    }
                    if let Some(image) = event["payload"]["image"].as_str().and_then(|uri| uri.strip_prefix("data:image/svg+xml;base64,")) {
                        let svg = String::from_utf8(STANDARD.decode(image).unwrap()).unwrap();
                        if let Some((count, _)) = svg.split_once("<title>Messages: ").and_then(|(_, text)| text.split_once("</title>")) {
                            let count = count.parse::<usize>().unwrap();
                            if count != 0 {
                                assert!(count <= CHANNELS);
                                message_counts.insert(count);
                            }
                        }
                    }
                }
            };
            tokio::join!(traffic, ui);
            host.close(None).await.unwrap();
            plugin.await.unwrap().unwrap();
        }).await.expect("subscription traffic and all UI updates must finish");
    }

    #[tokio::test]
    async fn repeated_auth_errors_keep_safe_details_without_changing_saved_credentials() {
        let (mut runtime, mut rpc, _host, _dir) = runtime_fixture();
        let before = std::fs::read(&runtime.config_path).unwrap();
        for _ in 0..2 {
            runtime
                .request(
                    "AUTHENTICATE",
                    json!({"access_token":"fixture-token"}),
                    None,
                    None,
                )
                .unwrap();
            let request = queued_frame(&mut rpc).await;
            runtime
                .on_rpc(ipc::Event::Frame(json!({
                    "cmd":"AUTHENTICATE", "evt":"ERROR", "nonce":request["nonce"],
                    "data":{"code":5000,"error":{"message":"invalid_scope: NEVER_ECHO_SECRET"}}
                })))
                .await
                .unwrap();
            assert!(
                runtime
                    .message
                    .contains("AUTHENTICATE failed (RPC code 5000)")
            );
            assert!(runtime.message.contains("invalid_scope"));
            assert!(!runtime.message.contains("NEVER_ECHO_SECRET"));
            assert!(!runtime.authenticated);
        }
        assert_eq!(std::fs::read(&runtime.config_path).unwrap(), before);
    }
    #[tokio::test]
    async fn explicit_permission_upgrade_preserves_previous_token_until_acceptance() {
        let (mut runtime, _, _host, _dir) = runtime_fixture();
        runtime.engine.host_event(&json!({"event":"willAppear","context":"notice","action":"com.elgato.discord.notifications","payload":{"settings":{}}}));
        let flags = json!({"permissions_for_actions":true,"reauthorize":true});
        let automatic = runtime.connect_config(&flags, false).unwrap();
        assert!(!automatic.scopes.contains(&"rpc.notifications.read".into()));
        runtime.rpc = None; // No transport exists yet; explicit Connect starts no socket for empty fixture paths.
        runtime.connect(flags, true).await.unwrap();
        assert!(
            runtime
                .saved
                .as_ref()
                .unwrap()
                .scopes
                .contains(&"rpc.notifications.read".into())
        );
        assert_eq!(
            config::load(&runtime.config_path)
                .unwrap()
                .unwrap()
                .token
                .unwrap()
                .access_token,
            "old-valid-token"
        );
        let (sender, mut receiver) = mpsc::channel(64);
        runtime.rpc = Some(sender);
        runtime.task = Some(AbortTask(tokio::spawn(std::future::pending())));
        runtime.ready().await.unwrap();
        let authorize = queued_frame(&mut receiver).await;
        assert_eq!(authorize["cmd"], "AUTHORIZE");
        runtime.on_rpc(ipc::Event::Frame(json!({"cmd":"AUTHORIZE","evt":"ERROR","nonce":authorize["nonce"],"data":{"code":4008}}))).await.unwrap();
        let restored = queued_frame(&mut receiver).await;
        assert_eq!(restored["cmd"], "AUTHENTICATE");
        assert_eq!(restored["args"]["access_token"], "old-valid-token");
        assert_eq!(
            config::load(&runtime.config_path)
                .unwrap()
                .unwrap()
                .token
                .unwrap()
                .refresh_token,
            "old-refresh"
        );
        // A successfully exchanged candidate remains staged until RPC accepts it.
        let generation = runtime.generation;
        runtime
            .on_oauth(OAuthResult {
                generation,
                refresh: false,
                result: Ok(config::Token {
                    access_token: "candidate-token".into(),
                    refresh_token: "candidate-refresh".into(),
                    expires_at: config::now() + 3600,
                }),
            })
            .await
            .unwrap();
        let candidate = queued_frame(&mut receiver).await;
        assert_eq!(candidate["args"]["access_token"], "candidate-token");
        // A late reply for a prior auth request cannot commit the staged token.
        runtime
            .on_rpc(ipc::Event::Frame(
                json!({"cmd":"AUTHENTICATE","nonce":restored["nonce"],"data":{"scopes":["rpc"]}}),
            ))
            .await
            .unwrap();
        assert!(!runtime.authenticated);

        assert_eq!(
            config::load(&runtime.config_path)
                .unwrap()
                .unwrap()
                .token
                .unwrap()
                .access_token,
            "old-valid-token"
        );
        runtime.on_rpc(ipc::Event::Frame(json!({"cmd":"AUTHENTICATE","evt":"ERROR","nonce":candidate["nonce"],"data":{"code":4009}}))).await.unwrap();
        let restored = queued_frame(&mut receiver).await;
        assert_eq!(restored["args"]["access_token"], "old-valid-token");
        runtime
            .on_oauth(OAuthResult {
                generation,
                refresh: false,
                result: Ok(config::Token {
                    access_token: "accepted-token".into(),
                    refresh_token: "accepted-refresh".into(),
                    expires_at: config::now() + 3600,
                }),
            })
            .await
            .unwrap();
        let accepted = queued_frame(&mut receiver).await;
        runtime.on_rpc(ipc::Event::Frame(json!({"cmd":"AUTHENTICATE","nonce":accepted["nonce"],"data":{"scopes":["rpc","rpc.notifications.read"]}}))).await.unwrap();
        assert_eq!(
            config::load(&runtime.config_path)
                .unwrap()
                .unwrap()
                .token
                .unwrap()
                .access_token,
            "accepted-token"
        );
        let changed = runtime
            .connect_config(&json!({"client_id":"987654321098765432"}), true)
            .unwrap();
        assert!(changed.token.is_none());
        assert!(
            runtime
                .connect_config(&json!({"reauthorize":true}), true)
                .unwrap()
                .token
                .is_some()
        );
    }
    #[tokio::test]
    async fn subscription_metadata_reaches_all_affected_notification_actions() {
        let (mut runtime, mut receiver, mut host, _dir) = runtime_fixture();
        runtime.authenticated = true;
        runtime.engine.connection(true);
        for context in ["n1", "n2"] {
            runtime.engine.host_event(&json!({"event":"willAppear","context":context,"action":"com.elgato.discord.notifications","payload":{"settings":{}}}));
        }
        runtime
            .request("SUBSCRIBE", json!({}), None, Some("NOTIFICATION_CREATE"))
            .unwrap();
        let request = queued_frame(&mut receiver).await;
        runtime.on_rpc(ipc::Event::Frame(json!({"cmd":"SUBSCRIBE","evt":"ERROR","nonce":request["nonce"],"data":{"code":4006}}))).await.unwrap();
        let mut alerted = vec![];
        while let Ok(event) = host.try_recv() {
            if event["event"] == "showAlert" {
                alerted.push(event["context"].as_str().unwrap().to_owned());
            }
        }
        alerted.sort();
        assert_eq!(alerted, vec!["n1", "n2"]);
        runtime
            .request(
                "AUTHENTICATE",
                json!({"access_token":"not-for-engine"}),
                None,
                None,
            )
            .unwrap();
        let request = queued_frame(&mut receiver).await;
        let pending = &runtime.pending[request["nonce"].as_str().unwrap()];
        assert!(pending.args.is_none());
        assert!(pending.subscription_event.is_none());
    }
    #[tokio::test]
    async fn shutdown_flushes_held_release_even_when_host_ui_is_closed() {
        let (mut runtime, mut receiver, host, _dir) = runtime_fixture();
        runtime.authenticated = true;
        runtime.engine.connection(true);
        runtime.engine.host_event(&json!({"event":"willAppear","context":"held","action":"com.elgato.discord.pushto.mute","payload":{"settings":{}}}));
        let effects=runtime.engine.host_event(&json!({"event":"keyDown","context":"held","action":"com.elgato.discord.pushto.mute","payload":{}}));
        runtime.effects(effects).await.unwrap();
        assert_eq!(queued_frame(&mut receiver).await["args"]["mute"], true);
        drop(host);
        let peer = tokio::spawn(async move {
            let release = queued_frame(&mut receiver).await;
            assert_eq!(release["args"]["mute"], false);
            if let ipc::Command::Flush(done) = receiver.recv().await.unwrap() {
                done.send(()).unwrap();
            } else {
                panic!("release flush missing");
            }
        });
        tokio::time::timeout(Duration::from_millis(700), runtime.stop("Host shutdown"))
            .await
            .unwrap()
            .unwrap();
        peer.await.unwrap();
        assert!(config::load(&runtime.config_path).unwrap().unwrap().enabled);
        assert!(runtime.rpc.is_none());
    }
    #[tokio::test]
    async fn avatar_fetches_coalesce_and_cannot_repaint_after_owner_or_session_changes() {
        use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
        let (mut runtime, _rpc, mut host, _root) = runtime_fixture();
        runtime.engine.connection(true);
        for context in ["face-a", "face-b"] {
            runtime.on_host(json!({"event":"willAppear","context":context,"action":"com.elgato.discord.channel.voice","payload":{"settings":{"server":"100","channel":"200","icon":"static"}}})).await.unwrap();
        }
        runtime.engine.rpc_event(&json!({"cmd":"GET_GUILDS","data":{"guilds":[{"id":"100","icon":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]}}));
        runtime.sync_images();
        assert!(
            runtime.avatar_tasks.is_empty(),
            "Images must wait for authentication"
        );
        let server = TcpListener::bind("127.0.0.1:0").await.unwrap();
        runtime.avatar_endpoint = format!("http://{}", server.local_addr().unwrap());
        let provider = tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let (mut peer, _) = server.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.windows(4).any(|v| v == b"\r\n\r\n") {
                let mut b = [0; 1024];
                let n = peer.read(&mut b).await.unwrap();
                assert!(n > 0);
                request.extend_from_slice(&b[..n]);
            }
            let request = String::from_utf8(request).unwrap().to_lowercase();
            assert!(
                request
                    .starts_with("get /icons/100/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.png?size=128 ")
            );
            assert!(!request.contains("authorization:") && !request.contains("cookie:"));
            let mut png = std::io::Cursor::new(Vec::new());
            DynamicImage::ImageRgba8(RgbaImage::from_pixel(32, 32, Rgba([30, 180, 80, 255])))
                .write_to(&mut png, ImageFormat::Png)
                .unwrap();
            peer.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    png.get_ref().len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
            peer.write_all(png.get_ref()).await.unwrap();
            assert!(
                tokio::time::timeout(Duration::from_millis(100), server.accept())
                    .await
                    .is_err(),
                "Same image was fetched twice"
            );
        });
        while host.try_recv().is_ok() {}
        runtime.authenticated = true;
        runtime.sync_images();
        runtime.sync_images();
        assert_eq!(runtime.avatar_tasks.len(), 1);
        let result = tokio::time::timeout(Duration::from_secs(3), runtime.avatar_results.recv())
            .await
            .unwrap()
            .unwrap();
        assert!(
            result
                .image
                .as_ref()
                .unwrap()
                .starts_with("data:image/png;base64,")
        );
        runtime.on_avatar(result).await.unwrap();
        let mut images = 0;
        while let Ok(event) = host.try_recv() {
            if event["event"] == "setImage" && event["payload"]["image"].is_string() {
                images += 1;
            }
        }
        assert_eq!(images, 4, "Both states of both contexts must update");
        let effects = runtime.engine.tick();
        runtime.effects(effects).await.unwrap();
        assert!(host.try_recv().is_err());
        provider.await.unwrap();
        // Replacing the owner while an image is pending must invalidate that task,
        // even if a later action requests the identical CDN key in this session.
        runtime.engine.rpc_event(&json!({"cmd":"GET_GUILDS","data":{"guilds":[{"id":"100","icon":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"}]}}));
        runtime.sync_images();
        let (key, request) = runtime
            .avatar_tasks
            .iter()
            .next()
            .map(|(k, (id, _))| (k.clone(), *id))
            .unwrap();
        let generation = runtime.generation;
        for context in ["face-a", "face-b"] {
            runtime
                .on_host(json!({"event":"willDisappear","context":context}))
                .await
                .unwrap();
        }
        assert!(runtime.avatar_tasks.is_empty());
        runtime.on_host(json!({"event":"willAppear","context":"new-face","action":"com.elgato.discord.channel.voice","payload":{"settings":{"server":"100","channel":"200","icon":"static"}}})).await.unwrap();
        let current = runtime.avatar_tasks[&key].0;
        assert_ne!(request, current);
        while host.try_recv().is_ok() {}
        runtime
            .on_avatar(AvatarResult {
                generation,
                request,
                key: key.clone(),
                image: Some("stale-image".into()),
            })
            .await
            .unwrap();
        assert_eq!(runtime.avatar_tasks[&key].0, current);
        assert!(host.try_recv().is_err());
        runtime.generation += 1;
        runtime
            .on_avatar(AvatarResult {
                generation,
                request: current,
                key,
                image: Some("old-session".into()),
            })
            .await
            .unwrap();
        assert!(host.try_recv().is_err());
    }
    #[tokio::test]
    async fn selected_voice_reply_updates_subscriptions_and_failed_selection_preserves_them() {
        let (mut runtime, mut rpc, _host, _root) = runtime_fixture();
        runtime.authenticated = true;
        runtime.voice_channel = Some("old".into());
        runtime.engine.connection(true);
        runtime
            .request(
                "SELECT_VOICE_CHANNEL",
                json!({"channel_id":"new"}),
                None,
                None,
            )
            .unwrap();
        let request = queued_frame(&mut rpc).await;
        runtime.on_rpc(ipc::Event::Frame(json!({"cmd":"SELECT_VOICE_CHANNEL","nonce":request["nonce"],"data":{"id":"new","voice_states":[]}}))).await.unwrap();
        assert_eq!(runtime.voice_channel.as_deref(), Some("new"));
        let mut unsubscribe = 0;
        let mut subscribe = 0;
        while let Ok(ipc::Command::Frame(frame)) = rpc.try_recv() {
            if frame["cmd"] == "UNSUBSCRIBE" {
                assert_eq!(frame["args"]["channel_id"], "old");
                unsubscribe += 1;
            }
            if frame["cmd"] == "SUBSCRIBE" {
                assert_eq!(frame["args"]["channel_id"], "new");
                subscribe += 1;
            }
        }
        assert_eq!((unsubscribe, subscribe), (5, 5));
        runtime
            .request(
                "SELECT_VOICE_CHANNEL",
                json!({"channel_id":"denied"}),
                None,
                None,
            )
            .unwrap();
        let request = queued_frame(&mut rpc).await;
        runtime.on_rpc(ipc::Event::Frame(json!({"cmd":"SELECT_VOICE_CHANNEL","nonce":request["nonce"],"evt":"ERROR","data":{"code":4006}}))).await.unwrap();
        assert_eq!(runtime.voice_channel.as_deref(), Some("new"));
        assert!(rpc.try_recv().is_err());
    }

    #[tokio::test]
    async fn delayed_selected_channel_query_does_not_undo_a_newer_join() {
        let (mut runtime, mut rpc, mut host, _root) = runtime_fixture();
        runtime.authenticated = true;
        runtime.engine.connection(true);
        runtime
            .request("GET_SELECTED_VOICE_CHANNEL", json!({}), None, None)
            .unwrap();
        let old = queued_frame(&mut rpc).await;
        runtime.on_host(json!({"event":"willAppear","context":"voice","action":"com.elgato.discord.channel.voice","payload":{"settings":{"channel":"new"}}})).await.unwrap();
        runtime
            .on_rpc(ipc::Event::Frame(
                json!({"cmd":"DISPATCH","evt":"VOICE_CHANNEL_SELECT","data":{"channel_id":"new"}}),
            ))
            .await
            .unwrap();
        while rpc.try_recv().is_ok() {}
        while host.try_recv().is_ok() {}
        runtime.on_rpc(ipc::Event::Frame(json!({"cmd":"GET_SELECTED_VOICE_CHANNEL","nonce":old["nonce"],"data":{"id":"old","voice_states":[]}}))).await.unwrap();
        assert_eq!(runtime.voice_channel.as_deref(), Some("new"));
        assert!(rpc.try_recv().is_err());
        assert!(host.try_recv().is_err());
        let effects = runtime
            .engine
            .host_event(&json!({"event":"sendToPlugin","context":"voice"}));
        assert!(effects.iter().any(
            |e| matches!(e,Effect::Host(v) if v["event"]=="setState"&&v["payload"]["state"]==1)
        ));
    }
}
