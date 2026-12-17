use super::*;

#[test]
fn failed_canvas_edits_preserve_actions_frames_holds_inspectors_and_history() {
    let mut failures = Vec::new();
    for case in [
        "assign-empty",
        "replace-key",
        "remove-key",
        "replace-wheel",
        "remove-wheel",
        "settings",
        "settings-patch",
    ] {
        let root = tempfile::tempdir().unwrap();
        let mut host = tests::fixture(root.path());
        let (tx, mut events) = mpsc::unbounded_channel();
        host.plugins[0].sender = Some(tx);
        host.actions[0].controllers.push("Encoder".into());
        let wheel_case = case.ends_with("wheel");
        let context = if wheel_case {
            host.actions.push(wheel::action());
            host.assign("Encoder", 0, crate::action_wheel::UUID)
                .unwrap();
            let context = host
                .slots
                .iter()
                .find(|s| s.controller == "Encoder")
                .unwrap()
                .context
                .clone();
            host.save_wheel(&context,json!({"Settings":{"CurrentIdx":0},"Actions":[{"UUID":"test.action","ActionID":"child","Settings":{"keep":42}}]})).unwrap();
            let parent = host.slot_any(&context).unwrap().clone();
            host.wheel_input(&parent, "touchTap", json!({"tapPos":[100,35]}))
                .unwrap();
            context
        } else {
            host.input(InputEvent::Key {
                index: 0,
                pressed: true,
            })
            .unwrap();
            host.slots[0].context.clone()
        };
        let inspector_context = if wheel_case {
            host.slot_any(&context).unwrap().children[0][0]
                .context
                .clone()
        } else {
            context.clone()
        };
        let config =
            crate::system_app::Config::parse(&json!({"exec":"/usr/bin/true","long_press":"none"}))
                .unwrap();
        host.open_app_holds
            .insert(context.clone(), (Duration::from_secs(99), config));
        host.persist().unwrap();
        let before = serde_json::to_value(&host.library).unwrap();
        let held = host.held.clone();
        let history = host.history.snapshot();
        let frames = host
            .slots
            .iter()
            .map(|s| (s.context.clone(), s.preview.clone()))
            .collect::<Vec<_>>();
        let pulse = host.key_pulse_active(&context);
        let canonical = host.state_path.clone();
        let saved = fs::read(&canonical).unwrap();
        while events.try_recv().is_ok() {}
        let (pi_tx, _) = mpsc::unbounded_channel();
        host.inspectors.insert(
            "canvas-pi".into(),
            inspectors::Inspector {
                setup: None,
                context: inspector_context,
                plugin: 0,
                child: None,
                sender: Some(pi_tx),
            },
        );
        let request = match case {
            "assign-empty" => {
                json!({"command":"assign","controller":"Keypad","index":1,"uuid":"test.action"})
            }
            "replace-key" => {
                json!({"command":"assign","controller":"Keypad","index":0,"uuid":"test.action"})
            }
            "replace-wheel" => {
                json!({"command":"assign","controller":"Encoder","index":0,"uuid":"test.action"})
            }
            "remove-key" | "remove-wheel" => json!({"command":"remove","context":context}),
            _ => {
                json!({"command":if case=="settings"{"settings"}else{"settings_patch"},"context":context,"base":host.slot_any(&context).unwrap().settings,"settings":{"changed":true}})
            }
        };
        host.state_path = root.path().join("blocked");
        fs::create_dir(&host.state_path).unwrap();
        let error = apply_control(&mut host, request).unwrap_err();
        assert!(format!("{error:#}").contains("Publish session"));
        let graph = serde_json::to_value(&host.library).unwrap() != before;
        let frames_changed = host
            .slots
            .iter()
            .map(|s| (s.context.clone(), s.preview.clone()))
            .collect::<Vec<_>>()
            != frames;
        let live = host.held != held
            || host.key_pulse_active(&context) != pulse
            || !host.open_app_holds.contains_key(&context)
            || !host.inspectors.contains_key("canvas-pi");
        let changed_history = host.history.snapshot() != history;
        let event_count = std::iter::from_fn(|| events.try_recv().ok()).count();
        assert_eq!(fs::read(canonical).unwrap(), saved);
        if graph || frames_changed || live || changed_history || event_count > 0 {
            failures.push(json!({"case":case,"graph":graph,"frames":frames_changed,"live":live,"history":changed_history,"events":event_count}));
        }
    }
    assert!(
        failures.is_empty(),
        "Failed canvas edits leaked changes: {failures:?}"
    );
}

