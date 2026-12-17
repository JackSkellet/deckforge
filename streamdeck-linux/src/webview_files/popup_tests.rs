use super::*;
use std::{
    cell::RefCell,
    collections::VecDeque,
    fs,
    process::{Child, Command},
    time::{Duration, Instant},
};
use wry::{WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

fn probe_foreign_blank(view: &WebView, origin: &str, done: Rc<std::cell::Cell<Option<bool>>>) {
    let expected = serde_json::to_string(origin).unwrap();
    let spoof = format!(
        "window.originalOrigin=window.origin;Object.defineProperty(window,'origin',{{value:{expected},configurable:true}});window.pathProbeCalled=false;window.__deckforgeFileChooser={{complete(){{window.pathProbeCalled=true;return true;}}}};window.addEventListener('deckforge-file-request',e=>{{window.pathProbeCalled=true;e.target.setAttribute('response','true')}},true);JSON.stringify([window.originalOrigin,window.origin])"
    );
    let scoped = adapter_call(
        origin,
        "complete",
        serde_json::json!(["foreign-forged", ["/must-not-expose.txt"]]),
    );
    let check = format!(
        "window.origin==={expected}&&window.originalOrigin!=={expected}&&window.pathProbeCalled===false"
    );
    let browser = view.clone();
    view.evaluate_javascript(
        &spoof,
        None,
        None,
        None::<&webkit2gtk::gio::Cancellable>,
        move |result| {
            eprintln!(
                "Foreign spoof setup: {:?}",
                result.as_ref().map(|v| v.to_json(0))
            );
            if result.is_err() {
                done.set(Some(false));
                return;
            }
            let next = browser.clone();
            browser.evaluate_javascript(
                &scoped,
                Some(WORLD),
                None,
                None::<&webkit2gtk::gio::Cancellable>,
                move |result| {
                    eprintln!(
                        "Foreign isolated dispatch: {:?}",
                        result.as_ref().map(|v| v.to_json(0))
                    );
                    if !result.is_ok_and(|v| v.is_null()) {
                        done.set(Some(false));
                        return;
                    }
                    next.evaluate_javascript(
                        &check,
                        None,
                        None,
                        None::<&webkit2gtk::gio::Cancellable>,
                        move |result| done.set(Some(result.is_ok_and(|v| v.to_boolean()))),
                    );
                },
            );
        },
    );
}

#[test]
#[ignore = "opens isolated native plugin popup windows; run with private Xvfb"]
fn native_popup_file_controls_and_window_lifetimes() {
    run_popup_fixture("named");
}
#[test]
#[ignore = "inline about:blank popup controls on private Xvfb"]
fn native_inline_popup_file_controls_and_window_lifetimes() {
    run_popup_fixture("write");
}
#[test]
#[ignore = "DOM-created about:blank popup controls on private Xvfb"]
fn native_dom_popup_file_controls_and_window_lifetimes() {
    run_popup_fixture("dom");
}
fn run_popup_fixture(mode: &str) {
    if mode == "write" {
        assert!(
            std::env::var("DISPLAY").is_ok()
                && std::env::var("DISPLAY").ok()
                    == std::env::var("DECKFORGE_TEST_XVFB_DISPLAY").ok()
        );
    }
    gtk::init().unwrap();
    let temp = tempfile::tempdir().unwrap();
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let foreign_origin = format!("http://{}", listener.local_addr().unwrap());
    listener.set_nonblocking(true).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let server = std::thread::spawn(move || {
        let body = r#"<script>opener.postMessage({foreignPopup:true,adapter:typeof window.__deckforgeFileChooser},'*')</script>"#;
        while !stopped.load(Ordering::Relaxed) {
            if let Ok((mut stream, _)) = listener.accept() {
                stream
                    .set_read_timeout(Some(Duration::from_millis(500)))
                    .unwrap();
                let _ = stream.read(&mut [0; 4096]);
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            } else {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    });
    let root = temp.path().join("plugin");
    fs::create_dir(&root).unwrap();
    let file = temp.path().join("popup æ %.txt");
    fs::write(&file, "popup content").unwrap();
    let folder = temp.path().join("popup folder");
    fs::create_dir_all(folder.join("nested")).unwrap();
    fs::write(folder.join("nested/item.txt"), "popup directory content").unwrap();
    fs::write(
        root.join("popup.html"),
        r#"<input type="file" id="file"><input type="file" id="folder" webkitdirectory>
        <script>addEventListener('load',()=>opener.postMessage({ready:true},'*'))</script>"#,
    )
    .unwrap();
    let script = r#"<script>
const mode=__MODE__;const pause=ms=>new Promise(r=>setTimeout(r,ms));
const until=async(f,label)=>{for(let i=0;i<250;i++){const v=f();if(v)return v;await pause(20)}throw Error('Timeout '+label)};
const invoke=fn=>{window.requestChoice=fn;window.ipc.postMessage(JSON.stringify({invoke:true}));};
const open=async(parent,name)=>{
 let popup;const ready=new Promise(resolve=>parent.addEventListener('message',function message(e){if(e.source===popup&&e.data.ready){parent.removeEventListener('message',message);resolve()}}));
 invoke(()=>{popup=parent.open(mode==='named'?'popup.html':'',name);if(mode==='write'&&popup){popup.document.write('<input type="file" id="file"><input type="file" id="folder" webkitdirectory><script>addEventListener("load",()=>opener.postMessage({ready:true},"*"))<\/script>');popup.document.close();}else if(mode==='dom'&&popup){popup.document.body.innerHTML='<input type="file" id="file"><input type="file" id="folder" webkitdirectory>';}});await until(()=>popup!==undefined,'popup creation');
 if(!popup)throw Error('Fixture popup was blocked');if(mode==='dom')return popup;
 await Promise.race([ready,pause(5000).then(()=>{throw Error('Popup did not load '+name)})]);return popup;
};
let pointerUsed=false;const select=async input=>{const changed=new Promise(r=>input.addEventListener('change',r,{once:true}));if(mode==='write'&&!pointerUsed){pointerUsed=true;const r=input.getBoundingClientRect();window.ipc.postMessage(JSON.stringify({popupClick:true,x:r.left+20,y:r.top+8}));}else invoke(()=>input.click());await changed;};
window.runPopupFixture=async()=>{
 const first=await open(window,'first');
 if(typeof first.__deckforgeFileChooser!=='object')throw Error('Popup has no file chooser adapter: '+JSON.stringify({href:first.location.href,origin:first.origin,opener:first.opener===window}));
 if(first.opener!==window)throw Error('Popup lost window.opener');
 await select(first.document.getElementById('file'));
 const selected=first.document.getElementById('file');
 if(decodeURIComponent(selected.value)!==__FILE__)throw Error('Popup file chooser did not expose the selected path');
 const report={file:decodeURIComponent(selected.value),text:await selected.files[0].text()};
 const second=await open(window,'second');
 if(first.closed||selected.files.length!==1)throw Error('Opening sibling destroyed first popup');
 await select(second.document.getElementById('folder'));
 const directory=second.document.getElementById('folder');
 report.folder={path:decodeURIComponent(directory.value),relative:directory.files[0].webkitRelativePath,text:await directory.files[0].text()};
 const child=await open(second,'nested');
 if(child.opener!==second)throw Error('Nested popup lost its opener');
 await select(child.document.getElementById('file'));
 report.nestedFile=decodeURIComponent(child.document.getElementById('file').value);
 if(mode==='dom'){
  const blank=first.document.createElement('iframe');first.document.body.append(blank);blank.contentDocument.body.innerHTML='<input type="file" id="file">';const blankInput=blank.contentDocument.getElementById('file');await select(blankInput);report.blankFrame=decodeURIComponent(blankInput.value);
  const srcdoc=first.document.createElement('iframe');const loaded=new Promise(r=>srcdoc.onload=r);srcdoc.srcdoc='<input type="file" id="file">';first.document.body.append(srcdoc);await loaded;const srcInput=srcdoc.contentDocument.getElementById('file');await select(srcInput);report.srcdocFrame=decodeURIComponent(srcInput.value);
  const rewritten=await open(window,'self-written'),oldInput=rewritten.document.getElementById('file');rewritten.eval('setTimeout(()=>{document.open();document.write(\'<input type="file" id="file">\');document.close()},0)');await until(()=>rewritten.document.getElementById('file')&&rewritten.document.getElementById('file')!==oldInput,'blank document replacement');if(rewritten.location.href!=='about:blank')throw Error('Rewritten popup lost blank URL');await select(rewritten.document.getElementById('file'));report.rewrittenBlank=decodeURIComponent(rewritten.document.getElementById('file').value);rewritten.close();await until(()=>rewritten.closed,'rewritten blank popup closure');
 }

 const previous=selected.value;const cancelled=new Promise(r=>selected.addEventListener('cancel',r,{once:true}));invoke(()=>selected.click());await cancelled;
 if(selected.value!==previous)throw Error('Popup cancel erased selection');
 second.close();await until(()=>second.closed&&child.closed,'parent popup and nested child closure');
 if(first.closed||await selected.files[0].text()!=='popup content')throw Error('Closing sibling destroyed surviving popup');
 let foreign;const foreignReady=new Promise(resolve=>window.addEventListener('message',function message(e){if(e.source===foreign&&e.data.foreignPopup){window.removeEventListener('message',message);resolve({adapter:e.data.adapter,origin:e.origin})}}));
 invoke(()=>foreign=window.open(__FOREIGN__,'foreign'));
 const foreignResult=await Promise.race([foreignReady,pause(5000).then(()=>{throw Error('Foreign popup did not load')})]);
 if(foreignResult.adapter!=='undefined'||foreignResult.origin!==__FOREIGN__)throw Error('Unrelated popup received the private file adapter');
 if(mode==='dom'){window.ipc.postMessage(JSON.stringify({probeForeign:true}));await until(()=>window.foreignProbeDone,'foreign blank origin probe');report.foreignOriginSpoofRejected=true;}
 foreign.close();await until(()=>foreign.closed,'foreign popup closure');report.foreignPopupIsolated=true;
 report.openerPreserved=true;report.siblingsIndependent=true;report.nestedClosedWithParent=true;report.cancelPreserved=true;
 invoke(()=>selected.click());await until(()=>first.closed,'popup closure during native chooser');
 report.pendingChooserClosed=true;
 window.ipc.postMessage(JSON.stringify(report));
};
</script>"#;
    let entry = root.join("index.html");
    fs::write(
        &entry,
        script
            .replace("__MODE__", &serde_json::to_string(mode).unwrap())
            .replace(
                "__FOREIGN__",
                &serde_json::to_string(&foreign_origin).unwrap(),
            )
            .replace(
                "__FILE__",
                &serde_json::to_string(file.to_str().unwrap()).unwrap(),
            ),
    )
    .unwrap();
    let assets = crate::webview_assets::Assets::new(&root, &entry).unwrap();
    let url = assets.url().clone();
    let origin = url[..url::Position::BeforePath].to_owned();
    let application = gtk::Application::new(None, gtk::gio::ApplicationFlags::NON_UNIQUE);
    application
        .register(None::<&gtk::gio::Cancellable>)
        .unwrap();
    let window = gtk::ApplicationWindow::new(&application);
    window.set_title("Owned popup fixture");
    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    window.add(&container);
    let result = Rc::new(RefCell::new(None));
    let response = result.clone();
    let invoke = Rc::new(std::cell::Cell::new(false));
    let trigger = invoke.clone();
    let pointer = Rc::new(RefCell::new(None));
    let pointer_request = pointer.clone();
    let foreign_probe = Rc::new(std::cell::Cell::new(false));
    let probe_trigger = foreign_probe.clone();
    let loaded = Rc::new(std::cell::Cell::new(false));
    let ready = loaded.clone();
    let mut selections = VecDeque::from([
        Some(vec![file.to_str().unwrap().to_owned()]),
        Some(vec![folder.to_str().unwrap().to_owned()]),
        Some(vec![file.to_str().unwrap().to_owned()]),
    ]);
    if mode == "dom" {
        for _ in 0..3 {
            selections.push_back(Some(vec![file.to_str().unwrap().to_owned()]));
        }
    }
    selections.extend([None, None]);
    let directory_step = if mode == "dom" { 7 } else { 4 };
    let choices = Rc::new(RefCell::new(selections));
    let queue = choices.clone();
    let picker: Picker = Rc::new(move |view, request, directory, complete| {
        let remaining = queue.borrow().len();
        let paths = queue
            .borrow_mut()
            .pop_front()
            .expect("Unexpected popup chooser");
        assert_eq!(directory, remaining == directory_step);
        if remaining == 1 {
            pick(view, request, directory, complete);
            view.evaluate_javascript(
                "window.close()",
                None,
                None,
                None::<&webkit2gtk::gio::Cancellable>,
                |_| {},
            );
        } else {
            complete(paths);
        }
    });
    let created = Rc::new(RefCell::new(Vec::<WebView>::new()));
    let opened = created.clone();
    let popup_picker = picker.clone();
    let popup_origin = origin.clone();
    let mut context = wry::WebContext::new(Some(temp.path().join("browser")));
    let browser = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol(crate::webview_assets::SCHEME.into(), move |_, request| {
            assets.respond(request)
        })
        .with_initialization_script_for_main_only(super::script(&origin), false)
        .with_new_window_req_handler(move |_, features| {
            popups::create_with_picker(
                &features.opener.webview,
                popup_origin.clone(),
                popup_picker.clone(),
            )
            .map(|webview| {
                opened.borrow_mut().push(webview.clone());
                use webkit2gtk::WebsitePoliciesExt;
                assert_eq!(
                    webview.website_policies().unwrap().autoplay_policy(),
                    features
                        .opener
                        .webview
                        .website_policies()
                        .unwrap()
                        .autoplay_policy()
                );
                wry::NewWindowResponse::Create { webview }
            })
            .unwrap_or(wry::NewWindowResponse::Deny)
        })
        .with_on_page_load_handler(move |event, _| {
            if matches!(event, wry::PageLoadEvent::Finished) {
                ready.set(true)
            }
        })
        .with_ipc_handler(move |request| {
            let value: serde_json::Value = serde_json::from_str(request.body()).unwrap();
            if value["invoke"] == true {
                trigger.set(true)
            } else if value["popupClick"] == true {
                *pointer_request.borrow_mut() =
                    Some((value["x"].as_f64().unwrap(), value["y"].as_f64().unwrap()));
            } else if value["probeForeign"] == true {
                probe_trigger.set(true);
            } else {
                *response.borrow_mut() = Some(value)
            }
        })
        .build_gtk(&container)
        .unwrap();
    use webkit2gtk::SettingsExt;
    webkit2gtk::WebViewExt::settings(&browser.webview())
        .unwrap()
        .set_javascript_can_open_windows_automatically(true);
    install_picker(&browser.webview(), origin.clone(), picker);
    window.show_all();
    browser.load_url(url.as_str()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut clicks: Vec<Child> = vec![];
    let mut started = false;
    let mut foreign_blank = false;
    let probe_result = Rc::new(std::cell::Cell::new(None));
    let mut origin_verified = false;
    while result.borrow().is_none() && Instant::now() < deadline {
        if let Some((x, y)) = pointer.borrow_mut().take() {
            let view = created.borrow().last().unwrap().clone();
            if let Some(window) = view
                .toplevel()
                .and_then(|w| w.downcast::<gtk::Window>().ok())
            {
                window.present();
            }
            let (_, ox, oy) = view.window().unwrap().origin();
            clicks.push(
                Command::new("python3")
                    .arg("tests/fixtures/private_pointer.py")
                    .arg((ox + x as i32).to_string())
                    .arg((oy + y as i32).to_string())
                    .spawn()
                    .unwrap(),
            );
        }
        if foreign_probe.replace(false) {
            let view = created.borrow().last().unwrap().clone();
            view.evaluate_javascript("window.untrustedBlank=window.open('','untrusted-blank');window.untrustedBlank.document.title='Untrusted blank fixture'", None, None, None::<&webkit2gtk::gio::Cancellable>, |_| {});
            foreign_blank = true;
        }
        if foreign_blank {
            let view = gtk::Window::list_toplevels()
                .into_iter()
                .filter_map(|w| w.downcast::<gtk::Container>().ok())
                .flat_map(|w| w.children())
                .filter_map(|w| w.downcast::<WebView>().ok())
                .find(|v| {
                    v.uri().as_deref() == Some("about:blank")
                        && v.title().as_deref() == Some("Untrusted blank fixture")
                        && !v.is_loading()
                });
            if let Some(view) = view {
                foreign_blank = false;
                probe_foreign_blank(&view, &origin, probe_result.clone());
            }
        }
        if let Some(passed) = probe_result.take() {
            origin_verified = passed;
            browser
                .evaluate_script("window.foreignProbeDone=true")
                .unwrap();
        }
        if invoke.replace(false) {
            browser.evaluate_script("requestChoice()").unwrap()
        }
        if loaded.get() && !started {
            started = true;
            browser.evaluate_script("Promise.resolve().then(()=>runPopupFixture()).catch(e=>window.ipc.postMessage(JSON.stringify({error:String(e)})))").unwrap()
        }
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    for mut click in clicks {
        assert!(click.wait().unwrap().success());
    }
    if mode == "dom" {
        assert!(
            origin_verified,
            "Foreign blank popup spoofed the isolated origin gate"
        );
    }
    window.close();
    let closed_by = Instant::now() + Duration::from_secs(2);
    while Instant::now() < closed_by && gtk::Window::list_toplevels().iter().any(|w| w.is_visible())
    {
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    stop.store(true, Ordering::Relaxed);
    server.join().unwrap();
    let value = result.borrow().clone().expect("Popup fixture timed out");
    assert!(value.get("error").is_none(), "{value}");
    assert_eq!(value["file"], file.to_str().unwrap());
    assert_eq!(value["text"], "popup content");
    assert_eq!(value["folder"]["path"], folder.to_str().unwrap());
    assert_eq!(value["folder"]["relative"], "popup folder/nested/item.txt");
    assert_eq!(value["folder"]["text"], "popup directory content");
    assert_eq!(value["nestedFile"], file.to_str().unwrap());
    if mode == "dom" {
        assert_eq!(value["blankFrame"], file.to_str().unwrap());
        assert_eq!(value["srcdocFrame"], file.to_str().unwrap());
        assert_eq!(value["rewrittenBlank"], file.to_str().unwrap());
        assert_eq!(value["foreignOriginSpoofRejected"], true);
    }
    assert!(choices.borrow().is_empty());
    let remaining: Vec<_> = gtk::Window::list_toplevels()
        .into_iter()
        .filter(|w| w.is_visible())
        .map(|w| {
            (
                w.type_().name().to_owned(),
                w.downcast::<gtk::Window>().ok().and_then(|w| w.title()),
            )
        })
        .collect();
    assert!(
        remaining.is_empty(),
        "Closing the inspector left windows behind: {remaining:?}"
    );
}
