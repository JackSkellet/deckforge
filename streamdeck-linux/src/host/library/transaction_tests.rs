use super::*;
fn command(host: &mut Host, request: Value) {
    apply_control(host, request).unwrap();
}

#[test]
fn failed_library_edits_preserve_graph_navigation_held_input_and_events() {
    let mut failures = Vec::new();
    for case in [
        "profile_create",
        "profile_delete",
        "profile_delete_inactive",
        "profile_select",
        "page_create",
        "page_duplicate",
        "page_delete",
        "page_move",
        "page_select",
        "folder_create",
        "folder_back",
        "slot_pin",
        "slot_pin_exclusions",
    ] {
        let root = tempfile::tempdir().unwrap();
        let mut host = crate::host::tests::fixture(root.path());
        let first_profile = host.library.active_profile.clone();
        let first_page = host.library.active_page.clone();
        let mut target = first_page.clone();
        match case {
            "profile_delete" | "profile_delete_inactive" | "profile_select" => {
                command(
                    &mut host,
                    json!({"command":"profile_create","name":"Second profile"}),
                );
                target = host.library.active_profile.clone();
                if case == "profile_select" {
                    host.select_profile(&first_profile, None).unwrap();
                }
                if case == "profile_delete_inactive" {
                    target = first_profile.clone();
                }
            }
            "page_delete" | "page_move" | "page_select" => {
                command(
                    &mut host,
                    json!({"command":"page_create","name":"Second page"}),
                );
                target = host.library.active_page.clone();
                if case == "page_select" {
                    host.select_page(&first_page, false).unwrap();
                }
            }
            "folder_back" => {
                command(
                    &mut host,
                    json!({"command":"folder_create","name":"Folder","index":2}),
                );
                let id = host
                    .slots
                    .iter()
                    .find(|s| s.uuid == OPEN_FOLDER)
                    .unwrap()
                    .settings["ProfileUUID"]
                    .as_str()
                    .unwrap()
                    .to_owned();
                host.select_page(&id, true).unwrap();
            }
            _ => {}
        }
        host.assign("Keypad", 1, "test.action").unwrap();
        let context = host
            .slots
            .iter()
            .find(|s| s.controller == "Keypad" && s.index == 1)
            .unwrap()
            .context
            .clone();
        if case == "slot_pin_exclusions" {
            command(
                &mut host,
                json!({"command":"slot_pin","context":context,"pinned":true}),
            );
        }
        let request = match case {
            "profile_create" | "page_create" | "page_duplicate" => {
                json!({"command":case,"id":target,"name":"Uncommitted"})
            }
            "profile_delete_inactive" => json!({"command":"profile_delete","id":target}),
            "profile_delete" | "profile_select" | "page_delete" | "page_select" => {
                json!({"command":case,"id":target})
            }
            "page_move" => json!({"command":case,"id":target,"direction":-1}),
            "folder_create" => json!({"command":case,"name":"Uncommitted","index":1}),
            "slot_pin" => json!({"command":case,"context":context,"pinned":true}),
            "slot_pin_exclusions" => {
                json!({"command":case,"context":context,"expected":[],"excluded_pages":[host.library.active_page]})
            }
            "folder_back" => json!({"command":case}),
            _ => unreachable!(),
        };
        host.input(InputEvent::Key {
            index: 1,
            pressed: true,
        })
        .unwrap();
        host.sync_all_devices();
        let before = serde_json::to_value(&host.library).unwrap();
        let history = host.history.snapshot();
        let held = host.held.clone();
        let canonical = host.state_path.clone();
        let saved = fs::read(&canonical).unwrap();
        let (tx, mut events) = mpsc::unbounded_channel();
        host.plugins[0].sender = Some(tx);
        host.state_path = root.path().join("blocked");
        fs::create_dir(&host.state_path).unwrap();
        let error = apply_control(&mut host, request).unwrap_err();
        assert!(
            format!("{error:#}").contains("Publish session"),
            "{case}: {error:#}"
        );
        let graph_changed = serde_json::to_value(&host.library).unwrap() != before;
        let held_changed = host.held != held;
        let history_changed = host.history.snapshot() != history;
        let lifecycle = std::iter::from_fn(|| events.try_recv().ok()).count();
        assert_eq!(fs::read(canonical).unwrap(), saved);
        if graph_changed || held_changed || history_changed || lifecycle > 0 {
            failures.push(json!({"case":case,"graph_changed":graph_changed,"held_changed":held_changed,"history_changed":history_changed,"events":lifecycle}));
        }
    }
    assert!(
        failures.is_empty(),
        "Failed edits leaked state: {failures:?}"
    );
}

