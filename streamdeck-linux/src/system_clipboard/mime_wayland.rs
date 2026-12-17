//! Offer-scoped, bounded, memory-only MIME capture. Tested before restore integration.
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{self, Read, Write},
    os::fd::{AsFd, AsRawFd, FromRawFd, RawFd},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, EventQueue, Proxy, QueueHandle,
    backend::ObjectId,
    protocol::{wl_callback, wl_registry, wl_seat},
};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1 as ed, ext_data_control_manager_v1 as em,
    ext_data_control_offer_v1 as eo, ext_data_control_source_v1 as es,
};
use wayland_protocols_wlr::data_control::v1::client::{
    zwlr_data_control_device_v1 as wd, zwlr_data_control_manager_v1 as wm,
    zwlr_data_control_offer_v1 as wo, zwlr_data_control_source_v1 as ws,
};

const MAX_FORMATS: usize = 32;
const MAX_BYTES: usize = 16 * 1024 * 1024;
use super::restore::{PASSWORD_MANAGER_HINT, capture_if_public};
use zeroize::Zeroizing;

pub type Bundle = BTreeMap<String, Zeroizing<Vec<u8>>>;
#[derive(Clone)]
enum Offer {
    Ext(eo::ExtDataControlOfferV1),
    Wlr(wo::ZwlrDataControlOfferV1),
}
impl Offer {
    fn id(&self) -> ObjectId {
        match self {
            Self::Ext(o) => o.id(),
            Self::Wlr(o) => o.id(),
        }
    }
    fn destroy(&self) {
        match self {
            Self::Ext(o) => o.destroy(),
            Self::Wlr(o) => o.destroy(),
        }
    }
    fn receive(&self, mime: String, fd: std::os::fd::BorrowedFd<'_>) {
        match self {
            Self::Ext(o) => o.receive(mime, fd),
            Self::Wlr(o) => o.receive(mime, fd),
        }
    }
}
#[derive(Clone, Default)]
struct OfferInfo {
    confidential: bool,
    formats: Vec<String>,
    invalid: bool,
}
impl OfferInfo {
    fn advertise(&mut self, mime: String) {
        if mime.eq_ignore_ascii_case(PASSWORD_MANAGER_HINT) {
            self.confidential = true;
            return;
        }
        if self.formats.contains(&mime) {
            return;
        }
        if mime.len() > 256 || mime.is_empty() || self.formats.len() >= MAX_FORMATS {
            self.invalid = true;
        } else {
            self.formats.push(mime);
        }
    }

