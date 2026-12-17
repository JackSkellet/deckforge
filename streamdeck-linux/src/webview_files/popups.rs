//! Related plugin windows with independent ownership and scoped file controls.
use super::*;
use webkit2gtk::{
    InputMethodContextExt, NavigationPolicyDecision, NavigationPolicyDecisionExt,
    PermissionRequestExt, PolicyDecisionExt, PolicyDecisionType, URIRequestExt,
    UserContentInjectedFrames, UserContentManager, UserContentManagerExt, UserScript,
    UserScriptInjectionTime, WindowPropertiesExt,
};

const MAX_POPUPS: usize = 8;
thread_local! {
    static OPEN_POPUPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

struct PopupSlot;
impl PopupSlot {
    fn acquire() -> Option<Self> {
        OPEN_POPUPS.with(|count| {
            if count.get() == MAX_POPUPS {
                return None;
            }
            count.set(count.get() + 1);
            Some(Self)
        })
    }
}
impl Drop for PopupSlot {
    fn drop(&mut self) {
        OPEN_POPUPS.with(|count| count.set(count.get() - 1));
    }
}

pub fn create(opener: &WebView, origin: String) -> Option<WebView> {
    create_with_picker(opener, origin, Rc::new(pick))
}

pub(super) fn create_with_picker(
    opener: &WebView,
    origin: String,
    picker: Picker,
) -> Option<WebView> {
    let parent = opener.toplevel()?.downcast::<gtk::Window>().ok()?;
    let slot = PopupSlot::acquire()?;
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    let slot = std::cell::RefCell::new(Some(slot));
    window.connect_destroy(move |_| {
        slot.borrow_mut().take();
    });
    window.set_title("Deckforge · Plugin window");
    window.set_default_size(600, 760);
    window.set_transient_for(Some(&parent));
    window.set_destroy_with_parent(true);

    let manager = UserContentManager::new();
    manager.add_script(&UserScript::new(
        &super::script(&origin),
        UserContentInjectedFrames::AllFrames,
        UserScriptInjectionTime::Start,
        &[],
        &[],
    ));
    let mut builder = WebView::builder()
        .related_view(opener)
        .user_content_manager(&manager);
    if let Some(settings) = webkit2gtk::WebViewExt::settings(opener) {
        builder = builder.settings(&settings);
    }
    if let Some(policies) = opener.website_policies() {
        builder = builder.website_policies(&policies);
    }
    let view = builder.build();
    // Preserve Wry's input-method behavior in these directly owned related views.
    if let Some(context) = view.input_method_context() {
        context.set_enable_preedit(false);
    }
    window.add(&view);
    install_picker(&view, origin.clone(), picker.clone());
    let scope = origin.clone();
    view.connect_permission_request(|_, request| {
        request.deny();
        true
    });
    view.connect_decide_policy(move |_, decision, kind| {
        if kind != PolicyDecisionType::NavigationAction {
            return false;
        }
        let Some(navigation) = decision.downcast_ref::<NavigationPolicyDecision>() else {
            return false;
        };
        if navigation
            .navigation_action()
            .and_then(|action| action.request())
            .and_then(|request| request.uri())
            .is_some_and(|uri| crate::webview::navigation_allowed(&uri, &scope))
        {
            return false;
        }
        decision.ignore();
        true
    });
    view.connect_create(move |opener, action| {
        if action
            .request()
            .and_then(|request| request.uri())
            .is_some_and(|uri| {
                !uri.is_empty() && !crate::webview::navigation_allowed(&uri, &origin)
            })
        {
            return None;
        }
        create_with_picker(opener, origin.clone(), picker.clone()).map(|view| view.upcast())
    });
    // GTK owns each top-level until destruction. Weak signal references avoid a
    // window/view cycle, and closing one sibling cannot drop another's webview.
    let weak = window.downgrade();
    view.connect_ready_to_show(move |view| {
        if let Some(window) = weak.upgrade() {
            if let Some(properties) = view.window_properties() {
                let rect = properties.geometry();
                window.set_default_size(
                    if rect.width() > 0 { rect.width() } else { 600 },
                    if rect.height() > 0 {
                        rect.height()
                    } else {
                        760
                    },
                );
            }
            window.show_all();
        }
    });
    let weak = window.downgrade();
    view.connect_title_notify(move |view| {
        if let Some(window) = weak.upgrade() {
            window.set_title(&format!(
                "Deckforge · {}",
                view.title().as_deref().unwrap_or("Plugin window")
            ));
        }
    });
    let weak = window.downgrade();
    view.connect_close(move |_| {
        if let Some(window) = weak.upgrade() {
            // WebKit has already accepted the scripted close. A synthetic GTK
            // delete event can be blocked by this popup's modal file chooser.
            // SAFETY: this is our owned GTK window on its main thread; destroying
            // it also cancels its chooser and releases its related child views.
            unsafe {
                window.destroy();
            }
        }
    });
    Some(view)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_budget_releases_slots() {
        let mut slots: Vec<_> = (0..MAX_POPUPS)
            .map(|_| PopupSlot::acquire().unwrap())
            .collect();
        assert!(PopupSlot::acquire().is_none());
        slots.pop();
        assert!(PopupSlot::acquire().is_some());
    }
}