#[test]
fn failed_remote_page_creation_leaves_both_device_projections_and_holds_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let mut host = crate::host::tests::fixture(root.path());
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
    let before = serde_json::to_value(&host.library).unwrap();
    let held = host.held.clone();
    let other_held = host.with_device("other", |h| Ok(h.held.clone())).unwrap();
    let records = serde_json::to_value(host.device_records()).unwrap();
    let (tx, mut events) = mpsc::unbounded_channel();
    host.plugins[0].sender = Some(tx);
    host.state_path = root.path().join("blocked");
    fs::create_dir(&host.state_path).unwrap();
    assert!(
        apply_control(
            &mut host,
            json!({"command":"page_create","device":"other","name":"Uncommitted"})
        )
        .is_err()
    );
    assert_eq!(host.device, first);
    assert_eq!(host.held, held);
    assert_eq!(
        host.with_device("other", |h| Ok(h.held.clone())).unwrap(),
        other_held
    );
    assert_eq!(serde_json::to_value(&host.library).unwrap(), before);
    assert_eq!(
        serde_json::to_value(host.device_records()).unwrap(),
        records
    );
    assert!(events.try_recv().is_err());
}

#[test]
fn successful_page_change_saves_cursor_and_releases_before_disappearance() {
    let root = tempfile::tempdir().unwrap();
    let mut host = crate::host::tests::fixture(root.path());
    let context = host.slots[0].context.clone();
    host.input(InputEvent::Key {
        index: 0,
        pressed: true,
    })
    .unwrap();
    let (tx, mut events) = mpsc::unbounded_channel();
    host.plugins[0].sender = Some(tx);
    command(
        &mut host,
        json!({"command":"page_create","name":"Committed"}),
    );
    assert!(host.held.is_empty());
    let events = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
    let release = events
        .iter()
        .position(|e| e["event"] == "keyUp" && e["context"] == context)
        .unwrap();
    let disappear = events
        .iter()
        .position(|e| e["event"] == "willDisappear" && e["context"] == context)
        .unwrap();
    assert!(release < disappear);
    let saved: Value = serde_json::from_slice(&fs::read(&host.state_path).unwrap()).unwrap();
    assert_eq!(saved["library"]["active_page"], host.library.active_page);
    assert_eq!(
        saved["library"]["cursors"][&host.library.active_profile],
        host.library.active_page
    );
    assert_eq!(
        saved["library"]["folder_paths"][&host.library.active_profile],
        json!([])
    );
}

#[test]
fn failed_first_sdk_profile_switch_keeps_graph_and_removes_uncommitted_source() {
    let root = tempfile::tempdir().unwrap();
    let mut host = crate::host::tests::fixture(root.path());
    host.plugins[0].manifest["Profiles"] =
        json!([{"Name":"bundled","DeviceType":host.model.sdk_type()}]);
    let archive = host.plugins[0].root.join("bundled.streamDeckProfile");
    let files=BTreeMap::from([("manifest.json".to_owned(),serde_json::to_vec(&json!({"Name":"Bundled fixture","Device":{"Model":host.model.profile_model()},"Controllers":[{"Type":"Keypad","Actions":{"0,0":{"UUID":"test.action","Settings":{"keep":42},"States":[{}]}}}]})).unwrap())]);
    export::write_archive(&archive, &files).unwrap();
    let original = fs::read(&archive).unwrap();
    host.persist().unwrap();
    let before = serde_json::to_value(&host.library).unwrap();
    let (tx, mut events) = mpsc::unbounded_channel();
    host.plugins[0].sender = Some(tx);
    let request = json!({"event":"switchToProfile","context":host.plugins[0].registration,"device":host.device,"payload":{"profile":"bundled"}});
    host.state_path = root.path().join("blocked");
    fs::create_dir(&host.state_path).unwrap();
    assert!(host.plugin_message(0, request).is_err());
    assert_eq!(serde_json::to_value(&host.library).unwrap(), before);
    assert!(events.try_recv().is_err());
    assert_eq!(fs::read(archive).unwrap(), original);
    assert!(
        fs::read_dir(root.path().join("sources"))
            .unwrap()
            .next()
            .is_none()
    );
}

