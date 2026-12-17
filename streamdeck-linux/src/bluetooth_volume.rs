//! Resend absolute volume directly to BlueZ, even when its cached value matches.
use anyhow::{Context, Result, ensure};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use zbus::{fdo::ManagedObjects, zvariant::OwnedObjectPath};

pub const UUID: &str = "com.deckforge.system.bluetooth-volume-sync";
const TRANSPORT: &str = "org.bluez.MediaTransport1";
// BlueZ reports the local role: the computer is the A2DP source.
const A2DP_SOURCE: &str = "0000110a-0000-1000-8000-00805f9b34fb";

fn absolute_volume(percent: f64) -> Result<u16> {
    ensure!(
        percent.is_finite() && percent >= 0.0,
        "Invalid system volume"
    );
    // Pulse's user-facing volume matches the AVRCP scale. Software boost above
    // 100% cannot be represented by the headset's 0..127 absolute-volume range.
    Ok((percent.min(100.0) * 127.0 / 100.0).round() as u16)
}

fn transport_path(objects: &ManagedObjects, device: &str) -> Result<OwnedObjectPath> {
    let mut matches = objects.iter().filter_map(|(path, interfaces)| {
        let props = interfaces.get(TRANSPORT)?;
        let target = <&zbus::zvariant::ObjectPath>::try_from(props.get("Device")?).ok()?;
        let uuid = <&str>::try_from(props.get("UUID")?).ok()?;
        let volume = u16::try_from(props.get("Volume")?).ok()?;
        let active = props
            .get("State")
            .and_then(|state| <&str>::try_from(state).ok())
            == Some("active");
        (target.as_str() == device && uuid.eq_ignore_ascii_case(A2DP_SOURCE) && volume <= 127)
            .then_some((path, active))
    });
    let (path, active) = matches.next().context(
        "Headset has no A2DP absolute-volume control; connect it in stereo playback mode",
    )?;
    let Some(second) = matches.next() else {
        return Ok(path.clone());
    };
    let mut active_paths = std::iter::once((path, active))
        .chain(std::iter::once(second))
        .chain(matches)
        .filter_map(|(path, active)| active.then_some(path));
    let ambiguous = "Headset has multiple playback transports; reconnect it before syncing";
    let path = active_paths.next().context(ambiguous)?;
    ensure!(active_paths.next().is_none(), "{ambiguous}");
    Ok(path.clone())
}

async fn cancellable_sync<T>(
    stop: &AtomicBool,
    operation: impl Future<Output = Result<T>>,
) -> Result<T> {
    tokio::select! {
        biased;
        () = crate::system_actions::wait_for_stop(stop) => anyhow::bail!("Bluetooth volume sync cancelled"),
        result = tokio::time::timeout(Duration::from_secs(3), operation) => {
            result.context("Bluetooth volume sync timed out")?
        }
    }
}