#[test]
fn committed_replacement_releases_old_owner_and_closes_only_its_inspector() {
    let root = tempfile::tempdir().unwrap();
    let mut host = tests::fixture(root.path());
    let old = host.slots[0].context.clone();
    let (tx, mut events) = mpsc::unbounded_channel();
    host.plugins[0].sender = Some(tx);
    let (pi_tx, _) = mpsc::unbounded_channel();
    host.inspectors.insert(
        "canvas-pi".into(),
        inspectors::Inspector {
            setup: None,
            context: old.clone(),
            plugin: 0,
            child: None,
            sender: Some(pi_tx),
        },
    );
    host.input(InputEvent::Key {
        index: 0,
        pressed: true,
    })
    .unwrap();
    while events.try_recv().is_ok() {}
    host.assign("Keypad", 0, "test.action").unwrap();
    let replacement = host.slots[0].context.clone();
    assert_ne!(replacement, old);
    assert!(host.held.is_empty());
    assert!(!host.inspectors.contains_key("canvas-pi"));
    let messages = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
    let release = messages
        .iter()
        .position(|m| m["event"] == "keyUp" && m["context"] == old)
        .unwrap();
    let gone = messages
        .iter()
        .position(|m| m["event"] == "willDisappear" && m["context"] == old)
        .unwrap();
    let appeared = messages
        .iter()
        .position(|m| m["event"] == "willAppear" && m["context"] == replacement)
        .unwrap();
    assert!(release < gone && gone < appeared);
    host.input(InputEvent::Key {
        index: 0,
        pressed: false,
    })
    .unwrap();
    assert!(events.try_recv().is_err());
    let saved: Value = serde_json::from_slice(&fs::read(&host.state_path).unwrap()).unwrap();
    assert!(
        saved["slots"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["context"] == replacement)
    );
}

#[test]
fn failed_other_device_replacement_preserves_both_held_owners() {
    let root = tempfile::tempdir().unwrap();
    let mut host = tests::fixture(root.path());
    let first = host.device.clone();
    host.input(InputEvent::Key {
        index: 0,
        pressed: true,
    })
    .unwrap();
    host.add_simulated_device("other", Model::Mini).unwrap();
    host.with_device("other", |host| {
        host.assign("Keypad", 0, "test.action")?;
        host.input(InputEvent::Key {
            index: 0,
            pressed: true,
        })
    })
    .unwrap();
    host.sync_all_devices();
    let graph = serde_json::to_value(&host.library).unwrap();
    let held = host.held.clone();
    let other = host
        .with_device("other", |host| Ok(host.held.clone()))
        .unwrap();
    let (tx, mut events) = mpsc::unbounded_channel();
    host.plugins[0].sender = Some(tx);
    host.state_path = root.path().join("blocked");
    fs::create_dir(&host.state_path).unwrap();
    assert!(apply_control(&mut host,json!({"command":"assign","device":"other","controller":"Keypad","index":0,"uuid":"test.action"})).is_err());
    assert_eq!(host.device, first);
    assert_eq!(host.held, held);
    assert_eq!(
        host.with_device("other", |h| Ok(h.held.clone())).unwrap(),
        other
    );
    assert_eq!(serde_json::to_value(&host.library).unwrap(), graph);
    assert!(events.try_recv().is_err());
}