    fn capture(self, read: impl FnOnce(Vec<String>) -> Result<Bundle>) -> Result<Bundle> {
        capture_if_public(self.confidential, || {
            ensure!(!self.invalid, "Clipboard format list exceeds limits");
            ensure!(
                !self.formats.is_empty(),
                "Clipboard provider advertises no formats"
            );
            read(self.formats)
        })
    }
}
#[derive(Default)]
struct State {
    globals: Vec<(u32, String, u32)>,
    offers: HashMap<ObjectId, OfferInfo>,
    selected: Option<Offer>,
    generation: u64,
    seen: bool,
    sync: u32,
    error: Option<String>,
    owned: Option<ObjectId>,
    contents: Arc<Bundle>,
    transfers: Vec<Transfer>,
}
impl State {
    fn select(&mut self, offer: Option<Offer>) {
        if let Some(old) = self.selected.take() {
            self.offers.remove(&old.id());
            old.destroy();
        }
        self.selected = offer;
        self.generation += 1;
        self.seen = true;
    }
    fn mime(&mut self, id: ObjectId, mime: String) {
        // GTK may expose X11 selection protocol targets through its Wayland offer.
        // These are commands/metadata, not clipboard content; SAVE_TARGETS can wait
        // for a clipboard manager indefinitely when requested as a byte stream.
        if matches!(
            mime.as_str(),
            "TARGETS" | "TIMESTAMP" | "MULTIPLE" | "SAVE_TARGETS" | "INCR"
        ) {
            return;
        }
        self.offers.entry(id).or_default().advertise(mime);
    }
    fn ignore(&mut self, offer: Option<Offer>) {
        if let Some(offer) = offer {
            self.offers.remove(&offer.id());
            offer.destroy();
        }
    }
}
impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        s: &mut Self,
        _: &wl_registry::WlRegistry,
        e: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match e {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => s.globals.push((name, interface, version)),
            wl_registry::Event::GlobalRemove { name }
                if s.globals.iter().any(|(id, interface, _)| {
                    *id == name
                        && matches!(
                            interface.as_str(),
                            "wl_seat"
                                | "ext_data_control_manager_v1"
                                | "zwlr_data_control_manager_v1"
                        )
                }) =>
            {
                s.error = Some("Clipboard seat or manager disappeared".into())
            }
            _ => {}
        }
    }
}
impl Dispatch<wl_callback::WlCallback, u32> for State {
    fn event(
        s: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        n: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        s.sync = *n;
    }
}
wayland_client::delegate_noop!(State: ignore wl_seat::WlSeat);
wayland_client::delegate_noop!(State: ignore em::ExtDataControlManagerV1);
wayland_client::delegate_noop!(State: ignore wm::ZwlrDataControlManagerV1);
macro_rules! device {
 ($ty:ty,$event:path,$offer:ty,$variant:ident) => {
  impl Dispatch<$ty,()> for State {
   fn event(s:&mut Self,_:&$ty,e:<$ty as Proxy>::Event,_:&(),_:&Connection,_:&QueueHandle<Self>) {
    use $event as E;
    match e {
     E::DataOffer{id}=>{s.offers.insert(id.id(),OfferInfo::default());},
     E::Selection{id}=>s.select(id.map(Offer::$variant)),
     E::PrimarySelection{id}=>s.ignore(id.map(Offer::$variant)),
     E::Finished=>s.error=Some("Clipboard manager disconnected".into()),
     _=>{}
    }
   }
   wayland_client::event_created_child!(State,$ty,[0=>($offer,())]);
  }
 }
}
device!(
    ed::ExtDataControlDeviceV1,
    ed::Event,
    eo::ExtDataControlOfferV1,
    Ext
);
device!(
    wd::ZwlrDataControlDeviceV1,
    wd::Event,
    wo::ZwlrDataControlOfferV1,
    Wlr
);
macro_rules! offer {
    ($ty:ty,$event:path) => {
        impl Dispatch<$ty, ()> for State {
            fn event(
                s: &mut Self,
                p: &$ty,
                e: <$ty as Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
                use $event as E;
                if let E::Offer { mime_type } = e {
                    s.mime(p.id(), mime_type);
                }
            }
        }
    };
}
offer!(eo::ExtDataControlOfferV1, eo::Event);
offer!(wo::ZwlrDataControlOfferV1, wo::Event);