pub fn sync(stop: &AtomicBool) -> Result<String> {
    let (state, device) = crate::volume::bluetooth_target(stop)?;
    let value = absolute_volume(state.percent)?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(cancellable_sync(stop, async {
            let bus = zbus::Connection::system()
                .await
                .context("Connect to Bluetooth service")?;
            let manager = zbus::fdo::ObjectManagerProxy::builder(&bus)
                .destination("org.bluez")?
                .path("/")?
                .build()
                .await?;
            let path = transport_path(&manager.get_managed_objects().await?, &device)?;
            let transport = zbus::Proxy::new(&bus, "org.bluez", path, TRANSPORT).await?;
            ensure!(
                !stop.load(Ordering::Acquire),
                "Bluetooth volume sync cancelled"
            );
            // Do not skip equal values: resending the command is the purpose of
            // this action. Do not acquire/release PipeWire's audio transport.
            transport
                .set_property("Volume", value)
                .await
                .context("Headset rejected Bluetooth volume sync")?;
            Ok::<_, anyhow::Error>(format!(
                "Bluetooth volume sync sent to {}: {:.0}%{}",
                state.name,
                state.percent.min(100.0),
                if state.muted {
                    " (system remains muted)"
                } else {
                    ""
                }
            ))
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{OwnedValue, Str};

    #[tokio::test]
    async fn shutdown_cancels_a_pending_dbus_operation() {
        let stop = AtomicBool::new(false);
        let shutdown = async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            stop.store(true, Ordering::Release);
        };
        let (result, ()) = tokio::time::timeout(Duration::from_millis(500), async {
            tokio::join!(
                cancellable_sync::<()>(&stop, std::future::pending()),
                shutdown
            )
        })
        .await
        .unwrap();
        assert_eq!(
            result.unwrap_err().to_string(),
            "Bluetooth volume sync cancelled"
        );
    }

    #[test]
    fn action_runs_on_key_release_without_keyboard_setup() {
        use crate::system_actions::{Plan, Trigger, input_plan};
        let settings = serde_json::json!({});
        assert!(crate::system_actions::supported(UUID));
        assert_eq!(
            input_plan(UUID, "Keypad", &settings, Trigger::Down).unwrap(),
            None
        );
        assert_eq!(
            input_plan(UUID, "Keypad", &settings, Trigger::Up).unwrap(),
            Some(Plan::BluetoothVolumeSync)
        );
        assert!(input_plan(UUID, "Encoder", &settings, Trigger::Up).is_err());
    }

    #[test]
    fn maps_volume_without_boost_or_invalid_values() {
        for (percent, expected) in [
            (0.0, 0),
            (49.052, 62),
            (50.0, 64),
            (100.0, 127),
            (150.0, 127),
        ] {
            assert_eq!(absolute_volume(percent).unwrap(), expected);
        }
        for invalid in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(absolute_volume(invalid).is_err());
        }
    }

    #[test]
    fn selects_only_default_devices_volume_capable_playback_transport() {
        let device = "/org/bluez/hci0/dev_01";
        let path = OwnedObjectPath::try_from(format!("{device}/sep1/fd0")).unwrap();
        let props = [
            (
                "Device".into(),
                OwnedValue::from(zbus::zvariant::ObjectPath::try_from(device).unwrap()),
            ),
            (
                "UUID".into(),
                OwnedValue::from(Str::from(A2DP_SOURCE.to_ascii_uppercase())),
            ),
            ("Volume".into(), OwnedValue::from(62u16)),
        ]
        .into_iter()
        .collect();
        let mut objects = ManagedObjects::new();
        objects.insert(
            path.clone(),
            [(TRANSPORT.try_into().unwrap(), props)]
                .into_iter()
                .collect(),
        );
        assert_eq!(transport_path(&objects, device).unwrap(), path);
        assert!(transport_path(&objects, "/org/bluez/hci0/dev_02").is_err());
        let duplicate = objects[&path].clone();
        let second = OwnedObjectPath::try_from(format!("{device}/sep2/fd1")).unwrap();
        objects.insert(second.clone(), duplicate);
        assert!(transport_path(&objects, device).is_err());

        for (transport, state) in [(&path, "idle"), (&second, "active")] {
            objects
                .get_mut(transport)
                .unwrap()
                .get_mut(TRANSPORT)
                .unwrap()
                .insert("State".into(), OwnedValue::from(Str::from(state)));
        }
        assert_eq!(transport_path(&objects, device).unwrap(), second);
        objects
            .get_mut(&path)
            .unwrap()
            .get_mut(TRANSPORT)
            .unwrap()
            .insert("State".into(), OwnedValue::from(Str::from("active")));
        assert!(transport_path(&objects, device).is_err());
        objects.remove(&second);
        objects
            .get_mut(&path)
            .unwrap()
            .get_mut(TRANSPORT)
            .unwrap()
            .remove("Volume");
        assert!(transport_path(&objects, device).is_err());
    }
}
