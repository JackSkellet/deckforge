use super::*;
use std::time::Instant;
fn child(id: &str) -> Value {
    json!({"UUID":"test.action","ActionID":id,"Settings":{"keep":42},"Future":73})
}
fn save(host: &mut Host, kind: &str, context: &str, raw: Value) -> Result<()> {
    match kind {
        "multi" | "switch" | "random" => host.save_multi(context, raw),
        "stack" => host.save_stack(context, raw),
        "wheel" => host.save_wheel(context, raw),
        _ => host.save_trigger(context, raw),
    }
}
fn setup(root: &Path, kind: &str) -> (Host, String, mpsc::UnboundedReceiver<Value>) {
    let mut host = tests::fixture(root);
    host.actions[0].controllers.push("Encoder".into());
    host.actions[0].raw["MultiActionDelays"] = json!({"Delay1":100,"Delay2":10});
    host.actions.extend(multiaction::definitions());
    host.actions.extend([
        stack::action(),
        wheel::action(),
        trigger::action(),
        trigger::logic_action(),
    ]);
    let (tx, mut events) = mpsc::unbounded_channel();
    host.plugins[0].sender = Some(tx);
    let uuid = match kind {
        "multi" => multiaction::ROUTINE,
        "switch" => multiaction::SWITCH,
        "random" => multiaction::RANDOM,
        "stack" => crate::dial_stack::UUID,
        "wheel" => crate::action_wheel::UUID,
        "logic" => crate::key_logic::UUID,
        _ => crate::action_trigger::UUID,
    };
    let controller = if matches!(kind, "multi" | "switch" | "random" | "logic") {
        "Keypad"
    } else {
        "Encoder"
    };
    host.assign(controller, 1, uuid).unwrap();
    let context = host
        .slots
        .iter()
        .find(|s| s.uuid == uuid)
        .unwrap()
        .context
        .clone();
    let raw = match kind {
        "multi" | "switch" | "random" => {
            json!({"Actions":[{"Actions":[child("one"),child("two")]},{"Actions":[]}],"FutureParent":81})
        }
        "stack" | "wheel" => {
            json!({"Settings":{"CurrentIdx":0},"Actions":[child("one"),child("two")],"FutureParent":81})
        }
        _ => json!({"Actions":[child("one"),child("two"),child("three")],"FutureParent":81}),
    };
    save(&mut host, kind, &context, raw).unwrap();
    while events.try_recv().is_ok() {}
    (host, context, events)
}

