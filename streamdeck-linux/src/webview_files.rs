//! Native inspector file selections with Stream Deck's full-path input values.
use gtk::prelude::*;
use javascriptcore::ValueExt;
use std::rc::Rc;
use webkit2gtk::{FileChooserRequest, FileChooserRequestExt, WebView, WebViewExt};

mod drops;
mod popups;
pub use popups::create as create_popup;

#[cfg(test)]
mod drop_tests;
#[cfg(test)]
mod frame_tests;
#[cfg(test)]
mod popup_tests;
#[cfg(test)]
mod shadow_tests;

pub fn script(origin: &str) -> String {
    include_str!("webview_files.js")
        .replace("__ORIGIN__", &serde_json::to_string(origin).unwrap())
        .replace(
            "__CAPABILITY__",
            &serde_json::to_string(adapter_capability()).unwrap(),
        )
}

fn adapter_capability() -> &'static str {
    static CAPABILITY: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CAPABILITY.get_or_init(|| uuid::Uuid::new_v4().to_string())
}

const WORLD: &str = "deckforge-file-controls";

fn eligible_uri(uri: &str, origin: &str) -> bool {
    url::Url::parse(uri).is_ok_and(|url| {
        url[..url::Position::BeforePath] == *origin
            || (url.scheme() == "about" && url.path() == "blank" && url.query().is_none())
    })
}

/// The origin and DOM bridge are evaluated in an isolated WebKit world. Normal
/// page JavaScript cannot override that world's window.origin.
/// Check and dispatch happen in one evaluation, including every path completion.
fn adapter_call(origin: &str, method: &str, args: serde_json::Value) -> String {
    let origin = serde_json::to_string(origin).unwrap();
    let request = serde_json::to_string(&serde_json::json!({
        "capability":adapter_capability(),"method":method,"args":args
    }))
    .unwrap();
    format!(
        r#"(()=>{{
      const origin={origin}, request={request};
      const local=view=>{{
        try {{
          return view.location.protocol+'//'+view.location.host===origin ||
            (view.origin===origin && view.location.protocol==='about:');
        }} catch {{ return false; }}
      }};
      if (!local(window) || !document.documentElement) return null;
      if (request.method==='begin' || request.method==='complete') {{
        let frame=window;
        for (let depth=0;depth<16;depth++) {{
          let active=frame.document.activeElement;
          while (active?.shadowRoot?.activeElement) active=active.shadowRoot.activeElement;
          if (active?.tagName!=='IFRAME' && active?.tagName!=='FRAME') break;
          frame=active.contentWindow;
          if (!frame || !local(frame) || depth===15) return null;
        }}
      }}
      const box=document.createElement('span');
      box.hidden=true;
      box.setAttribute('request',JSON.stringify(request));
      document.documentElement.appendChild(box);
      try {{
        box.dispatchEvent(new Event('deckforge-file-request',{{bubbles:true}}));
        const value=box.getAttribute('response');
        return value===null?null:JSON.parse(value);
      }} finally {{
        box.removeAttribute('request');
        box.removeAttribute('response');
        box.remove();
      }}
    }})()"#
    )
}

fn evaluate_adapter(
    view: &WebView,
    origin: &str,
    method: &str,
    args: serde_json::Value,
    callback: impl FnOnce(Result<javascriptcore::Value, gtk::glib::Error>) + 'static,
) {
    let script = adapter_call(origin, method, args);
    view.evaluate_javascript(
        &script,
        Some(WORLD),
        None,
        None::<&webkit2gtk::gio::Cancellable>,
        callback,
    );
}

type Complete = Box<dyn FnOnce(Option<Vec<String>>)>;
type Picker = Rc<dyn Fn(&WebView, &FileChooserRequest, bool, Complete)>;

#[derive(serde::Deserialize)]
struct Selection {
    id: String,
    directory: bool,
    #[serde(default)]
    drop_id: Option<String>,
}

pub fn install(view: &WebView, origin: String) {
    install_picker(view, origin, Rc::new(pick));
}

