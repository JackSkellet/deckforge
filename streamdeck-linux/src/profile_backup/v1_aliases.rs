//! Action UUID aliases traced from the supplied 7.6 migration table (0x140129a80).
//! Settings are opaque; only the action identity and stale Plugin metadata change.
pub(super) fn action_uuid(old: &str) -> Option<&'static str> {
    Some(match old {
        "com.elgato.controlcenter.brightnessslider" => "com.elgato.controlcenter.brightness-slider",
        "com.elgato.controlcenter.brightnessstepper" => {
            "com.elgato.controlcenter.brightness-stepper"
        }
        "com.elgato.controlcenter.colorpicker" => "com.elgato.controlcenter.color-picker",
        "com.elgato.controlcenter.lightsonoff" => "com.elgato.controlcenter.lights-on-off",
        "com.elgato.controlcenter.temperatureslider" => {
            "com.elgato.controlcenter.temperature-slider"
        }
        "com.elgato.controlcenter.temperaturestepper" => {
            "com.elgato.controlcenter.temperature-stepper"
        }
        "com.elgato.streamdeck.keys.pressactions" => "com.elgato.streamdeck.keys.logic",
        "com.elgato.streamdeck.livechat.message" => "com.elgato.youtube.chatmessage",
        "com.elgato.streamdeck.livechat.viewers" => "com.elgato.youtube.viewers",
        "com.elgato.streamdeck.obs.mixeraudio" => "com.elgato.obsstudio.mixeraudio",
        "com.elgato.streamdeck.obs.record" => "com.elgato.obsstudio.record",
        "com.elgato.streamdeck.obs.scene" => "com.elgato.obsstudio.scene",
        "com.elgato.streamdeck.obs.source" => "com.elgato.obsstudio.source",
        "com.elgato.streamdeck.obs.stream" => "com.elgato.obsstudio.stream",
        "com.elgato.streamdeck.streamlabs.alert" => "com.elgato.streamlabs.alert",
        "com.elgato.streamdeck.streamlabs.alert.mute" => "com.elgato.streamlabs.alert.mute",
        "com.elgato.streamdeck.streamlabs.alert.pause" => "com.elgato.streamlabs.alert.pause",
        "com.elgato.streamdeck.streamlabs.alert.skip" => "com.elgato.streamlabs.alert.skip",
        "com.elgato.streamdeck.streamlabs.changeprofile" => "com.elgato.streamlabs.changeprofile",
        "com.elgato.streamdeck.streamlabs.emptyjar" => "com.elgato.streamlabs.emptyjar",
        "com.elgato.streamdeck.streamlabs.playcredits" => "com.elgato.streamlabs.playcredits",
        "com.elgato.streamdeck.streamlabs.spinwheel" => "com.elgato.streamlabs.spinwheel",
        "com.elgato.streamdeck.streamlabsobs.mixeraudio" => "com.elgato.streamlabs-desktop.audio",
        "com.elgato.streamdeck.streamlabsobs.record" => "com.elgato.streamlabs-desktop.record",
        "com.elgato.streamdeck.streamlabsobs.scene" => "com.elgato.streamlabs-desktop.scene",
        "com.elgato.streamdeck.streamlabsobs.source" => "com.elgato.streamlabs-desktop.source",
        "com.elgato.streamdeck.streamlabsobs.stream" => "com.elgato.streamlabs-desktop.stream",
        "com.elgato.streamdeck.tipeeestream.playcredits" => "com.tipeeestream.actions.credits",
        "com.elgato.streamdeck.tipeeestream.sceneelement" => "com.tipeeestream.actions.scene",
        "com.elgato.streamdeck.twitch.chatmessage" => "com.elgato.twitch.chatmessage",
        "com.elgato.streamdeck.twitch.clear" => "com.elgato.twitch.clear",
        "com.elgato.streamdeck.twitch.createclip" => "com.elgato.twitch.createclip",
        "com.elgato.streamdeck.twitch.emotechat" => "com.elgato.twitch.emotechat",
        "com.elgato.streamdeck.twitch.followerschat" => "com.elgato.twitch.followerschat",
        "com.elgato.streamdeck.twitch.marker" => "com.elgato.twitch.marker",
        "com.elgato.streamdeck.twitch.openlastclip" => "com.elgato.twitch.openlastclip",
        "com.elgato.streamdeck.twitch.playad" => "com.elgato.twitch.playad",
        "com.elgato.streamdeck.twitch.slowchat" => "com.elgato.twitch.slowchat",
        "com.elgato.streamdeck.twitch.streamtitle" => "com.elgato.twitch.streamtitle",
        "com.elgato.streamdeck.twitch.subchat" => "com.elgato.twitch.subchat",
        "com.elgato.streamdeck.twitch.viewers" => "com.elgato.twitch.viewers",
        "com.elgato.streamdeck.xsplit.microphone" => "com.xsplit.streamdeck.microphone",
        "com.elgato.streamdeck.xsplit.output" => "com.xsplit.streamdeck.output",
        "com.elgato.streamdeck.xsplit.record" => "com.xsplit.streamdeck.record",
        "com.elgato.streamdeck.xsplit.scene" => "com.xsplit.streamdeck.scene",
        "com.elgato.streamdeck.xsplit.screenshot" => "com.xsplit.streamdeck.screenshot",
        "com.elgato.streamdeck.xsplit.source" => "com.xsplit.streamdeck.source",
        "com.elgato.streamdeck.xsplit.speakers" => "com.xsplit.streamdeck.speaker",
        _ => return None,
    })
}