#[test]
fn failed_container_saves_preserve_running_children_inspectors_graph_and_frames() {
    let mut failures = Vec::new();
    for kind in [
        "multi", "switch", "random", "stack", "wheel", "trigger", "logic",
    ] {
        let root = tempfile::tempdir().unwrap();
        let (mut host, context, mut events) = setup(root.path(), kind);
        let parent = host.visible_slot(&context).unwrap().clone();
        match kind {
            "multi" | "switch" | "random" => {
                host.start_multi(&parent).unwrap();
                host.poll_multi();
            }
            "stack" => {
                host.stack_button(&parent, true).unwrap();
                host.stack_cooldown
                    .insert(context.clone(), Instant::now() + Duration::from_secs(9));
            }
            "wheel" => host
                .wheel_input(&parent, "touchTap", json!({"tapPos":[80,35]}))
                .unwrap(),
            "trigger" => host.trigger_button(&parent, true).unwrap(),
            _ => {
                host.logic_button(&parent, true).unwrap();
                host.multi_clock = Instant::now() - Duration::from_secs(1);
                host.poll_logic();
            }
        }
        let live = |h: &Host| {
            (
                h.multi_running(&context),
                h.multi_held.contains_key(&context),
                h.key_pulse_active(&context),
                h.stack_gestures.contains_key(&context),
                h.stack_cooldown.contains_key(&context),
                h.wheels.next_due(),
            )
        };
        let previous = live(&host);
        assert!(
            previous.0 || previous.2 || previous.3,
            "Fixture did not start {kind}"
        );
        host.sync_all_devices();
        let before = serde_json::to_value(&host.library).unwrap();
        let frames = host
            .slots
            .iter()
            .map(|s| s.preview.clone())
            .collect::<Vec<_>>();
        let (tx, _) = mpsc::unbounded_channel();
        host.inspectors.insert(
            "container-pi".into(),
            inspectors::Inspector {
                setup: None,
                context: parent
                    .children
                    .iter()
                    .flatten()
                    .next()
                    .unwrap()
                    .context
                    .clone(),
                plugin: 0,
                child: None,
                sender: Some(tx),
            },
        );
        while events.try_recv().is_ok() {}
        let mut next = parent.raw.clone();
        next["Actions"] = match kind {
            "multi" | "switch" | "random" => json!([{"Actions":[child("new")]},{"Actions":[]}]),
            "stack" | "wheel" => json!([child("new")]),
            _ => json!([child("new-left"), child("new-center"), child("new-right")]),
        };
        host.state_path = root.path().join("blocked");
        fs::create_dir(&host.state_path).unwrap();
        let error = save(&mut host, kind, &context, next).unwrap_err();
        assert!(format!("{error:#}").contains("Publish session"));
        let graph = serde_json::to_value(&host.library).unwrap() != before;
        let stopped = live(&host) != previous;
        let changed_frames = host
            .slots
            .iter()
            .map(|s| s.preview.clone())
            .collect::<Vec<_>>()
            != frames;
        let notifications = std::iter::from_fn(|| events.try_recv().ok()).count();
        if graph
            || stopped
            || changed_frames
            || notifications > 0
            || !host.inspectors.contains_key("container-pi")
        {
            failures.push(json!({"kind":kind,"graph_changed":graph,"stopped":stopped,"frames_changed":changed_frames,"events":notifications}));
        }
    }
    assert!(
        failures.is_empty(),
        "Failed container edits leaked changes: {failures:?}"
    );
}