fn install_picker(view: &WebView, origin: String, picker: Picker) {
    let dropped = drops::install(view, origin.clone());
    let fallback = Rc::new(std::cell::Cell::new(false));
    view.connect_run_file_chooser(move |view, request| {
        if fallback.get() {
            return false;
        }
        let uri = view.uri().map(|s| s.to_string()).unwrap_or_default();
        if !eligible_uri(&uri, &origin) {
            // Remote pages keep ordinary WebKit file-input behavior.
            return false;
        }
        let request = request.clone();
        let view = view.clone();
        let picker = picker.clone();
        let browser = view.clone();
        let dropped = dropped.clone();
        let fallback = fallback.clone();
        let scope = origin.clone();
        evaluate_adapter(
            &view,
            &origin,
            "begin",
            serde_json::json!([]),
            move |result| {
                let untracked = result
                    .as_ref()
                    .is_ok_and(|value| value.is_null() || value.is_undefined());
                let selection: Option<Selection> = result
                    .ok()
                    .and_then(|v| v.to_json(0))
                    .and_then(|json| serde_json::from_str(json.as_str()).ok());
                let Some(Selection {
                    id,
                    directory,
                    drop_id,
                }) = selection
                else {
                    if untracked
                        && browser.uri().as_deref() == Some(uri.as_str())
                        && browser.is_realized()
                    {
                        // The request can belong to an unrelated iframe or an
                        // untracked control. Preserve WebKit's own chooser and
                        // FileList behavior without exposing paths to this page.
                        fallback.set(true);
                        let handled = browser.emit_by_name::<bool>("run-file-chooser", &[&request]);
                        fallback.set(false);
                        if !handled {
                            request.cancel();
                        }
                    } else {
                        request.cancel();
                    }
                    return;
                };
                let target = browser.clone();
                let selected = request.clone();
                let drop_paths = drop_id.map(|id| dropped.take(&id, &uri));
                let complete: Complete = Box::new(move |paths| {
                    if target.uri().as_deref() != Some(uri.as_str()) {
                        selected.cancel();
                        return;
                    }
                    evaluate_adapter(
                        &target,
                        &scope,
                        "complete",
                        serde_json::json!([id, paths]),
                        move |result| {
                            if result.is_ok_and(|v| v.to_boolean())
                                && let Some(paths) = paths
                                && !paths.is_empty()
                            {
                                selected.select_files(
                                    &paths.iter().map(String::as_str).collect::<Vec<_>>(),
                                );
                            } else {
                                selected.cancel();
                            }
                        },
                    );
                });
                if let Some(paths) = drop_paths {
                    complete(paths);
                } else {
                    picker(&browser, &request, directory, complete);
                }
            },
        );
        true
    });
}

