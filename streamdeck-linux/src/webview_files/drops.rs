//! Associate native URI-list drops with an authorized local target before WebKit
//! handles the drop. WebKit owns file access; custom widgets can receive an adapter replay.
use super::*;
use gtk::gdk;
use std::cell::{Cell, RefCell};

struct Authorization {
    id: String,
    uri: String,
    paths: Vec<String>,
    expires: std::time::Instant,
}
#[derive(Clone, Default)]
pub(super) struct ChooserDrop(Rc<RefCell<Option<Authorization>>>);
impl ChooserDrop {
    pub(super) fn take(&self, id: &str, uri: &str) -> Option<Vec<String>> {
        let mut value = self.0.borrow_mut();
        if value
            .as_ref()
            .is_some_and(|a| a.id == id && a.uri == uri && a.expires > std::time::Instant::now())
        {
            value.take().map(|a| a.paths)
        } else {
            None
        }
    }
    fn set(&self, id: String, uri: String, paths: Vec<String>) {
        *self.0.borrow_mut() = Some(Authorization {
            id: id.clone(),
            uri,
            paths,
            expires: std::time::Instant::now() + std::time::Duration::from_secs(5),
        });
        let value = self.0.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_secs(5), move || {
            let matches = value.borrow().as_ref().is_some_and(|a| a.id == id);
            if matches {
                value.borrow_mut().take();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chooser_drop_is_document_bound_expiring_and_single_use() {
        let token = ChooserDrop(Rc::new(RefCell::new(Some(Authorization {
            id: "one".into(),
            uri: "deckforge-plugin://fixture/index.html".into(),
            paths: vec!["/fixture/chosen.txt".into()],
            expires: std::time::Instant::now() + std::time::Duration::from_secs(10),
        }))));
        assert!(
            token
                .take("other", "deckforge-plugin://fixture/index.html")
                .is_none()
        );
        assert!(token.take("one", "https://unrelated.invalid/").is_none());
        assert_eq!(
            token
                .take("one", "deckforge-plugin://fixture/index.html")
                .unwrap(),
            vec!["/fixture/chosen.txt"]
        );
        assert!(
            token
                .take("one", "deckforge-plugin://fixture/index.html")
                .is_none()
        );
        *token.0.borrow_mut() = Some(Authorization {
            id: "expired".into(),
            uri: "same".into(),
            paths: vec!["/fixture/old.txt".into()],
            expires: std::time::Instant::now(),
        });
        assert!(token.take("expired", "same").is_none());
    }
}

#[derive(Default)]
struct State {
    files: Option<(gdk::DragContext, Vec<String>)>,
    pending: Option<gdk::DragContext>,
    replay: bool,
}

struct Drop {
    view: WebView,
    context: gdk::DragContext,
    position: (i32, i32),
    time: u32,
    uri: String,
    state: Rc<RefCell<State>>,
    done: Cell<bool>,
}
impl Drop {
    fn current(&self) -> bool {
        !self.done.get()
            && self.view.uri().as_deref() == Some(&self.uri)
            && self.view.is_realized()
            && self.state.borrow().pending.as_ref() == Some(&self.context)
    }
    fn finish(&self) {
        let current = self.current();
        if self.done.replace(true) {
            return;
        }
        if current {
            self.state.borrow_mut().replay = true;
            self.view.emit_by_name::<bool>(
                "drag-drop",
                &[
                    &self.context,
                    &self.position.0,
                    &self.position.1,
                    &self.time,
                ],
            );
            self.state.borrow_mut().replay = false;
        } else {
            self.context.drag_finish(false, false, self.time);
        }
        let mut state = self.state.borrow_mut();
        if state.pending.as_ref() == Some(&self.context) {
            state.pending = None;
        }
        if state
            .files
            .as_ref()
            .is_some_and(|(context, _)| context == &self.context)
        {
            state.files = None;
        }
    }
}

fn private(view: &WebView, origin: &str) -> bool {
    view.uri().is_some_and(|uri| eligible_uri(&uri, origin))
}

pub(super) fn install(view: &WebView, origin: String) -> ChooserDrop {
    let authorization = ChooserDrop::default();
    let authorize = authorization.clone();
    let state = Rc::new(RefCell::new(State::default()));
    let cache = state.clone();
    let scope = origin.clone();
    view.connect_drag_data_received(move |view, context, _, _, data, _, _| {
        if !private(view, &scope)
            || data.target() != gdk::Atom::intern("text/uri-list")
            || context.drag_get_source_widget().as_ref() == Some(view.upcast_ref::<gtk::Widget>())
        {
            return;
        }
        cache.borrow_mut().files = None;
        if data.length() < 0 || data.length() > 2 * 1024 * 1024 {
            return;
        }
        let uris = data.uris();
        if uris.is_empty() || uris.len() > 256 {
            return;
        }
        let paths: Option<Vec<String>> = uris
            .iter()
            .map(|uri| {
                let path = url::Url::parse(uri).ok()?.to_file_path().ok()?;
                let path = path.to_str()?;
                (path.len() <= 8192).then(|| path.to_owned())
            })
            .collect();
        if let Some(paths) = paths {
            cache.borrow_mut().files = Some((context.clone(), paths));
        }
    });
    let leave = state.clone();
    view.connect_drag_leave(move |view, context, time| {
        if leave.borrow().replay
            || leave
                .borrow()
                .files
                .as_ref()
                .is_none_or(|(c, _)| c != context)
        {
            return;
        }
        // WebKit schedules a zero-delay exit on leave, which GTK sends before
        // drop. Keep that exit from racing the asynchronous input authorization.
        view.stop_signal_emission_by_name("drag-leave");
        let state = leave.clone();
        let view = view.clone();
        let context = context.clone();
        gtk::glib::idle_add_local_once(move || {
            let mut borrowed = state.borrow_mut();
            if borrowed.pending.as_ref() == Some(&context) {
                return;
            }
            borrowed.replay = true;
            drop(borrowed);
            view.emit_by_name::<()>("drag-leave", &[&context, &time]);
            let mut borrowed = state.borrow_mut();
            borrowed.replay = false;
            if borrowed.files.as_ref().is_some_and(|(c, _)| c == &context) {
                borrowed.files = None;
            }
        });
    });
    view.connect_drag_drop(move |view, context, x, y, time| {
        if state.borrow().replay || !private(view, &origin) {
            return false;
        }
        let paths = state
            .borrow()
            .files
            .as_ref()
            .filter(|(c, _)| c == context)
            .map(|(_, p)| p.clone());
        let Some(paths) = paths else {
            return false;
        };
        state.borrow_mut().pending = Some(context.clone());
        let drop = Rc::new(Drop {
            view: view.clone(),
            context: context.clone(),
            position: (x, y),
            time,
            uri: view.uri().unwrap().to_string(),
            state: state.clone(),
            done: Cell::new(false),
        });
        let timeout = drop.clone();
        gtk::glib::timeout_add_local_once(std::time::Duration::from_secs(2), move || {
            timeout.finish()
        });
        let zoom = view.zoom_level();
        let scope = origin.clone();
        let authorize = authorize.clone();
        evaluate_adapter(
            view,
            &origin,
            "beginDrop",
            serde_json::json!([f64::from(x) / zoom, f64::from(y) / zoom]),
            move |result| {
                if !drop.current() {
                    drop.finish();
                    return;
                }
                let id = result
                    .ok()
                    .filter(|v| v.is_string())
                    .map(|v| v.to_str().to_string());
                let Some(id) = id else {
                    drop.finish();
                    return;
                };
                let next = drop.clone();
                let authorization = authorize.clone();
                let authorized_paths = paths.clone();
                let token = id.clone();
                evaluate_adapter(
                    &drop.view,
                    &scope,
                    "completeDrop",
                    serde_json::json!([id, paths]),
                    move |result| {
                        if next.current() && result.is_ok_and(|value| value.to_boolean()) {
                            authorization.set(token, next.uri.clone(), authorized_paths);
                        }
                        next.finish();
                    },
                );
            },
        );
        true
    });
    authorization
}
