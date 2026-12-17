//! Bounded local X11 CLIPBOARD capture and in-memory selection ownership.
use super::restore::{PASSWORD_MANAGER_HINT, capture_if_public};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    io,
    os::fd::AsRawFd,
    sync::{Arc, atomic::AtomicBool},
    time::{Duration, Instant},
};
use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xfixes::{self, ConnectionExt as _},
        xproto::*,
    },
    rust_connection::{DefaultStream, PollMode, RustConnection, Stream},
    utils::RawFdContainer,
    wrapper::ConnectionExt as _,
};
use x11rb_protocol::{
    parse_display::{ConnectAddress, parse_display},
    xauth::get_auth,
};
use zeroize::Zeroizing;

const MAX_BYTES: usize = 16 * 1024 * 1024;
const CHUNK: usize = 64 * 1024;
#[derive(Clone, Debug, PartialEq)]
pub struct Value {
    pub kind: Atom,
    pub format: u8,
    pub bytes: Zeroizing<Vec<u8>>,
}
pub type Bundle = BTreeMap<Atom, Value>;
struct BoundedStream {
    inner: DefaultStream,
    deadline: std::cell::Cell<Instant>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
}
impl BoundedStream {
    fn check(&self) -> io::Result<()> {
        if self.cancel.load(std::sync::atomic::Ordering::Acquire)
            || Instant::now() >= self.deadline.get()
        {
            Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "X11 clipboard request cancelled or timed out",
            ))
        } else {
            Ok(())
        }
    }
}
impl Stream for BoundedStream {
    fn poll(&self, mode: PollMode) -> io::Result<()> {
        loop {
            self.check()?;
            let mut fd = libc::pollfd {
                fd: self.inner.as_raw_fd(),
                events: (if mode.readable() { libc::POLLIN } else { 0 })
                    | (if mode.writable() { libc::POLLOUT } else { 0 }),
                revents: 0,
            };
            let millis = self
                .deadline
                .get()
                .saturating_duration_since(Instant::now())
                .as_millis()
                .min(100) as i32;
            let n = unsafe { libc::poll(&mut fd, 1, millis) };
            if n > 0 {
                return self.check();
            }
            if n < 0 {
                let error = io::Error::last_os_error();
                if error.kind() != io::ErrorKind::Interrupted {
                    return Err(error);
                }
            }
        }
    }
    fn read(&self, buffer: &mut [u8], fds: &mut Vec<RawFdContainer>) -> io::Result<usize> {
        self.check()?;
        self.inner.read(buffer, fds)
    }
    fn write(&self, buffer: &[u8], fds: &mut Vec<RawFdContainer>) -> io::Result<usize> {
        self.check()?;
        self.inner.write(buffer, fds)
    }
}