fn pick(view: &WebView, request: &FileChooserRequest, directory: bool, complete: Complete) {
    let parent = view
        .toplevel()
        .and_then(|widget| widget.downcast::<gtk::Window>().ok());
    let dialog = gtk::FileChooserNative::new(
        Some(if directory {
            "Choose a folder"
        } else {
            "Choose a file"
        }),
        parent.as_ref(),
        if directory {
            gtk::FileChooserAction::SelectFolder
        } else {
            gtk::FileChooserAction::Open
        },
        Some("Open"),
        Some("Cancel"),
    );
    dialog.set_modal(true);
    dialog.set_select_multiple(request.selects_multiple());
    if !directory && let Some(filter) = request.mime_types_filter() {
        dialog.add_filter(filter.clone());
        dialog.set_filter(&filter);
    }
    if let Some(path) = request.selected_files().first() {
        dialog.set_filename(path.as_str());
    }
    // Native dialogs are not widgets; retain the object until its response.
    let keep_alive = Rc::new(std::cell::RefCell::new(Some(dialog.clone())));
    let complete = Rc::new(std::cell::RefCell::new(Some(complete)));
    let parent_handler = parent.map(|parent| {
        let keep_alive = keep_alive.clone();
        let complete = complete.clone();
        let handler = parent.connect_destroy(move |_| {
            let callback = complete.borrow_mut().take();
            if let Some(callback) = callback {
                callback(None);
            }
            let dialog = keep_alive.borrow_mut().take();
            if let Some(dialog) = dialog {
                dialog.destroy();
            }
        });
        (parent.downgrade(), handler)
    });
    let parent_handler = std::cell::RefCell::new(parent_handler);
    dialog.connect_response(move |dialog, response| {
        let paths = (response == gtk::ResponseType::Accept)
            .then(|| {
                dialog
                    .filenames()
                    .iter()
                    .map(|p| p.to_str().map(str::to_owned))
                    .collect::<Option<Vec<_>>>()
            })
            .flatten();
        let callback = complete.borrow_mut().take();
        if let Some(complete) = callback {
            complete(paths);
        }
        if let Some((parent, handler)) = parent_handler.borrow_mut().take()
            && let Some(parent) = parent.upgrade()
        {
            parent.disconnect(handler);
        }
        dialog.destroy();
        keep_alive.borrow_mut().take();
    });
    dialog.show();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        cell::RefCell,
        fs,
        time::{Duration, Instant},
    };
    use wry::{WebViewBuilder, WebViewBuilderExtUnix};

    #[test]
    #[ignore = "opens an isolated native WebKit window; run explicitly with a desktop session"]
    fn native_file_controls_return_selected_paths_and_readable_files() {
        gtk::init().unwrap();
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("plugin");
        fs::create_dir(&root).unwrap();
        // Unchanged retained SDPI component; application code is never copied from it.
        let component = std::path::Path::new(
            "../evidence/official-samples/data-sources/com.elgato.product-viewer.sdPlugin/ui/sdpi-components.js",
        );
        let bytes = fs::read(component).expect("Retained SDPI component fixture required");
        use sha2::Digest;
        assert_eq!(
            format!("{:x}", sha2::Sha256::digest(&bytes)),
            "f6c0dfd2ed68e18084b9952842b86e3850cf837d674704700c2a0718e0a24f6b"
        );
        fs::write(root.join("sdpi-components.js"), bytes).unwrap();
        fs::write(root.join("frame.html"), "<input type='file' id='file'>").unwrap();
        let selected = temp.path().join("chosen æ 50% #.txt");
        fs::write(&selected, "selected file content").unwrap();
        let other = temp.path().join("second.txt");
        fs::write(&other, "second content").unwrap();
        let folder = temp.path().join("chosen folder æ 50% #");
        fs::create_dir_all(folder.join("nested")).unwrap();
        fs::write(folder.join("one.txt"), "folder content").unwrap();
        fs::write(folder.join("nested/two.txt"), "nested content").unwrap();
        let empty = temp.path().join("empty folder");
        fs::create_dir(&empty).unwrap();
        let script = r#"
<script src='sdpi-components.js'></script>
<form id='form'><input type='file' id='plain' accept='text/plain' multiple></form>
<form id='folders'><input type='file' id='folder' webkitdirectory multiple accept='image/png'></form>
<sdpi-file id='component'></sdpi-file>
<iframe id='local' src='frame.html'></iframe>
<script>
const pause=ms=>new Promise(resolve=>setTimeout(resolve,ms));
const until=async fn=>{for(let n=0;n<150;n++){const v=fn();if(v)return v;await pause(20)}throw Error('Native file fixture timed out')};
const click=input=>{window.requestChoice=()=>input.click();window.ipc.postMessage(JSON.stringify({choose:true}));};
const select=async input=>{const done=new Promise(resolve=>input.addEventListener('change',resolve,{once:true}));click(input);await done;};
window.runFileFixture=async()=>{
 const input=document.getElementById('plain');
 await select(input);
 const single={value:decodeURIComponent(input.value),count:input.files.length,text:await input.files[0].text(),second:await input.files[1].text()};
 const before=input.value;
 const cancelled=new Promise(resolve=>input.addEventListener('cancel',resolve,{once:true}));click(input);await cancelled;
 if(input.value!==before)throw Error('Cancel erased selection');
 document.getElementById('form').reset();await pause(0);
 if(input.value!==''||input.files.length)throw Error('Reset retained selection');
 const component=document.getElementById('component');
 const child=await until(()=>component.shadowRoot?.querySelector('input[type=file]'));
 await select(child);await pause(0);
 const result={single,componentValue:component.value,childValue:decodeURIComponent(child.value),childText:await child.files[0].text(),cancelPreserved:true,resetCleared:true};
 const transfer=new DataTransfer();transfer.items.add(new File(['synthetic'],'synthetic.txt'));child.files=transfer.files;
 if(decodeURIComponent(child.value)===result.childValue)throw Error('Programmatic file change reused selected path');
 child.value='';if(child.value!==''||child.files.length)throw Error('Clear retained selection');
 const framed=document.getElementById('local').contentDocument.getElementById('file');
 await select(framed);result.frameValue=decodeURIComponent(framed.value);
 const folder=document.getElementById('folder');
 await select(folder);
 result.directory={value:decodeURIComponent(folder.value),files:await Promise.all([...folder.files].map(async file=>({relative:file.webkitRelativePath,text:await file.text()})))};
 const folderBefore=folder.value;
 const folderCancel=new Promise(resolve=>folder.addEventListener('cancel',resolve,{once:true}));click(folder);await folderCancel;
 if(folder.value!==folderBefore||folder.files.length!==2)throw Error('Directory cancellation lost selection');
 await select(folder);result.emptyDirectory={value:decodeURIComponent(folder.value),count:folder.files.length};
 folder.type='text';folder.type='file';
 if(folder.value!==''||folder.files.length)throw Error('Changed input type reused an empty folder path');
 document.getElementById('folders').reset();await pause(0);
 if(folder.value!==''||folder.files.length)throw Error('Directory reset retained selection');
 const changed=new Promise(resolve=>folder.addEventListener('cancel',resolve,{once:true}));click(folder);await changed;
 if(folder.value!==''||folder.files.length||folder.webkitdirectory)throw Error('Changed input received a stale folder selection');
 result.changedDirectoryCancelled=true;
 if(typeof window.__deckforgeFileChooser.complete!=='undefined')throw Error('Native chooser completion exposed');
 const fake=document.createElement('span');
 fake.setAttribute('request',JSON.stringify({method:'complete',args:['stale-request',['unselected']]}));
 document.body.append(fake);fake.dispatchEvent(new Event('deckforge-file-request',{bubbles:true}));
 if(fake.hasAttribute('response'))throw Error('Unauthenticated chooser completion received a response');
 fake.remove();
 const remote=document.createElement('iframe');
 const remoteResult=new Promise(resolve=>window.addEventListener('message',event=>{if(event.source===remote.contentWindow)resolve(event.data)}));
 remote.src='data:text/html,'+encodeURIComponent('<script>parent.postMessage({adapter:typeof window.__deckforgeFileChooser},"*")<'+ '/script>');document.body.appendChild(remote);
 if((await remoteResult).adapter!=='undefined')throw Error('Adapter injected into unrelated frame');
 result.foreignFrameIsolated=true;
 window.ipc.postMessage(JSON.stringify(result));
};
</script>"#;
        let entry = root.join("index.html");
        fs::write(&entry, script).unwrap();
        let assets = crate::webview_assets::Assets::new(&root, &entry).unwrap();
        let url = assets.url().clone();
        let origin = url[..url::Position::BeforePath].to_owned();
        let result = Rc::new(RefCell::new(None));
        let response = result.clone();
        let choose = Rc::new(RefCell::new(false));
        let trigger = choose.clone();
        let loaded = Rc::new(RefCell::new(false));
        let ready = loaded.clone();
        let window = gtk::Window::new(gtk::WindowType::Toplevel);
        let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
        window.add(&container);
        let mut context = wry::WebContext::new(Some(temp.path().join("browser")));
        let browser = WebViewBuilder::new_with_web_context(&mut context)
            .with_custom_protocol(crate::webview_assets::SCHEME.into(), move |_, request| {
                assets.respond(request)
            })
            .with_initialization_script_for_main_only(super::script(&origin), false)
            .with_on_page_load_handler(move |event, _| {
                if matches!(event, wry::PageLoadEvent::Finished) {
                    *ready.borrow_mut() = true;
                }
            })
            .with_ipc_handler(move |request| {
                let value = serde_json::from_str::<serde_json::Value>(request.body()).unwrap();
                if value["choose"] == true {
                    *trigger.borrow_mut() = true;
                } else {
                    *response.borrow_mut() = Some(value);
                }
            })
            .build_gtk(&container)
            .unwrap();
        use wry::WebViewExtUnix;
        let choices = Rc::new(RefCell::new(std::collections::VecDeque::from([
            Some(vec![
                selected.to_str().unwrap().to_owned(),
                other.to_str().unwrap().to_owned(),
            ]),
            None,
            Some(vec![selected.to_str().unwrap().to_owned()]),
            Some(vec![selected.to_str().unwrap().to_owned()]),
            Some(vec![folder.to_str().unwrap().to_owned()]),
            None,
            Some(vec![empty.to_str().unwrap().to_owned()]),
            Some(vec![folder.to_str().unwrap().to_owned()]),
        ])));
        let queue = choices.clone();
        let native_folder_dialog = Rc::new(std::cell::Cell::new(false));
        let dialog_seen = native_folder_dialog.clone();
        install_picker(
            &browser.webview(),
            origin,
            Rc::new(move |view, request, directory, complete| {
                let remaining = queue.borrow().len();
                assert_eq!(directory, remaining <= 4);
                let paths = queue
                    .borrow_mut()
                    .pop_front()
                    .expect("Unexpected native chooser");
                if remaining == 8 {
                    assert!(request.selects_multiple());
                    assert!(request.mime_types().iter().any(|s| s == "text/plain"));
                }
                if remaining == 4 {
                    // Exercise the real production picker, selecting only the
                    // fixture folder through its owned GTK fallback dialog.
                    let path = std::path::PathBuf::from(&paths.as_ref().unwrap()[0]);
                    let seen = dialog_seen.clone();
                    let mut selected = false;
                    gtk::glib::timeout_add_local(Duration::from_millis(50), move || {
                        let dialog = gtk::Window::list_toplevels()
                            .into_iter()
                            .find_map(|widget| widget.downcast::<gtk::FileChooserDialog>().ok());
                        if let Some(dialog) = dialog {
                            assert_eq!(dialog.action(), gtk::FileChooserAction::SelectFolder);
                            assert!(dialog.selects_multiple());
                            assert!(
                                dialog.list_filters().is_empty(),
                                "File MIME filter applied to a folder chooser"
                            );
                            if !selected {
                                assert!(dialog.set_filename(&path));
                                selected = true;
                            } else if dialog.filename().as_ref() == Some(&path) {
                                seen.set(true);
                                dialog.response(gtk::ResponseType::Accept);
                                return gtk::glib::ControlFlow::Break;
                            }
                        }
                        gtk::glib::ControlFlow::Continue
                    });
                    pick(view, request, directory, complete);
                } else if remaining == 1 {
                    view.evaluate_javascript(
                        "document.getElementById('folder').webkitdirectory=false",
                        None,
                        None,
                        None::<&webkit2gtk::gio::Cancellable>,
                        move |_| complete(paths),
                    );
                } else {
                    complete(paths);
                }
            }),
        );
        window.show_all();
        browser.load_url(url.as_str()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut started = false;
        while result.borrow().is_none() && Instant::now() < deadline {
            if *choose.borrow() {
                *choose.borrow_mut() = false;
                browser.evaluate_script("requestChoice()").unwrap();
            }
            if *loaded.borrow() && !started {
                started = true;
                browser.evaluate_script("runFileFixture().catch(error=>window.ipc.postMessage(JSON.stringify({error:String(error)})))").unwrap();
            }
            while gtk::events_pending() {
                gtk::main_iteration_do(false);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        window.close();
        let value = result.borrow().clone().unwrap_or_else(|| {
            panic!(
                "Native file control did not complete: loaded={started}, remaining={}",
                choices.borrow().len()
            )
        });
        assert!(value.get("error").is_none(), "{value}");
        assert_eq!(value["single"]["value"], selected.to_str().unwrap());
        assert_eq!(value["single"]["count"], 2);
        assert_eq!(value["single"]["text"], "selected file content");
        assert_eq!(value["single"]["second"], "second content");
        assert_eq!(value["componentValue"], selected.to_str().unwrap());
        assert_eq!(value["childValue"], selected.to_str().unwrap());
        assert_eq!(value["childText"], "selected file content");
        assert_eq!(value["frameValue"], selected.to_str().unwrap());
        assert_eq!(value["foreignFrameIsolated"], true);
        assert_eq!(value["directory"]["value"], folder.to_str().unwrap());
        let actual: std::collections::BTreeMap<_, _> = value["directory"]["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                (
                    entry["relative"].as_str().unwrap(),
                    entry["text"].as_str().unwrap(),
                )
            })
            .collect();
        let directory_name = folder.file_name().unwrap().to_str().unwrap();
        assert_eq!(
            actual.get(format!("{directory_name}/one.txt").as_str()),
            Some(&"folder content")
        );
        assert_eq!(
            actual.get(format!("{directory_name}/nested/two.txt").as_str()),
            Some(&"nested content")
        );
        assert_eq!(actual.len(), 2);
        assert_eq!(value["emptyDirectory"]["value"], empty.to_str().unwrap());
        assert_eq!(value["emptyDirectory"]["count"], 0);
        assert_eq!(value["changedDirectoryCancelled"], true);
        assert!(native_folder_dialog.get());
        assert!(choices.borrow().is_empty());
    }
}
