use super::*;
use std::{
    cell::RefCell,
    fs,
    process::{Child, Command},
    time::{Duration, Instant},
};
use wry::{WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

#[test]
#[ignore = "real pointer and chooser on private Xvfb only"]
fn native_closed_shadow_file_and_folder_controls() {
    assert!(
        std::env::var("DISPLAY").is_ok()
            && std::env::var("DISPLAY").ok() == std::env::var("DECKFORGE_TEST_XVFB_DISPLAY").ok()
    );
    gtk::init().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("plugin");
    fs::create_dir(&root).unwrap();
    let file = temp.path().join("closed æ 50% #.txt");
    fs::write(&file, "closed input content").unwrap();
    let folder = temp.path().join("empty folder æ");
    fs::create_dir(&folder).unwrap();
    let html = r#"<style>body{margin:20px}closed-picker{display:block;width:450px;height:180px}</style><closed-picker></closed-picker><script>
    class ClosedPicker extends HTMLElement {
      #root;#form;#input;#inner;
      constructor(){super();this.#root=this.attachShadow({mode:'closed'});this.#inner=document.createElement('div');this.#root.append(this.#inner);const nested=this.#inner.attachShadow({mode:'closed'});nested.innerHTML='<form><input type="file" style="width:420px;height:80px"></form>';this.#form=nested.querySelector('form');this.#input=nested.querySelector('input');}
      async choose(folder,cancel=false){const input=this.#input;input.webkitdirectory=folder;const done=new Promise(resolve=>input.addEventListener(cancel?'cancel':'change',resolve,{once:true}));const r=input.getBoundingClientRect();window.ipc.postMessage(JSON.stringify({phase:'click',x:r.left+30,y:r.top+30,folder,cancel}));await done;return {value:decodeURI(input.value),count:input.files.length,text:input.files.length?await input.files[0].text():null};}
      reset(cancel){if(cancel)this.#form.addEventListener('reset',e=>e.preventDefault(),{once:true});this.#form.reset();return new Promise(resolve=>queueMicrotask(()=>resolve(decodeURI(this.#input.value))));}
      closed(){return this.shadowRoot===null&&this.#inner.shadowRoot===null;}
    }
    customElements.define('closed-picker',ClosedPicker);
    window.start=async()=>{try{const p=document.querySelector('closed-picker');const report={selected:await p.choose(false),closed:p.closed()};if(report.selected.value!==__FILE__)throw Error('Closed input did not receive the chosen absolute path');report.cancelled=await p.choose(false,true);report.folder=await p.choose(true);report.cancelledReset=await p.reset(true);report.reset=await p.reset(false);window.ipc.postMessage(JSON.stringify({phase:'done',report}));}catch(error){window.ipc.postMessage(JSON.stringify({phase:'error',error:String(error)}));}};
    </script>"#;
    let entry = root.join("index.html");
    fs::write(
        &entry,
        html.replace("__FILE__", &serde_json::to_string(&file).unwrap()),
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
    install(&browser.webview(), origin);
    window.show_all();
    browser.load_url(url.as_str()).unwrap();
    let mut started = false;
    let mut report = None;
    let mut choice = None;
    let mut selected = false;
    let mut dialogs = 0;
    let mut clicks: Vec<Child> = vec![];
    let deadline = Instant::now() + Duration::from_secs(15);
    while report.is_none() && Instant::now() < deadline {
        if ready.get() && !started {
            started = true;
            browser.evaluate_script("start()").unwrap();
        }
        for message in std::mem::take(&mut *messages.borrow_mut()) {
            eprintln!("Closed shadow event: {message}");
            if message["phase"] == "click" {
                choice = Some((message["folder"] == true, message["cancel"] == true));
                selected = false;
                let (_, ox, oy) = browser.webview().window().unwrap().origin();
                clicks.push(
                    Command::new("python3")
                        .arg("tests/fixtures/private_pointer.py")
                        .arg((ox + message["x"].as_f64().unwrap() as i32).to_string())
                        .arg((oy + message["y"].as_f64().unwrap() as i32).to_string())
                        .spawn()
                        .unwrap(),
                );
            } else {
                report = Some(message);
            }
        }
        for widget in gtk::Window::list_toplevels() {
            if let Ok(dialog) = widget.downcast::<gtk::FileChooserDialog>()
                && let Some((directory, cancel)) = choice
            {
                if cancel {
                    dialog.response(gtk::ResponseType::Cancel);
                    choice = None;
                    dialogs += 1;
                } else {
                    let path = if directory { &folder } else { &file };
                    assert_eq!(
                        dialog.action(),
                        if directory {
                            gtk::FileChooserAction::SelectFolder
                        } else {
                            gtk::FileChooserAction::Open
                        }
                    );
                    if !selected {
                        assert!(dialog.set_filename(path));
                        selected = true;
                    } else if dialog.filename().as_ref() == Some(path) {
                        dialog.response(gtk::ResponseType::Accept);
                        choice = None;
                        dialogs += 1;
                    }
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
    window.close();
    let report = report.expect("Closed input fixture timed out");
    assert_eq!(report["phase"], "done", "{report}");
    let report = &report["report"];
    assert_eq!(report["selected"]["value"], file.to_str().unwrap());
    assert_eq!(report["selected"]["text"], "closed input content");
    assert_eq!(report["cancelled"], report["selected"]);
    assert_eq!(report["closed"], true);
    assert_eq!(report["folder"]["value"], folder.to_str().unwrap());
    assert_eq!(report["folder"]["count"], 0);
    assert_eq!(report["cancelledReset"], folder.to_str().unwrap());
    assert_eq!(report["reset"], "");
    assert_eq!(dialogs, 3);
}
