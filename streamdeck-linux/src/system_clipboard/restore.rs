//! Text paste transaction. One private worker owns MIME capture, serving and delayed restoration.
use super::{mime_wayland, mime_x11};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub(super) const PASSWORD_MANAGER_HINT: &str = "x-kde-passwordManagerHint";

// A confidential selection gets the same cleanup as a previously empty
// selection. Skip all payload requests, including the hint itself.
pub(super) fn capture_if_public<T: Default>(
    confidential: bool,
    capture: impl FnOnce() -> Result<T>,
) -> Result<T> {
    if confidential {
        Ok(T::default())
    } else {
        capture()
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub enabled: bool,
    pub delay_ms: u64,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            delay_ms: 250,
        }
    }
}
impl Preferences {
    pub fn validate(self) -> Result<Self> {
        ensure!(
            self.delay_ms <= 10_000,
            "Clipboard restore delay must be 0–10000 ms"
        );
        Ok(self)
    }
}
enum Snapshot {
    Wayland(mime_wayland::Bundle),
    X11(mime_x11::Bundle),
}
enum Backend {
    Wayland(mime_wayland::Clipboard),
    X11(mime_x11::Clipboard),
}
impl Backend {
    fn connect(cancel: Arc<AtomicBool>) -> Result<Self> {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            Ok(Self::Wayland(mime_wayland::Clipboard::connect(cancel)?))
        } else {
            Ok(Self::X11(mime_x11::Clipboard::connect(cancel)?))
        }
    }
    fn capture(&mut self) -> Result<Snapshot> {
        match self {
            Self::Wayland(b) => Ok(Snapshot::Wayland(b.capture_protected()?)),
            Self::X11(b) => Ok(Snapshot::X11(b.capture()?)),
        }
    }
    fn text(&mut self, text: String, captured: bool) -> Result<()> {
        match self {
            Self::Wayland(b) => b.publish_protected(
                ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"]
                    .into_iter()
                    .map(|mime| {
                        (
                            mime.into(),
                            zeroize::Zeroizing::new(text.as_bytes().to_vec()),
                        )
                    })
                    .collect(),
                captured,
            ),
            Self::X11(b) => {
                let bundle = b.text(&text)?;
                b.publish(bundle, captured)
            }
        }
    }
    fn publish(&mut self, saved: Snapshot) -> Result<()> {
        match (self, saved) {
            (Self::Wayland(b), Snapshot::Wayland(s)) => b.publish_protected(s, false),
            (Self::X11(b), Snapshot::X11(s)) => b.publish(s, false),
            _ => unreachable!(),
        }
    }
    fn owns(&mut self) -> Result<bool> {
        match self {
            Self::Wayland(b) => b.owns(),
            Self::X11(b) => b.owns(),
        }
    }
    fn poll(&mut self) -> Result<()> {
        match self {
            Self::Wayland(b) => b.poll(),
            Self::X11(b) => b.poll(),
        }
    }
}
enum Command {
    Prepare(String, mpsc::Sender<Result<()>>),
    Finish(Duration),
    Abandon,
}
pub struct Worker {
    sender: mpsc::SyncSender<Command>,
    cancel: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
    errors: mpsc::Receiver<String>,
}
impl Worker {
    pub fn new() -> Self {
        let (sender, receiver) = mpsc::sync_channel(8);
        let (errors_tx, errors) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stopped = cancel.clone();
        let thread = thread::spawn(move || {
            let mut backend: Option<Backend> = None;
            let mut saved: Option<Snapshot> = None;
            let mut due: Option<Instant> = None;
            while !stopped.load(Ordering::Acquire) {
                let command = receiver.recv_timeout(Duration::from_millis(5));
                if stopped.load(Ordering::Acquire) {
                    break;
                }
                match command {
                    Ok(Command::Prepare(text, reply)) => {
                        due = None;
                        let result = (|| -> Result<()> {
                            if backend.is_none() {
                                backend = Some(Backend::connect(stopped.clone())?);
                            }
                            let b = backend.as_mut().unwrap();
                            if saved.is_some() && !b.owns()? {
                                saved = None;
                            }
                            let captured = saved.is_none();
                            if captured {
                                saved =
                                    Some(b.capture().context("Capture clipboard before paste")?);
                            }
                            b.text(text, captured)
                                .context("Publish temporary paste clipboard")?;
                            Ok(())
                        })();
                        if result.is_err() && !stopped.load(Ordering::Acquire) {
                            if backend.as_mut().is_some_and(|b| b.owns().unwrap_or(false)) {
                                due = Some(Instant::now());
                            } else {
                                saved = None;
                            }
                        }
                        let _ = reply.send(result);
                    }
                    Ok(Command::Finish(delay)) => {
                        due = Some(Instant::now() + delay);
                    }
                    Ok(Command::Abandon) => {
                        saved = None;
                        due = None;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                if let Some(b) = &mut backend {
                    let result = (|| -> Result<()> {
                        b.poll()?;
                        if saved.is_some() && !b.owns()? {
                            saved = None;
                            due = None;
                        }
                        if due.is_some_and(|d| Instant::now() >= d) {
                            due = None;
                            if let Some(snapshot) = saved.take() {
                                b.publish(snapshot)?;
                            }
                        }
                        Ok(())
                    })();
                    if let Err(error) = result {
                        if stopped.load(Ordering::Acquire) {
                            break;
                        }
                        saved = None;
                        due = None;
                        backend = None;
                        let _ = errors_tx.send(format!("Clipboard restoration stopped: {error:#}"));
                    }
                }
            }
            // The connection must stay alive to serve a restored selection.
            // Closing it here releases the temporary selection and drops saved bytes.
        });
        Self {
            sender,
            cancel,
            thread: Some(thread),
            errors,
        }
    }
    pub fn prepare(&self, text: String) -> Result<mpsc::Receiver<Result<()>>> {
        let (tx, rx) = mpsc::channel();
        self.sender
            .try_send(Command::Prepare(text, tx))
            .context("Clipboard worker unavailable")?;
        Ok(rx)
    }
    pub fn finish(&self, delay_ms: u64) {
        let _ = self
            .sender
            .try_send(Command::Finish(Duration::from_millis(delay_ms)));
    }
    pub fn abandon(&self) {
        let _ = self.sender.try_send(Command::Abandon);
    }
    pub fn errors(&self) -> impl Iterator<Item = String> + '_ {
        self.errors.try_iter()
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