struct Transfer {
    pipe: File,
    bytes: Arc<Bundle>,
    mime: String,
    offset: usize,
    deadline: Instant,
}
impl State {
    fn send(&mut self, source: ObjectId, mime: String, fd: std::os::fd::OwnedFd) {
        if self.owned.as_ref() != Some(&source)
            || self.transfers.len() >= 32
            || !self.contents.contains_key(&mime)
        {
            return;
        }
        let flags = unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETFL) };
        if flags < 0
            || unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0
        {
            return;
        }
        self.transfers.push(Transfer {
            pipe: File::from(fd),
            bytes: self.contents.clone(),
            mime,
            offset: 0,
            deadline: Instant::now() + Duration::from_secs(3),
        });
    }
    fn write_pending(&mut self) {
        self.transfers.retain_mut(|t| {
            if Instant::now() >= t.deadline {
                return false;
            }
            let data = &t.bytes[&t.mime];
            // One bounded write per transfer keeps cancellation and ownership events responsive.
            let end = (t.offset + 65536).min(data.len());
            match t.pipe.write(&data[t.offset..end]) {
                Ok(0) => false,
                Ok(n) => {
                    t.offset += n;
                    t.offset < data.len()
                }
                Err(e) => matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                ),
            }
        });
    }
}
macro_rules! source {
    ($ty:ty,$event:path) => {
        impl Dispatch<$ty, ()> for State {
            fn event(
                s: &mut Self,
                p: &$ty,
                e: <$ty as Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
                use $event as E;
                match e {
                    E::Send { mime_type, fd } => s.send(p.id(), mime_type, fd),
                    E::Cancelled => {
                        if s.owned.as_ref() == Some(&p.id()) {
                            s.owned = None;
                            s.contents = Arc::default();
                        }
                        p.destroy();
                    }
                    _ => {}
                }
            }
        }
    };
}
source!(es::ExtDataControlSourceV1, es::Event);
source!(ws::ZwlrDataControlSourceV1, ws::Event);
enum Device {
    Ext(em::ExtDataControlManagerV1, ed::ExtDataControlDeviceV1),
    Wlr(wm::ZwlrDataControlManagerV1, wd::ZwlrDataControlDeviceV1),
}
pub struct Clipboard {
    connection: Connection,
    queue: EventQueue<State>,
    state: State,
    sequence: u32,
    cancel: Arc<AtomicBool>,
    protocol: &'static str,
    device: Option<Device>,
    captured_generation: u64,
}
impl Clipboard {
    pub fn connect(cancel: Arc<AtomicBool>) -> Result<Self> {
        Self::connect_protocol(cancel, true)
    }
    pub fn connect_protocol(cancel: Arc<AtomicBool>, prefer_ext: bool) -> Result<Self> {
        ensure!(
            std::env::var_os("WAYLAND_SOCKET").is_none(),
            "Inherited Wayland FDs are not supported for clipboard capture"
        );
        let display = std::env::var_os("WAYLAND_DISPLAY").context("Wayland display unavailable")?;
        let display = PathBuf::from(display);
        let path = if display.is_absolute() {
            display
        } else {
            PathBuf::from(
                std::env::var_os("XDG_RUNTIME_DIR").context("Wayland runtime unavailable")?,
            )
            .join(display)
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let socket = runtime
            .block_on(async {
                tokio::time::timeout(
                    Duration::from_millis(500),
                    tokio::net::UnixStream::connect(path),
                )
                .await
            })??
            .into_std()?;
        let connection = Connection::from_socket(socket)?;
        let queue = connection.new_event_queue();
        let q = queue.handle();
        let registry = connection.display().get_registry(&q, ());
        let mut this = Self {
            connection,
            queue,
            state: State::default(),
            sequence: 0,
            cancel,
            protocol: "pending",
            device: None,
            captured_generation: 0,
        };
        let deadline = Instant::now() + Duration::from_secs(2);
        this.sync(deadline)?;
        let seats: Vec<_> = this
            .state
            .globals
            .iter()
            .filter(|(_, i, _)| i == "wl_seat")
            .collect();
        ensure!(
            seats.len() == 1,
            "Clipboard capture requires one unambiguous seat"
        );
        let seat: wl_seat::WlSeat = registry.bind(seats[0].0, seats[0].2.min(4), &q, ());
        if let Some((id, _, _)) = this
            .state
            .globals
            .iter()
            .find(|(_, i, _)| prefer_ext && i == "ext_data_control_manager_v1")
        {
            this.protocol = "ext_data_control_manager_v1";
            let manager: em::ExtDataControlManagerV1 = registry.bind(*id, 1, &q, ());
            let device = manager.get_data_device(&seat, &q, ());
            this.device = Some(Device::Ext(manager, device));
        } else if let Some((id, _, _)) = this
            .state
            .globals
            .iter()
            .find(|(_, i, _)| i == "zwlr_data_control_manager_v1")
        {
            this.protocol = "zwlr_data_control_manager_v1";
            let manager: wm::ZwlrDataControlManagerV1 = registry.bind(*id, 1, &q, ());
            let device = manager.get_data_device(&seat, &q, ());
            this.device = Some(Device::Wlr(manager, device));
        } else {
            bail!("Desktop does not provide clipboard data control");
        }
        this.sync(deadline)?;
        ensure!(
            this.state.seen,
            "Desktop did not report its clipboard selection"
        );
        Ok(this)
    }
    fn sync(&mut self, deadline: Instant) -> Result<()> {
        self.sequence += 1;
        self.connection
            .display()
            .sync(&self.queue.handle(), self.sequence);
        while self.state.sync < self.sequence {
            self.pump(deadline, None)?;
        }
        Ok(())
    }
    fn pump(&mut self, deadline: Instant, pipe: Option<RawFd>) -> Result<()> {
        ensure!(
            !self.cancel.load(Ordering::Acquire),
            "Clipboard capture cancelled"
        );
        ensure!(Instant::now() < deadline, "Clipboard capture timed out");
        self.queue.dispatch_pending(&mut self.state)?;
        if let Some(error) = &self.state.error {
            bail!("{error}");
        }
        self.state.write_pending();
        self.connection.flush()?;
        if let Some(guard) = self.queue.prepare_read() {
            let mut fds = vec![
                libc::pollfd {
                    fd: self.connection.as_fd().as_raw_fd(),
                    events: libc::POLLIN,
                    revents: 0,
                },
                libc::pollfd {
                    fd: pipe.unwrap_or(-1),
                    events: libc::POLLIN,
                    revents: 0,
                },
            ];
            fds.extend(self.state.transfers.iter().map(|t| libc::pollfd {
                fd: t.pipe.as_raw_fd(),
                events: libc::POLLOUT,
                revents: 0,
            }));
            let milliseconds = deadline
                .saturating_duration_since(Instant::now())
                .as_millis()
                .min(10) as i32;
            let result =
                unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, milliseconds) };
            if result < 0 {
                let error = io::Error::last_os_error();
                if error.kind() != io::ErrorKind::Interrupted {
                    return Err(error.into());
                }
            } else if fds[0].revents != 0 {
                guard.read()?;
            }
        }
        self.queue.dispatch_pending(&mut self.state)?;
        if let Some(error) = &self.state.error {
            bail!("{error}");
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn supports_wlr(&self) -> bool {
        self.state
            .globals
            .iter()
            .any(|(_, interface, _)| interface == "zwlr_data_control_manager_v1")
    }
    #[cfg(test)]
    pub fn protocol(&self) -> &'static str {
        self.protocol
    }
    pub fn poll(&mut self) -> Result<()> {
        self.pump(Instant::now() + Duration::from_millis(20), None)
    }
    pub fn owns(&mut self) -> Result<bool> {
        self.sync(Instant::now() + Duration::from_millis(250))?;
        Ok(self.state.owned.is_some())
    }
    #[cfg(test)]
    pub fn publish(&mut self, bundle: BTreeMap<String, Vec<u8>>, captured: bool) -> Result<()> {
        self.publish_protected(
            bundle
                .into_iter()
                .map(|(mime, bytes)| (mime, Zeroizing::new(bytes)))
                .collect(),
            captured,
        )
    }
    pub fn publish_protected(&mut self, bundle: Bundle, captured: bool) -> Result<()> {
        self.sync(Instant::now() + Duration::from_millis(250))?;
        if captured {
            ensure!(
                self.state.generation == self.captured_generation,
                "Clipboard changed after capture"
            );
        } else {
            ensure!(self.state.owned.is_some(), "Clipboard ownership was lost");
        }
        let empty = bundle.is_empty();
        self.write(bundle)?;
        self.sync(Instant::now() + Duration::from_millis(250))?;
        // Empty selection has no producer. A clipboard manager may immediately adopt it.
        ensure!(
            empty || self.state.owned.is_some(),
            "Clipboard ownership was lost"
        );
        Ok(())
    }
    fn write(&mut self, bundle: Bundle) -> Result<()> {
        ensure!(
            !self.cancel.load(Ordering::Acquire),
            "Clipboard write cancelled"
        );
        self.state.contents = Arc::new(bundle);
        let q = self.queue.handle();
        match self
            .device
            .as_ref()
            .context("Clipboard device unavailable")?
        {
            Device::Ext(manager, device) => {
                if self.state.contents.is_empty() {
                    device.set_selection(None);
                    self.state.owned = None;
                } else {
                    let source = manager.create_data_source(&q, ());
                    for mime in self.state.contents.keys() {
                        source.offer(mime.clone());
                    }
                    self.state.owned = Some(source.id());
                    device.set_selection(Some(&source));
                }
            }
            Device::Wlr(manager, device) => {
                if self.state.contents.is_empty() {
                    device.set_selection(None);
                    self.state.owned = None;
                } else {
                    let source = manager.create_data_source(&q, ());
                    for mime in self.state.contents.keys() {
                        source.offer(mime.clone());
                    }
                    self.state.owned = Some(source.id());
                    device.set_selection(Some(&source));
                }
            }
        }
        Ok(())
    }
    #[cfg(test)]
    pub fn capture(&mut self) -> Result<BTreeMap<String, Vec<u8>>> {
        self.capture_with(|| {})
    }
    #[cfg(test)]
    pub fn capture_with(
        &mut self,
        after_format: impl FnMut(),
    ) -> Result<BTreeMap<String, Vec<u8>>> {
        Ok(self
            .capture_inner(after_format)?
            .into_iter()
            .map(|(mime, bytes)| (mime, bytes.to_vec()))
            .collect())
    }
    pub fn capture_protected(&mut self) -> Result<Bundle> {
        self.capture_inner(|| {})
    }
    fn capture_inner(&mut self, after_format: impl FnMut()) -> Result<Bundle> {
        let deadline = Instant::now() + Duration::from_secs(3);
        self.sync(deadline)?;
        let generation = self.state.generation;
        self.captured_generation = generation;
        let Some(offer) = self.state.selected.clone() else {
            return Ok(Bundle::new());
        };
        let info = self
            .state
            .offers
            .get(&offer.id())
            .context("Clipboard offer metadata missing")?;
        // The reader needs mutable access to the connection and event state.
        let info = info.clone();
        info.capture(|formats| {
            self.receive_formats(offer, generation, deadline, formats, after_format)
        })
    }
    fn receive_formats(
        &mut self,
        offer: Offer,
        generation: u64,
        deadline: Instant,
        formats: Vec<String>,
        mut after_format: impl FnMut(),
    ) -> Result<Bundle> {
        let mut bundle = Bundle::new();
        let mut total = 0;
        for mime in formats {
            let mut fds = [-1; 2];
            ensure!(
                unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } == 0,
                "Create clipboard receive pipe"
            );
            let mut reader = unsafe { File::from_raw_fd(fds[0]) };
            let writer = unsafe { File::from_raw_fd(fds[1]) };
            // Only our read end is nonblocking; the producer receives its normal pipe end.
            let flags = unsafe { libc::fcntl(writer.as_raw_fd(), libc::F_GETFL) };
            ensure!(
                flags >= 0
                    && unsafe {
                        libc::fcntl(writer.as_raw_fd(), libc::F_SETFL, flags & !libc::O_NONBLOCK)
                    } >= 0,
                "Configure clipboard pipe"
            );
            offer.receive(mime.clone(), writer.as_fd());
            self.connection.flush()?;
            drop(writer);
            let mut bytes = Zeroizing::new(Vec::new());
            let mut buffer = Zeroizing::new([0; 8192]);
            loop {
                ensure!(
                    !self.cancel.load(Ordering::Acquire),
                    "Clipboard capture cancelled"
                );
                ensure!(Instant::now() < deadline, "Clipboard capture timed out");
                match reader.read(&mut buffer[..]) {
                    Ok(0) => break,
                    Ok(count) => {
                        total += count;
                        ensure!(total <= MAX_BYTES, "Clipboard capture exceeds 16 MiB");
                        bytes.extend_from_slice(&buffer[..count]);
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => self
                        .pump(deadline, Some(reader.as_raw_fd()))
                        .with_context(|| format!("Read clipboard format {mime}"))?,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(e) => return Err(e.into()),
                }
                ensure!(
                    self.state.generation == generation,
                    "Clipboard changed while capturing"
                );
            }
            bundle.insert(mime, bytes);
            after_format();
            self.sync(deadline)?;
            ensure!(
                self.state.generation == generation,
                "Clipboard changed while capturing"
            );
        }
        Ok(bundle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_manager_hint_prevents_requests_for_all_wayland_formats() -> Result<()> {
        let mut offer = OfferInfo::default();
        for index in 0..=MAX_FORMATS {
            offer.advertise(format!("application/x-format-{index}"));
        }
        offer.advertise(PASSWORD_MANAGER_HINT.into());
        assert!(
            offer
                .capture(|_| panic!("confidential clipboard was read"))?
                .is_empty()
        );

        let mut public = OfferInfo::default();
        public.advertise("text/plain".into());
        public.capture(|formats| {
            assert_eq!(formats, ["text/plain"]);
            Ok(Bundle::new())
        })?;
        Ok(())
    }
}