#[test]
fn deleting_a_profile_commits_smart_cleanup_and_skips_incompatible_replacements() {
    let root = tempfile::tempdir().unwrap();
    let mut host = crate::host::tests::fixture(root.path());
    let deleted = host.library.active_profile.clone();
    let source = root.path().join("cached.streamDeckProfile");
    let files = export::build_profile_files(
        host.library.current().unwrap(),
        &host.library.active_page,
        &HashMap::new(),
    )
    .unwrap();
    export::write_archive(&source, &files).unwrap();
    host.profile_assets
        .insert(source.clone(), profile::load_bundle(&source).unwrap());
    host.library.current_mut().unwrap().source = Some(source.clone());
    let foreign = native_profile("Foreign layout", &host.device, Model::Mini);
    let foreign_id = foreign.id.clone();
    host.library.profiles.push(foreign);
    let request = json!({"command":"profile_delete","id":deleted});
    assert!(host.library_command(&request).is_err());
    let replacement = native_profile("Replacement", &host.device, host.model);
    let replacement_id = replacement.id.clone();
    host.library.profiles.push(replacement);
    let smart: smart_profiles::Config = serde_json::from_value(json!({
        "enabled": true, "fallback": deleted, "bindings": {
            deleted.clone(): {"kind":"window_class","value":"Editor"}
        }
    }))
    .unwrap();
    host.smart_profiles
        .insert(host.scope.clone(), smart.clone());

    let canonical = host.state_path.clone();
    host.state_path = root.path().join("blocked");
    fs::create_dir(&host.state_path).unwrap();
    assert!(host.library_command(&request).is_err());
    assert_eq!(host.smart_config(), smart);
    assert_eq!(host.library.active_profile, deleted);
    assert!(host.profile_assets.contains_key(&source));
    host.state_path = canonical;
    host.library_command(&request).unwrap();
    let saved: Saved = serde_json::from_slice(&fs::read(&host.state_path).unwrap()).unwrap();
    let graph = saved.library.unwrap();
    assert_eq!(graph.active_profile, replacement_id);
    assert!(
        graph
            .profiles
            .iter()
            .any(|profile| profile.id == foreign_id)
    );
    assert!(saved.smart_profiles[&host.scope].fallback.is_none());
    assert!(saved.smart_profiles[&host.scope].bindings.is_empty());
    assert!(!host.profile_assets.contains_key(&source));
    assert!(source.is_file());
}

#[test]
fn page_delete_prunes_folder_links_inside_nested_containers() {
    let root = tempfile::tempdir().unwrap();
    let mut host = crate::host::tests::fixture(root.path());
    let first = host.library.active_page.clone();
    host.library_command(&json!({"command":"page_create","name":"Deleted page"}))
        .unwrap();
    let page = host.library.active_page.clone();
    host.select_page(&first, false).unwrap();
    let mut slot = host.slots[0].clone();
    slot.uuid = crate::action_trigger::UUID.into();
    slot.raw = json!({"Actions":[{
        "UUID":crate::multi::ROUTINE,"ActionID":"inner","Actions":[{"Actions":[
            {"UUID":OPEN_FOLDER,"ActionID":"gone","Settings":{"ProfileUUID":page}},
            {"UUID":"test.action","ActionID":"kept","Settings":{"preserved":true}}
        ]}]
    }]});
    slot.hydrate_children(&host.actions).unwrap();
    let kept = slot.children[0][0].children[0][1].context.clone();
    host.store_slot(slot);
    host.library_command(&json!({"command":"page_delete","id":page}))
        .unwrap();
    let inner = &host.slots[0].children[0][0];
    assert_eq!(inner.children[0].len(), 1);
    assert_eq!(inner.children[0][0].context, kept);
    assert_eq!(
        inner.raw["Actions"][0]["Actions"][0]["Settings"]["preserved"],
        true
    );
    assert_eq!(
        inner.raw["Actions"][0]["Actions"].as_array().unwrap().len(),
        1
    );
}

#[test]
fn profile_preparation_rejects_out_of_bounds_action_state() {
    let root = tempfile::tempdir().unwrap();
    let mut host = crate::host::tests::fixture(root.path());
    let bytes = serde_json::to_vec(&json!({"Name":"Bound check","Actions":{"0,0":{
        "UUID":"test.action","State":u64::MAX,"States":[{}]
    }}}))
    .unwrap();
    let bundle = profile::parse_selected_bundle(
        std::sync::Arc::new(std::collections::BTreeMap::from([(
            "manifest.json".into(),
            bytes,
        )])),
        "manifest.json",
        None,
    )
    .unwrap();
    let error = host.prepare_bundle(bundle, None, false).err().unwrap();
    assert!(
        error
            .to_string()
            .contains("Action state index exceeds limit")
    );
    assert_eq!(
        fs::read_dir(root.path().join("sources")).unwrap().count(),
        0
    );
}