#[test]
fn committed_multi_edit_balances_old_press_and_notifies_retained_children_once() {
    let root = tempfile::tempdir().unwrap();
    let (mut host, context, mut events) = setup(root.path(), "multi");
    let parent = host.visible_slot(&context).unwrap().clone();
    let kept = parent.children[0][0].context.clone();
    let removed = parent.children[0][1].context.clone();
    host.start_multi(&parent).unwrap();
    host.poll_multi();
    while events.try_recv().is_ok() {}
    let mut retained = child("one");
    retained["Settings"]["keep"] = json!(99);
    host.save_multi(
        &context,
        json!({"Actions":[{"Actions":[retained,child("new")]},{"Actions":[]}],"FutureParent":81}),
    )
    .unwrap();
    assert!(!host.multi_running(&context));
    let parent = host.visible_slot(&context).unwrap();
    assert_eq!(parent.children[0][0].context, kept);
    let added = parent.children[0][1].context.clone();
    let messages = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
    let count = |event: &str, context: &str| {
        messages
            .iter()
            .filter(|m| m["event"] == event && m["context"] == context)
            .count()
    };
    assert_eq!(count("keyUp", &kept), 1);
    assert_eq!(count("willDisappear", &removed), 1);
    assert_eq!(count("willAppear", &added), 1);
    assert_eq!(count("didReceiveSettings", &kept), 1);
    assert_eq!(count("willDisappear", &kept), 0);
    assert_eq!(count("willAppear", &kept), 0);
    let release = messages.iter().position(|m| m["event"] == "keyUp").unwrap();
    let gone = messages
        .iter()
        .position(|m| m["event"] == "willDisappear")
        .unwrap();
    assert!(release < gone);
    assert_eq!(messages[release]["payload"]["settings"]["keep"], 42);
    let settings = messages
        .iter()
        .find(|m| m["event"] == "didReceiveSettings" && m["context"] == kept)
        .unwrap();
    assert_eq!(settings["payload"]["settings"]["keep"], 99);
    let saved: Value = serde_json::from_slice(&fs::read(&host.state_path).unwrap()).unwrap();
    let saved_parent = saved["library"]["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["pages"].as_array().unwrap())
        .flat_map(|p| p["slots"].as_array().unwrap())
        .find(|s| s["context"] == context)
        .unwrap();
    assert_eq!(
        saved_parent["raw"]["Actions"][0]["Actions"][0]["Settings"]["keep"],
        99
    );
}

#[test]
fn nested_wheel_save_stages_ancestor_raw_records_and_cancels_only_after_commit() {
    let root = tempfile::tempdir().unwrap();
    let (mut host, outer, mut events) = setup(root.path(), "stack");
    host.save_stack(&outer,json!({"Settings":{"CurrentIdx":0},"Actions":[{"UUID":crate::action_wheel::UUID,"ActionID":"wheel","Settings":{"CurrentIdx":0},"Actions":[child("one"),child("two")],"Future":81}]})).unwrap();
    let inner = host.visible_slot(&outer).unwrap().children[0][0].clone();
    host.wheel_input(&inner, "touchTap", json!({"tapPos":[80,35]}))
        .unwrap();
    host.sync_all_devices();
    let before = serde_json::to_value(&host.library).unwrap();
    let path = host.state_path.clone();
    let mut next = inner.raw.clone();
    next["Actions"][0]["Settings"]["keep"] = json!(99);
    while events.try_recv().is_ok() {}
    host.state_path = root.path().join("blocked");
    fs::create_dir(&host.state_path).unwrap();
    assert!(host.save_wheel(&inner.context, next.clone()).is_err());
    assert_eq!(serde_json::to_value(&host.library).unwrap(), before);
    assert!(host.key_pulse_active(&inner.context));
    assert!(events.try_recv().is_err());
    host.state_path = path;
    host.save_wheel(&inner.context, next).unwrap();
    assert!(!host.key_pulse_active(&inner.context));
    let outer = host.visible_slot(&outer).unwrap();
    assert_eq!(outer.children[0][0].children[0][0].settings["keep"], 99);
    assert_eq!(
        outer.raw["Actions"][0]["Actions"][0]["Settings"]["keep"],
        99
    );
    assert_eq!(outer.raw["Actions"][0]["Future"], 81);
    let saved: Value = serde_json::from_slice(&fs::read(&host.state_path).unwrap()).unwrap();
    let saved_outer = saved["slots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["context"] == outer.context)
        .unwrap();
    assert_eq!(
        saved_outer["raw"]["Actions"][0]["Actions"][0]["Settings"]["keep"],
        99
    );
}

#[test]
fn root_stack_edit_notifies_changed_visible_grandchild_without_recreating_it() {
    let root = tempfile::tempdir().unwrap();
    let (mut host, outer, mut events) = setup(root.path(), "stack");
    host.save_stack(&outer,json!({"Settings":{"CurrentIdx":0},"Actions":[{"UUID":crate::action_wheel::UUID,"ActionID":"wheel","Settings":{"CurrentIdx":0},"Actions":[child("one"),child("two")]}]})).unwrap();
    let parent = host.visible_slot(&outer).unwrap().clone();
    let grandchild = parent.children[0][0].children[0][0].context.clone();
    let mut raw = parent.raw.clone();
    raw["Actions"][0]["Actions"][0]["Settings"]["keep"] = json!(99);
    while events.try_recv().is_ok() {}
    host.save_stack(&outer, raw).unwrap();
    let messages = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
    assert_eq!(
        host.visible_slot(&outer).unwrap().children[0][0].children[0][0].context,
        grandchild
    );
    assert_eq!(
        messages
            .iter()
            .filter(|m| m["event"] == "didReceiveSettings"
                && m["context"] == grandchild
                && m["payload"]["settings"]["keep"] == 99)
            .count(),
        1
    );
    assert!(
        !messages
            .iter()
            .any(|m| m["event"] == "willAppear" || m["event"] == "willDisappear")
    );
}