struct Transfer {
    window: Window,
    property: Atom,
    value: Value,
    offset: usize,
    deadline: Instant,
}
pub struct Clipboard {
    connection: RustConnection<BoundedStream>,
    window: Window,
    selection: Atom,
    targets: Atom,
    timestamp: Atom,
    incr: Atom,
    property: Atom,
    generation: u64,
    captured_generation: u64,
    captured_owner: Window,
    owned: bool,
    stamp: u32,
    contents: Bundle,
    transfers: Vec<Transfer>,
}
impl Clipboard {
    pub fn connect(cancel: Arc<AtomicBool>) -> Result<Self> {
        let parsed = parse_display(None)?;
        let socket = parsed
            .connect_instruction()
            .find_map(|a| match a {
                ConnectAddress::Socket(p) => Some(p),
                _ => None,
            })
            .context("Clipboard requires a local X11 socket")?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let unix = runtime
            .block_on(async {
                tokio::time::timeout(
                    Duration::from_millis(500),
                    tokio::net::UnixStream::connect(socket),
                )
                .await
            })??
            .into_std()?;
        let (stream, (family, address)) = DefaultStream::from_unix_stream(unix)?;
        let (name, data) = get_auth(family, &address, parsed.display)
            .unwrap_or(None)
            .unwrap_or_default();
        let connection = RustConnection::connect_to_stream_with_auth_info(
            BoundedStream {
                inner: stream,
                deadline: std::cell::Cell::new(Instant::now() + Duration::from_secs(2)),
                cancel,
            },
            usize::from(parsed.screen),
            name,
            data,
        )?;
        let root = connection.setup().roots[usize::from(parsed.screen)].root;
        connection.xfixes_query_version(2, 0)?.reply()?;
        let window = connection.generate_id()?;
        connection
            .create_window(
                0,
                window,
                root,
                0,
                0,
                1,
                1,
                0,
                WindowClass::INPUT_ONLY,
                0,
                &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
            )?
            .check()?;
        let atom =
            |s: &[u8]| -> Result<Atom> { Ok(connection.intern_atom(false, s)?.reply()?.atom) };
        let selection = atom(b"CLIPBOARD")?;
        let targets = atom(b"TARGETS")?;
        let timestamp = atom(b"TIMESTAMP")?;
        let incr = atom(b"INCR")?;
        let property = atom(b"_DECKFORGE_CLIPBOARD")?;
        connection
            .xfixes_select_selection_input(
                window,
                selection,
                xfixes::SelectionEventMask::SET_SELECTION_OWNER
                    | xfixes::SelectionEventMask::SELECTION_WINDOW_DESTROY
                    | xfixes::SelectionEventMask::SELECTION_CLIENT_CLOSE,
            )?
            .check()?;
        Ok(Self {
            connection,
            window,
            selection,
            targets,
            timestamp,
            incr,
            property,
            generation: 0,
            captured_generation: 0,
            captured_owner: 0,
            owned: false,
            stamp: 0,
            contents: Bundle::new(),
            transfers: vec![],
        })
    }
    fn deadline(&self, duration: Duration) -> Instant {
        let deadline = Instant::now() + duration;
        self.connection.stream().deadline.set(deadline);
        deadline
    }
    fn owner(&self) -> Result<Window> {
        Ok(self
            .connection
            .get_selection_owner(self.selection)?
            .reply()?
            .owner)
    }
    fn next(&mut self) -> Result<Option<Event>> {
        let event = self.connection.poll_for_event()?;
        if let Some(e) = &event {
            self.handle(e)?;
        }
        Ok(event)
    }
    fn handle(&mut self, event: &Event) -> Result<()> {
        self.transfers.retain(|t| Instant::now() < t.deadline);
        match event {
            Event::XfixesSelectionNotify(e) if e.selection == self.selection => {
                self.generation += 1;
                if e.owner != self.window {
                    self.owned = false;
                    self.contents.clear();
                }
            }
            Event::SelectionClear(e) if e.selection == self.selection => {
                self.owned = false;
                self.contents.clear();
            }
            Event::SelectionRequest(e) => self.serve(e)?,
            Event::PropertyNotify(e) if e.state == Property::DELETE => {
                if let Some(i) = self
                    .transfers
                    .iter()
                    .position(|t| t.window == e.window && t.property == e.atom)
                {
                    let t = &mut self.transfers[i];
                    let end = (t.offset + CHUNK).min(t.value.bytes.len());
                    let bytes = &t.value.bytes[t.offset..end];
                    let result = self
                        .connection
                        .change_property(
                            PropMode::REPLACE,
                            t.window,
                            t.property,
                            t.value.kind,
                            t.value.format,
                            (bytes.len() / usize::from(t.value.format / 8)) as u32,
                            bytes,
                        )?
                        .check();
                    let finished = bytes.is_empty() || result.is_err();
                    t.offset = end;
                    if finished {
                        self.transfers.remove(i);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn serve(&mut self, e: &SelectionRequestEvent) -> Result<()> {
        let property = if e.property == 0 {
            e.target
        } else {
            e.property
        };
        let value = if !self.owned || e.selection != self.selection {
            None
        } else if e.target == self.targets {
            let atoms: Vec<_> = self
                .contents
                .keys()
                .copied()
                .chain([self.targets, self.timestamp])
                .collect();
            Some(Value {
                kind: AtomEnum::ATOM.into(),
                format: 32,
                bytes: Zeroizing::new(atoms.iter().flat_map(|n| n.to_ne_bytes()).collect()),
            })
        } else if e.target == self.timestamp {
            Some(Value {
                kind: AtomEnum::INTEGER.into(),
                format: 32,
                bytes: Zeroizing::new(self.stamp.to_ne_bytes().to_vec()),
            })
        } else {
            self.contents.get(&e.target).cloned()
        };
        let accepted = if let Some(value) = value {
            if value.bytes.len() <= CHUNK {
                self.connection
                    .change_property(
                        PropMode::REPLACE,
                        e.requestor,
                        property,
                        value.kind,
                        value.format,
                        (value.bytes.len() / usize::from(value.format / 8)) as u32,
                        &value.bytes,
                    )?
                    .check()
                    .is_ok()
            } else if self.transfers.len() < 32
                && self
                    .transfers
                    .iter()
                    .map(|t| t.value.bytes.len())
                    .sum::<usize>()
                    + value.bytes.len()
                    <= 32 * 1024 * 1024
                && !self
                    .transfers
                    .iter()
                    .any(|t| t.window == e.requestor && t.property == property)
            {
                let ok = self
                    .connection
                    .change_window_attributes(
                        e.requestor,
                        &ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE),
                    )?
                    .check()
                    .is_ok()
                    && self
                        .connection
                        .change_property32(
                            PropMode::REPLACE,
                            e.requestor,
                            property,
                            self.incr,
                            &[value.bytes.len() as u32],
                        )?
                        .check()
                        .is_ok();
                if ok {
                    self.transfers.push(Transfer {
                        window: e.requestor,
                        property,
                        value,
                        offset: 0,
                        deadline: Instant::now() + Duration::from_secs(3),
                    });
                }
                ok
            } else {
                false
            }
        } else {
            false
        };
        let reply = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: e.time,
            requestor: e.requestor,
            selection: e.selection,
            target: e.target,
            property: if accepted { property } else { 0 },
        };
        // A requestor may close while its data is being sent. It does not invalidate our selection.
        let _ = self
            .connection
            .send_event(false, e.requestor, EventMask::NO_EVENT, reply)?
            .check();
        Ok(())
    }
    pub fn poll(&mut self) -> Result<()> {
        self.deadline(Duration::from_millis(250));
        for _ in 0..128 {
            if self.next()?.is_none() {
                break;
            }
        }
        self.connection.flush()?;
        Ok(())
    }
    pub fn owns(&mut self) -> Result<bool> {
        self.poll()?;
        Ok(self.owned && self.owner()? == self.window)
    }
    fn wait(&self, deadline: Instant) -> Result<()> {
        ensure!(
            !self
                .connection
                .stream()
                .cancel
                .load(std::sync::atomic::Ordering::Acquire),
            "Clipboard capture cancelled"
        );
        ensure!(Instant::now() < deadline, "Clipboard capture timed out");
        std::thread::sleep(Duration::from_millis(2));
        Ok(())
    }
    fn property_value(&self) -> Result<Value> {
        let v = self
            .connection
            .get_property(
                true,
                self.window,
                self.property,
                AtomEnum::ANY,
                0,
                (MAX_BYTES / 4 + 1) as u32,
            )?
            .reply()?;
        let bytes = Zeroizing::new(v.value);
        ensure!(
            v.bytes_after == 0 && bytes.len() <= MAX_BYTES,
            "Clipboard capture exceeds 16 MiB"
        );
        ensure!(
            matches!(v.format, 8 | 16 | 32),
            "Clipboard format is invalid"
        );
        Ok(Value {
            kind: v.type_,
            format: v.format,
            bytes,
        })
    }
    fn receive(&mut self, target: Atom, deadline: Instant) -> Result<Value> {
        self.connection
            .delete_property(self.window, self.property)?
            .check()?;
        self.connection.convert_selection(
            self.window,
            self.selection,
            target,
            self.property,
            x11rb::CURRENT_TIME,
        )?;
        self.connection.flush()?;
        loop {
            if let Some(Event::SelectionNotify(e)) = self.next()?
                && e.requestor == self.window
                && e.target == target
            {
                ensure!(
                    e.property == self.property,
                    "Clipboard provider refused a requested format"
                );
                break;
            }
            self.wait(deadline)?;
        }
        let value = self.property_value()?;
        if value.kind != self.incr {
            return Ok(value);
        }
        let mut result: Option<Value> = None;
        loop {
            self.connection.flush()?;
            if let Some(Event::PropertyNotify(e)) = self.next()?
                && e.window == self.window
                && e.atom == self.property
                && e.state == Property::NEW_VALUE
            {
                let chunk = self.property_value()?;
                if let Some(out) = &mut result {
                    ensure!(
                        out.kind == chunk.kind && out.format == chunk.format,
                        "Clipboard INCR format changed"
                    );
                    ensure!(
                        out.bytes.len() + chunk.bytes.len() <= MAX_BYTES,
                        "Clipboard capture exceeds 16 MiB"
                    );
                    if chunk.bytes.is_empty() {
                        return Ok(result.unwrap());
                    }
                    out.bytes.extend_from_slice(&chunk.bytes);
                } else if chunk.bytes.is_empty() {
                    return Ok(chunk);
                } else {
                    result = Some(chunk);
                }
            }
            self.wait(deadline)?;
        }
    }
    pub fn capture(&mut self) -> Result<Bundle> {
        self.poll()?;
        let deadline = self.deadline(Duration::from_secs(3));
        self.captured_owner = self.owner()?;
        while self.next()?.is_some() {}
        self.captured_generation = self.generation;
        if self.captured_owner == 0 {
            return Ok(Bundle::new());
        }
        let targets = self.receive(self.targets, deadline)?;
        ensure!(
            targets.kind == u32::from(AtomEnum::ATOM)
                && targets.format == 32
                && targets.bytes.len() <= 256 * 4,
            "Invalid clipboard target list"
        );
        let hint = self
            .connection
            .intern_atom(true, PASSWORD_MANAGER_HINT.as_bytes())?
            .reply()?
            .atom;
        capture_targets(&targets.bytes, hint, |atoms| {
            self.receive_targets(atoms, deadline)
        })
    }
    fn receive_targets(
        &mut self,
        mut atoms: std::collections::BTreeSet<Atom>,
        deadline: Instant,
    ) -> Result<Bundle> {
        let skip = [
            self.targets,
            self.timestamp,
            self.incr,
            self.connection
                .intern_atom(false, b"MULTIPLE")?
                .reply()?
                .atom,
            self.connection
                .intern_atom(false, b"SAVE_TARGETS")?
                .reply()?
                .atom,
        ];
        atoms.retain(|atom| !skip.contains(atom));
        ensure!(
            !atoms.is_empty() && atoms.len() <= 32,
            "Clipboard format list exceeds limits or is empty"
        );
        let mut bundle = Bundle::new();
        let mut total = 0;
        for atom in atoms {
            let value = self.receive(atom, deadline)?;
            total += value.bytes.len();
            ensure!(total <= MAX_BYTES, "Clipboard capture exceeds 16 MiB");
            ensure!(
                self.owner()? == self.captured_owner,
                "Clipboard changed while capturing"
            );
            while self.next()?.is_some() {}
            ensure!(
                self.generation == self.captured_generation,
                "Clipboard changed while capturing"
            );
            bundle.insert(atom, value);
        }
        Ok(bundle)
    }
    pub fn text(&self, text: &str) -> Result<Bundle> {
        [
            b"UTF8_STRING".as_slice(),
            b"text/plain;charset=utf-8",
            b"text/plain",
        ]
        .into_iter()
        .map(|name| {
            let atom = self.connection.intern_atom(false, name)?.reply()?.atom;
            Ok((
                atom,
                Value {
                    kind: atom,
                    format: 8,
                    bytes: Zeroizing::new(text.as_bytes().to_vec()),
                },
            ))
        })
        .collect()
    }
    pub fn publish(&mut self, bundle: Bundle, captured: bool) -> Result<()> {
        self.poll()?;
        if captured {
            ensure!(
                self.owner()? == self.captured_owner && self.generation == self.captured_generation,
                "Clipboard changed after capture"
            );
        } else {
            ensure!(self.owns()?, "Clipboard ownership was lost");
        }
        // Server timestamp avoids a delayed selection write superseding a newer external copy.
        self.connection
            .change_property8(
                PropMode::REPLACE,
                self.window,
                self.property,
                AtomEnum::STRING,
                &[0],
            )?
            .check()?;
        let deadline = self.deadline(Duration::from_millis(250));
        loop {
            if let Some(Event::PropertyNotify(e)) = self.next()?
                && e.window == self.window
                && e.atom == self.property
                && e.state == Property::NEW_VALUE
            {
                self.stamp = e.time;
                break;
            }
            self.wait(deadline)?;
        }
        if captured {
            ensure!(
                self.owner()? == self.captured_owner && self.generation == self.captured_generation,
                "Clipboard changed after capture"
            );
        } else {
            ensure!(self.owns()?, "Clipboard ownership was lost");
        }
        let owner = if bundle.is_empty() { 0 } else { self.window };
        self.connection
            .set_selection_owner(owner, self.selection, self.stamp)?
            .check()?;
        ensure!(self.owner()? == owner, "Clipboard ownership was lost");
        self.contents = bundle;
        self.owned = owner != 0;
        Ok(())
    }
}

fn capture_targets(
    targets: &[u8],
    hint: Atom,
    read: impl FnOnce(std::collections::BTreeSet<Atom>) -> Result<Bundle>,
) -> Result<Bundle> {
    let atoms: std::collections::BTreeSet<_> = targets
        .chunks_exact(4)
        .map(|b| u32::from_ne_bytes(b.try_into().unwrap()))
        .collect();
    capture_if_public(hint != 0 && atoms.contains(&hint), || read(atoms))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn password_manager_hint_prevents_x11_target_requests() -> Result<()> {
        let advertised: Vec<_> = [5u32, 12].into_iter().flat_map(u32::to_ne_bytes).collect();
        let captured = capture_targets(&advertised, 12, |_| {
            panic!("confidential targets were read")
        })?;
        assert!(captured.is_empty());
        capture_targets(&advertised, 0, |targets| {
            assert_eq!(targets.into_iter().collect::<Vec<_>>(), [5, 12]);
            Ok(Bundle::new())
        })?;
        Ok(())
    }

    #[test]
    #[ignore = "Requires tests/clipboard_restore_x11.py and its owned Xvfb"]
    fn private_x11_clipboard_restore() -> Result<()> {
        use std::{fs, os::unix::net::UnixStream, sync::atomic::Ordering};
        let root = std::path::PathBuf::from(
            std::env::var_os("DECKFORGE_PRIVATE_X11_CLIPBOARD")
                .context("Private fixture required")?,
        );
        ensure!(
            root.starts_with("/tmp")
                && root
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("deckforge-x11-clipboard-")
                && std::env::var_os("WAYLAND_DISPLAY").is_none(),
            "Private X11 fixture required"
        );
        let parsed = parse_display(None)?;
        let path = parsed
            .connect_instruction()
            .find_map(|a| match a {
                ConnectAddress::Socket(p) => Some(p),
                _ => None,
            })
            .unwrap();
        let socket = UnixStream::connect(path)?;
        let mut cred: libc::ucred = unsafe { std::mem::zeroed() };
        let mut size = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
        ensure!(
            unsafe {
                libc::getsockopt(
                    socket.as_raw_fd(),
                    libc::SOL_SOCKET,
                    libc::SO_PEERCRED,
                    (&mut cred as *mut libc::ucred).cast(),
                    &mut size,
                )
            } == 0
                && cred.uid == unsafe { libc::getuid() }
                && cred.pid == std::env::var("DECKFORGE_PRIVATE_X11_PID")?.parse::<i32>()?,
            "X11 fixture PID mismatch"
        );
        let mut reader = Clipboard::connect(Arc::new(AtomicBool::new(false)))?;
        let mut original = reader.text("Original 🌍")?;
        for (name, format, bytes) in [
            ("text/html", 8, b"<b>Original</b>".to_vec()),
            ("text/uri-list", 8, b"file:///tmp/original\r\n".to_vec()),
            ("application/x-binary", 8, vec![42; 1024 * 1024]),
            ("application/x-words", 16, vec![0, 1, 254, 255]),
            ("application/x-numbers", 32, vec![0, 1, 2, 255]),
        ] {
            let atom = reader
                .connection
                .intern_atom(false, name.as_bytes())?
                .reply()?
                .atom;
            original.insert(
                atom,
                Value {
                    kind: atom,
                    format,
                    bytes: Zeroizing::new(bytes),
                },
            );
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let bundle = original.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let owner = std::thread::spawn(move || -> Result<()> {
            let mut clipboard = Clipboard::connect(stopped.clone())?;
            clipboard.capture()?;
            clipboard.publish(bundle, true)?;
            tx.send(())?;
            while !stopped.load(Ordering::Acquire) {
                clipboard.poll()?;
                std::thread::sleep(Duration::from_millis(1));
            }
            Ok(())
        });
        rx.recv_timeout(Duration::from_secs(2))?;
        ensure!(
            reader.capture()? == original,
            "X11 raw formats/INCR capture changed bytes"
        );
        let worker = crate::system_clipboard::restore::Worker::new();
        worker
            .prepare("First".into())?
            .recv_timeout(Duration::from_secs(4))??;
        worker.finish(1000);
        worker
            .prepare("Second".into())?
            .recv_timeout(Duration::from_secs(4))??;
        worker.finish(25);
        std::thread::sleep(Duration::from_millis(100));
        ensure!(
            reader.capture()? == original,
            "X11 restoration lost formats or INCR data"
        );
        worker
            .prepare("Temporary".into())?
            .recv_timeout(Duration::from_secs(4))??;
        reader.capture()?;
        let external = reader.text("External")?;
        reader.publish(external.clone(), true)?;
        worker.finish(20);
        std::thread::sleep(Duration::from_millis(100));
        ensure!(reader.owns()?, "Restore stole newer external clipboard");
        // Empty selection returns to empty instead of becoming empty text.
        reader.publish(Bundle::new(), false)?;
        worker
            .prepare("Over empty".into())?
            .recv_timeout(Duration::from_secs(4))??;
        worker.finish(20);
        std::thread::sleep(Duration::from_millis(100));
        ensure!(
            reader.capture()?.is_empty(),
            "Empty X11 clipboard not restored"
        );
        ensure!(worker.errors().next().is_none(), "Unexpected worker error");
        stop.store(true, Ordering::Release);
        let _ = owner.join().unwrap();
        drop(worker);
        fs::write(
            root.join("proof.json"),
            serde_json::to_vec_pretty(
                &serde_json::json!({"raw_formats_8_16_32":true,"incr_receive_and_serve_1mib":true,"queue_restores_original":true,"external_copy_preserved":true,"empty_restored":true,"user_clipboard_used":false}),
            )?,
        )?;
        Ok(())
    }
}
