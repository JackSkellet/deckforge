use super::*;
use std::{
    cell::RefCell,
    fs,
    io::{Read, Write},
    net::TcpListener,
    process::{Child, Command},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use wry::{WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

#[test]
#[ignore = "uses real chooser windows and pointer events on private Xvfb only"]
fn native_foreign_frame_file_chooser_uses_browser_behavior() {
    assert!(
        std::env::var("DISPLAY").is_ok()
            && std::env::var("DISPLAY").ok() == std::env::var("DECKFORGE_TEST_XVFB_DISPLAY").ok()
    );
    gtk::init().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("plugin");
    fs::create_dir(&root).unwrap();
    let chosen = temp.path().join("frame æ 50% #.txt");
    fs::write(&chosen, "chosen frame content").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let foreign = format!("http://{}", listener.local_addr().unwrap());
    listener.set_nonblocking(true).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let server = std::thread::spawn(move || {
        let body = r#"<input id="file" type="file" accept="text/plain" style="width:400px;height:70px"><script>
        let count=0;file.onchange=async()=>parent.postMessage({phase:'selected',value:file.value,text:await file.files[0].text(),count:++count,adapter:typeof window.__deckforgeFileChooser},'*');
        file.oncancel=()=>parent.postMessage({phase:'cancelled',value:file.value,count:file.files.length},'*');
        onload=()=>parent.postMessage({phase:'ready'},'*');</script>"#;
        while !stopped.load(Ordering::Relaxed) {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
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
    let script = r#"<style>body{margin:20px}input{width:450px;height:70px;display:block}iframe{width:450px;height:120px;display:block}</style><input id="local" type="file"><iframe id="remote"></iframe><script>
    const adapter=window.__deckforgeFileChooser;
    if(!Object.isFrozen(adapter)||typeof adapter.complete!=='undefined'||typeof adapter.beginDrop!=='undefined')throw Error('Native adapter methods exposed');
    const frame=document.getElementById('remote');window.addEventListener('message',e=>{if(e.source!==frame.contentWindow)return;const r=frame.getBoundingClientRect();window.ipc.postMessage(JSON.stringify({...e.data,x:r.left+frame.clientLeft+30,y:r.top+frame.clientTop+30}));});
    document.getElementById('local').onclick=e=>e.target.value='';
    document.getElementById('local').onchange=async e=>window.ipc.postMessage(JSON.stringify({phase:'local',value:decodeURI(e.target.value),text:await e.target.files[0].text()}));
    window.start=()=>{const input=document.getElementById('local');input.addEventListener('click',e=>e.preventDefault(),{once:true});input.click();setTimeout(()=>frame.src=__FOREIGN__,0);};
    window.localPoint=()=>{const r=document.getElementById('local').getBoundingClientRect();window.ipc.postMessage(JSON.stringify({phase:'local_point',x:r.left+30,y:r.top+30}));};
    </script>"#;
    let entry = root.join("index.html");
    fs::write(
        &entry,
        script.replace("__FOREIGN__", &serde_json::to_string(&foreign).unwrap()),
    )
    .unwrap();
    let assets = crate::webview_assets::Assets::new(&root, &entry).unwrap();
    let url = assets.url().clone();
    let origin = url[..url::Position::BeforePath].to_owned();
    let ready = Rc::new(std::cell::Cell::new(false));
    let loaded = ready.clone();
    let messages = Rc::new(RefCell::new(Vec::new()));
    let incoming = messages.clone();
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_default_size(600, 350);
    window.move_(280, 40);
    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    window.add(&container);
    let mut context = wry::WebContext::new(Some(temp.path().join("browser")));
    let browser = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol(crate::webview_assets::SCHEME.into(), move |_, r| {
            assets.respond(r)
        })
        .with_initialization_script_for_main_only(super::script(&origin), false)
        .with_on_page_load_handler(move |event, _| {
            if matches!(event, wry::PageLoadEvent::Finished) {
                loaded.set(true)
            }
        })
        .with_ipc_handler(move |request| {
            incoming
                .borrow_mut()
                .push(serde_json::from_str::<serde_json::Value>(request.body()).unwrap())
        })
        .build_gtk(&container)
        .unwrap();
    let invocations = Rc::new(std::cell::Cell::new(0));
    let count = invocations.clone();
    install_picker(
        &browser.webview(),
        origin,
        Rc::new(move |view, request, directory, complete| {
            count.set(count.get() + 1);
            pick(view, request, directory, complete);
        }),
    );
    window.show_all();
    browser.load_url(url.as_str()).unwrap();
    let mut started = false;
    let mut stage = 0;
    let mut report = serde_json::json!({});
    let mut clicks: Vec<Child> = Vec::new();
    let mut dialog_selected = false;
    let mut seen_dialogs = 0;
    let deadline = Instant::now() + Duration::from_secs(15);
    while stage < 4 && Instant::now() < deadline {
        if ready.get() && !started {
            started = true;
            browser.evaluate_script("start()").unwrap();
        }
        let batch = std::mem::take(&mut *messages.borrow_mut());
        for mut message in batch {
            message["completions"] = serde_json::json!(invocations.get());
            eprintln!("Frame chooser event: {message}");
            let phase = message["phase"].as_str().unwrap();
            let click = match (stage, phase) {
                (0, "ready") => true,
                (0, "selected") => {
                    report["selected"] = message.clone();
                    stage = 1;
                    true
                }
                (0, "cancelled") => {
                    report["unexpected_cancel"] = message.clone();
                    stage = 4;
                    false
                }
                (1, "cancelled") => {
                    report["cancelled"] = message.clone();
                    stage = 2;
                    browser.evaluate_script("localPoint()").unwrap();
                    false
                }
                (2, "local_point") => true,
                (2, "local") => {
                    report["local"] = message.clone();
                    stage = 4;
                    false
                }
                _ => false,
            };
            if click {
                let (_, ox, oy) = browser.webview().window().unwrap().origin();
                clicks.push(
                    Command::new("python3")
                        .arg("tests/fixtures/private_pointer.py")
                        .arg((ox + message["x"].as_f64().unwrap() as i32).to_string())
                        .arg((oy + message["y"].as_f64().unwrap() as i32).to_string())
                        .spawn()
                        .unwrap(),
                );
            }
        }
        for widget in gtk::Window::list_toplevels() {
            if let Ok(dialog) = widget.downcast::<gtk::FileChooserDialog>() {
                if stage == 1 {
                    dialog.response(gtk::ResponseType::Cancel);
                    seen_dialogs += 1;
                } else if !dialog_selected {
                    assert_eq!(dialog.action(), gtk::FileChooserAction::Open);
                    assert!(dialog.set_filename(&chosen));
                    dialog_selected = true;
                } else if dialog.filename().as_ref() == Some(&chosen) {
                    dialog.response(gtk::ResponseType::Accept);
                    seen_dialogs += 1;
                    dialog_selected = false;
                }
            }
        }
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    for mut child in clicks {
        let _ = child.wait();
    }
    stop.store(true, Ordering::Relaxed);
    server.join().unwrap();
    window.close();
    assert!(
        report.get("unexpected_cancel").is_none(),
        "Foreign frame's chooser was cancelled before selection: {report}"
    );
    assert_eq!(report["selected"]["adapter"], "undefined");
    assert_eq!(report["selected"]["text"], "chosen frame content");
    assert_eq!(
        report["selected"]["completions"], 0,
        "Remote selection exposed paths to the private adapter"
    );
    assert!(
        !report["selected"]["value"]
            .as_str()
            .unwrap()
            .starts_with('/')
    );
    assert_eq!(report["cancelled"]["value"], report["selected"]["value"]);
    assert_eq!(report["cancelled"]["count"], 1);
    assert_eq!(report["local"]["value"], chosen.to_str().unwrap());
    assert_eq!(report["local"]["text"], "chosen frame content");
    assert_eq!(report["local"]["completions"], 1);
    assert_eq!(seen_dialogs, 3);
}
