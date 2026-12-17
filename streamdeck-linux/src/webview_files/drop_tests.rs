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

fn finish_source(source: &mut Child) -> bool {
    let deadline = Instant::now() + Duration::from_secs(2);
    while source.try_wait().unwrap().is_none() && Instant::now() < deadline {
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    if source.try_wait().unwrap().is_none() {
        let _ = source.kill();
    }
    source.wait().unwrap().success()
}

#[test]
#[ignore = "uses an owned GTK drag source and pointer events on private Xvfb only"]
fn native_file_drop_preserves_paths_and_file_contents() {
    run_file_drop("open", false);
}
#[test]
#[ignore = "real OS drops on private Xvfb only"]
fn native_closed_shadow_file_drops_preserve_paths_and_file_contents() {
    run_file_drop("closed", false);
}
#[test]
#[ignore = "real drops into inherited-origin blank popup on private Xvfb"]
fn native_blank_popup_file_drops_preserve_paths_and_file_contents() {
    run_file_drop("closed", true);
}
fn run_file_drop(shadow_mode: &str, blank_popup: bool) {
    assert!(
        std::env::var("DISPLAY").is_ok()
            && std::env::var("DISPLAY").ok() == std::env::var("DECKFORGE_TEST_XVFB_DISPLAY").ok(),
        "Run with the isolated native test runner"
    );
    gtk::init().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("plugin");
    fs::create_dir(&root).unwrap();
    let old = temp.path().join("old.txt");
    fs::write(&old, "previous selection").unwrap();
    let dropped = temp.path().join("dropped æ 50% #.txt");
    fs::write(&dropped, "dropped content").unwrap();
    let first = temp.path().join("one/same.txt");
    let second = temp.path().join("two/same.txt");
    fs::create_dir(first.parent().unwrap()).unwrap();
    fs::create_dir(second.parent().unwrap()).unwrap();
    fs::write(&first, "first duplicate").unwrap();
    fs::write(&second, "second duplicate").unwrap();
    let directory = temp.path().join("directory");
    fs::create_dir(&directory).unwrap();
    fs::write(directory.join("nested.txt"), "directory content").unwrap();
    let empty = temp.path().join("empty-directory");
    fs::create_dir(&empty).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let foreign = format!("http://{}", listener.local_addr().unwrap());
    listener.set_nonblocking(true).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let server = std::thread::spawn(move || {
        let body = r#"<input id="file" type="file" style="width:400px;height:80px"><script>
        file.onchange=async e=>parent.postMessage({foreignDrop:true,value:file.value,text:await file.files[0].text(),trusted:e.isTrusted,adapter:typeof window.__deckforgeFileChooser},'*');
        const zone=document.createElement('div');zone.style.cssText='width:400px;height:80px;background:yellow';zone.textContent='Remote drop zone';document.body.append(zone);
        zone.ondragover=e=>e.preventDefault();zone.ondrop=e=>{e.preventDefault();parent.postMessage({foreignZone:true,files:e.dataTransfer.files.length,uri:e.dataTransfer.getData('text/uri-list'),adapter:typeof window.__deckforgeFileChooser},'*')};
        onload=()=>parent.postMessage({foreignReady:true},'*');</script>"#;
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
    fs::write(
        root.join("frame.html"),
        "<input type='file' id='file' style='width:400px;height:80px'>",
    )
    .unwrap();
    let script = r#"<style>body{margin:20px}input{display:block;width:450px;height:90px}iframe{display:block;width:450px;height:110px}</style>
<input type="file" id="file" multiple><div id="shadow"></div><iframe id="local" src="frame.html"></iframe><iframe id="foreign"></iframe><input type="file" id="directory" webkitdirectory>
<script>
const pause=ms=>new Promise(r=>setTimeout(r,ms));const until=async f=>{for(let i=0;i<250;i++){const v=f();if(v)return v;await pause(20)}throw Error('Native drop fixture timed out')};
const input=document.getElementById('file'),shadow=document.getElementById('shadow').attachShadow({mode:'__MODE__'});
shadow.innerHTML='<input id="shadow-file" type="file" style="width:450px;height:90px">';
const read=async(input,event)=>({value:decodeURI(input.value),trusted:event.isTrusted,files:await Promise.all([...input.files].map(async f=>({name:f.name,relative:f.webkitRelativePath,text:await f.text()})))});
const request=(stage,x,y)=>window.ipc.postMessage(JSON.stringify({drag:true,stage,x,y}));
const drop=async(stage,input,cancel=false)=>{
 const event=new Promise(resolve=>input.addEventListener(cancel?'drop':'change',resolve,{once:true}));
 if(cancel===true)input.addEventListener('drop',e=>e.preventDefault(),{once:true});
 let r=input.getBoundingClientRect(),x=r.left+r.width/2,y=r.top+r.height/2;
 const frame=input.ownerDocument.defaultView.frameElement;if(frame){const f=frame.getBoundingClientRect();x+=f.left+frame.clientLeft;y+=f.top+frame.clientTop;}
 request(stage,x,y);const e=await event;await pause(30);return read(input,e);
};
window.start=async()=>{
 const selected=new Promise(r=>input.addEventListener('change',r,{once:true}));input.click();await selected;
 const report={plain:await drop(0,input),multiple:await drop(1,input),shadowClosed:document.getElementById('shadow').shadowRoot===null};
 report.shadow=await drop(2,shadow.querySelector('input'));
 const framed=await until(()=>document.getElementById('local').contentDocument?.getElementById('file'));report.frame=await drop(3,framed);
 report.cancel=await drop(4,input,true);report.afterCancel=await drop(5,input);
 const transfer=new DataTransfer();transfer.items.add(new File(['synthetic'],'synthetic.txt'));input.files=transfer.files;
 input.dispatchEvent(new Event('change',{bubbles:true}));
 if(!input.value.includes('synthetic.txt')||input.value.startsWith('/'))throw Error('Synthetic FileList retained an approved path');report.syntheticCleared=true;
 const foreign=document.getElementById('foreign');
 const ready=new Promise(resolve=>window.addEventListener('message',function message(e){if(e.source===foreign.contentWindow&&e.data.foreignReady){window.removeEventListener('message',message);resolve()}}));
 foreign.src=__FOREIGN__;await Promise.race([ready,pause(4000).then(()=>{throw Error('Foreign frame did not load')})]);
 const foreignResult=new Promise(resolve=>window.addEventListener('message',function message(e){if(e.source===foreign.contentWindow&&e.data.foreignDrop){window.removeEventListener('message',message);resolve(e.data)}}));
 const r=foreign.getBoundingClientRect();request(6,r.left+foreign.clientLeft+200,r.top+foreign.clientTop+45);report.foreign=await foreignResult;
 report.shadowCancel=await drop(7,shadow.querySelector('input'),true);
 const veto=e=>e.preventDefault();window.addEventListener('drop',veto,{once:true});report.windowCancel=await drop(8,shadow.querySelector('input'),'window');
 report.directory=await drop(9,document.getElementById('directory'));
 report.emptyDirectory=await drop(10,document.getElementById('directory'));
 // A plugin-owned drop zone receives genuine Files, then assigns/reorders them
 // into an input and dispatches its own change event, as file widgets often do.
 const zoneDrop=async(stage,view,scope,reverse=false)=>{
  const zone=view.document.createElement('div');zone.textContent='Custom file drop';
  zone.style.cssText='position:fixed;left:20px;top:20px;width:350px;height:80px;background:lightblue;z-index:9999';scope.append(zone);
  const file=view.document.createElement('input');file.type='file';file.multiple=true;file.hidden=true;scope.append(file);
  zone.addEventListener('dragover',e=>e.preventDefault());
  const received=new Promise((resolve,reject)=>zone.addEventListener('drop',async e=>{
   try{e.preventDefault();const dt=new view.DataTransfer();const incoming=[...e.dataTransfer.files];
    if(!incoming.length)throw Error('Custom drop contains no Files: '+JSON.stringify({types:[...e.dataTransfer.types],items:[...e.dataTransfer.items].map(i=>({kind:i.kind,type:i.type})),uri:e.dataTransfer.getData('text/uri-list')}));
    for(const f of reverse?incoming.reverse():incoming)dt.items.add(f);
    file.files=dt.files;file.dispatchEvent(new view.Event('change',{bubbles:true}));
    const value=await read(file,e),copy=view.document.createElement('input');copy.type='file';copy.files=file.files;
    value.copiedValue=decodeURI(copy.value);
    const synthetic=new view.DataTransfer();synthetic.items.add(new view.File(['replacement'],file.files[0].name));copy.files=synthetic.files;
    value.syntheticValue=copy.value;resolve(value);
   }catch(error){reject(error)}
  },{once:true}));
  const r=zone.getBoundingClientRect(),frame=view.frameElement,f=frame?.getBoundingClientRect();
  request(stage,r.left+r.width/2+(f?.left??0)+(frame?.clientLeft??0),r.top+r.height/2+(f?.top??0)+(frame?.clientTop??0));
  const result=await received;zone.remove();file.remove();return result;
 };
 report.zone=await zoneDrop(11,window,document.body,true);
 report.shadowZone=await zoneDrop(12,window,shadow);
 report.frameZone=await zoneDrop(13,framed.ownerDocument.defaultView,framed.ownerDocument.body);
 const zoneResult=new Promise(resolve=>window.addEventListener('message',function message(e){if(e.source===foreign.contentWindow&&e.data.foreignZone){window.removeEventListener('message',message);resolve(e.data)}}));
 foreign.style.cssText='position:fixed;left:20px;top:20px;width:450px;height:250px;z-index:9999';
 const zr=foreign.getBoundingClientRect();request(14,zr.left+foreign.clientLeft+200,zr.top+foreign.clientTop+125);report.foreignZone=await zoneResult;
 window.ipc.postMessage(JSON.stringify(report));
};
</script>"#;
    let entry = root.join("index.html");
    let script = script
        .replace("__FOREIGN__", &serde_json::to_string(&foreign).unwrap())
        .replace("__MODE__", shadow_mode);
    let script = if blank_popup {
        let (html, code) = script.split_once("<script>").unwrap();
        let code = code
            .rsplit_once("</script>")
            .unwrap()
            .0
            .replace("window.ipc", "window.opener.ipc");
        // Rewrite from the popup's own timer context: parent-driven
        // document.open changes the document URL to the parent's private URL.
        let rewrite = format!(
            "setTimeout(()=>{{document.open();document.write({});document.close();eval({});Promise.resolve().then(()=>start()).catch(e=>window.opener.ipc.postMessage(JSON.stringify({{error:String(e)}})));}},0)",
            serde_json::to_string(html).unwrap(),
            serde_json::to_string(&code).unwrap()
        );
        format!(
            "<script>window.start=()=>{{const p=window.open('','drop-popup');p.eval({});}};</script>",
            serde_json::to_string(&rewrite).unwrap()
        )
    } else {
        script
    };
    fs::write(&entry, script).unwrap();
    let assets = crate::webview_assets::Assets::new(&root, &entry).unwrap();
    let url = assets.url().clone();
    let origin = url[..url::Position::BeforePath].to_owned();
    let ready = Rc::new(std::cell::Cell::new(false));
    let loaded = ready.clone();
    let result = Rc::new(RefCell::new(None));
    let response = result.clone();
    let position = Rc::new(RefCell::new(None));
    let drag_position = position.clone();
    let window = gtk::Window::new(gtk::WindowType::Toplevel);
    window.set_default_size(620, 800);
    window.move_(300, 40);
    let container = gtk::Box::new(gtk::Orientation::Vertical, 0);
    window.add(&container);
    let picker: Picker =
        Rc::new(move |_, _, _, complete| complete(Some(vec![old.to_str().unwrap().into()])));
    let popup_picker = picker.clone();
    let popup_origin = origin.clone();
    let popup_view = Rc::new(RefCell::new(None::<WebView>));
    let opened = popup_view.clone();
    let mut context = wry::WebContext::new(Some(temp.path().join("browser")));
    let browser = WebViewBuilder::new_with_web_context(&mut context)
        .with_custom_protocol(crate::webview_assets::SCHEME.into(), move |_, r| {
            assets.respond(r)
        })
        .with_initialization_script_for_main_only(super::script(&origin), false)
        .with_new_window_req_handler(move |_, features| {
            popups::create_with_picker(
                &features.opener.webview,
                popup_origin.clone(),
                popup_picker.clone(),
            )
            .map(|view| {
                view.set_zoom_level(1.25);
                *opened.borrow_mut() = Some(view.clone());
                wry::NewWindowResponse::Create { webview: view }
            })
            .unwrap_or(wry::NewWindowResponse::Deny)
        })
        .with_on_page_load_handler(move |event, _| {
            if matches!(event, wry::PageLoadEvent::Finished) {
                loaded.set(true)
            }
        })
        .with_ipc_handler(move |request| {
            let value: serde_json::Value = serde_json::from_str(request.body()).unwrap();
            if value["drag"] == true {
                *drag_position.borrow_mut() = Some((
                    value["stage"].as_u64().unwrap() as usize,
                    value["x"].as_f64().unwrap(),
                    value["y"].as_f64().unwrap(),
                ));
            } else {
                *response.borrow_mut() = Some(value);
            }
        })
        .build_gtk(&container)
        .unwrap();
    install_picker(&browser.webview(), origin, picker);
    use webkit2gtk::SettingsExt;
    webkit2gtk::WebViewExt::settings(&browser.webview())
        .unwrap()
        .set_javascript_can_open_windows_automatically(true);
    browser.webview().set_zoom_level(1.25);
    window.show_all();
    browser.load_url(url.as_str()).unwrap();
    let cases = vec![
        vec![dropped.clone()],
        vec![second.clone(), first.clone()],
        vec![dropped.clone()],
        vec![dropped.clone()],
        vec![dropped.clone()],
        vec![first.clone()],
        vec![dropped.clone()],
        vec![first.clone()],
        vec![first.clone()],
        vec![directory.clone()],
        vec![empty.clone()],
        vec![second.clone(), first.clone()],
        vec![dropped.clone()],
        vec![dropped.clone()],
        vec![dropped.clone()],
    ];
    let mut started = false;
    let mut sources: Vec<Child> = Vec::new();
    let mut sources_ok = true;
    let deadline = Instant::now() + Duration::from_secs(45);
    while result.borrow().is_none() && Instant::now() < deadline {
        if ready.get() && !started {
            started = true;
            browser.evaluate_script("Promise.resolve().then(()=>start()).catch(e=>window.ipc.postMessage(JSON.stringify({error:String(e)})))").unwrap();
        }
        if let Some((stage, x, y)) = position.borrow_mut().take() {
            eprintln!("Native drop stage {stage} at CSS {x},{y}");
            if let Some(source) = sources.last_mut() {
                sources_ok &= finish_source(source);
            }
            let target = popup_view
                .borrow()
                .clone()
                .unwrap_or_else(|| browser.webview());
            if blank_popup {
                assert_eq!(target.uri().as_deref(), Some("about:blank"));
            }
            let (_, ox, oy) = target.window().unwrap().origin();
            let zoom = target.zoom_level();
            sources.push(
                Command::new("python3")
                    .arg("tests/fixtures/native_file_drag.py")
                    .arg(serde_json::to_string(&cases[stage]).unwrap())
                    .arg((ox + (x * zoom).round() as i32).to_string())
                    .arg((oy + (y * zoom).round() as i32).to_string())
                    .spawn()
                    .unwrap(),
            );
        }
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    for source in &mut sources {
        sources_ok &= finish_source(source);
    }
    stop.store(true, Ordering::Relaxed);
    server.join().unwrap();
    window.close();
    assert!(sources_ok, "Owned GTK drag source failed");
    let value = result.borrow().clone().unwrap_or_else(|| {
        panic!(
            "Native drop did not reach the input after {} drags",
            sources.len()
        )
    });
    eprintln!("Native drop result: {value}");
    assert!(value.get("error").is_none(), "{value}");
    assert_eq!(value["shadowClosed"], shadow_mode == "closed");
    for case in ["plain", "shadow", "frame"] {
        assert_eq!(value[case]["value"], dropped.to_str().unwrap(), "{case}");
        assert_eq!(value[case]["files"][0]["text"], "dropped content");
        assert_eq!(value[case]["trusted"], true);
    }
    assert_eq!(value["multiple"]["value"], second.to_str().unwrap());
    assert_eq!(value["multiple"]["files"][0]["text"], "second duplicate");
    assert_eq!(value["multiple"]["files"][1]["text"], "first duplicate");
    assert_eq!(value["cancel"]["value"], second.to_str().unwrap());
    assert_eq!(value["cancel"]["files"], value["multiple"]["files"]);
    assert_eq!(value["afterCancel"]["value"], first.to_str().unwrap());
    assert_eq!(value["syntheticCleared"], true);
    assert_eq!(value["foreign"]["adapter"], "undefined");
    assert_eq!(value["foreign"]["trusted"], true);
    assert_eq!(value["foreign"]["text"], "dropped content");
    assert!(!value["foreign"]["value"].as_str().unwrap().starts_with('/'));
    for case in ["shadowCancel", "windowCancel"] {
        assert_eq!(value[case]["value"], dropped.to_str().unwrap());
        assert_eq!(value[case]["files"][0]["text"], "dropped content");
    }
    assert_eq!(value["directory"]["value"], directory.to_str().unwrap());
    assert_eq!(value["directory"]["files"][0]["text"], "directory content");
    assert_eq!(
        value["directory"]["files"][0]["relative"],
        "directory/nested.txt"
    );
    assert_eq!(value["emptyDirectory"]["value"], empty.to_str().unwrap());
    assert_eq!(value["emptyDirectory"]["files"], serde_json::json!([]));
    for (case, path, text) in [
        ("zone", &first, "first duplicate"),
        ("shadowZone", &dropped, "dropped content"),
        ("frameZone", &dropped, "dropped content"),
    ] {
        assert_eq!(value[case]["value"], path.to_str().unwrap(), "{case}");
        assert_eq!(value[case]["copiedValue"], path.to_str().unwrap(), "{case}");
        assert_eq!(value[case]["files"][0]["text"], text);
        assert_eq!(
            value[case]["trusted"], false,
            "Replay must not forge a trusted event"
        );
        assert!(
            !value[case]["syntheticValue"]
                .as_str()
                .unwrap()
                .starts_with('/')
        );
    }
    assert_eq!(value["zone"]["files"][1]["text"], "second duplicate");
    assert_eq!(value["foreignZone"]["files"], 0);
    assert_eq!(value["foreignZone"]["adapter"], "undefined");
    assert_eq!(value["foreignZone"]["uri"], "");
    assert_eq!(sources.len(), 15);
}
