//! Application-wide title defaults. Per-action inheritance is resolved by the host.
use crate::appearance::TitleStyle;
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct DialStyle {
    pub show_title: bool,
    pub title_color: String,
}
impl Default for DialStyle {
    fn default() -> Self {
        Self {
            show_title: true,
            title_color: "#ffffff".into(),
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Preferences {
    pub keys: TitleStyle,
    pub dials: DialStyle,
}
impl Preferences {
    pub fn validate(&self) -> Result<()> {
        self.keys.validate()?;
        TitleStyle {
            show_title: self.dials.show_title,
            title_color: self.dials.title_color.clone(),
            ..TitleStyle::default()
        }
        .validate()
    }
}
pub const STYLE_FIELDS: [&str; 8] = [
    "FontFamily",
    "FontSize",
    "FontStyle",
    "FontUnderline",
    "ShowTitle",
    "TitleAlignment",
    "TitleColor",
    "OutlineThickness",
];
pub fn has_style(state: &serde_json::Value) -> bool {
    STYLE_FIELDS.iter().any(|key| state.get(*key).is_some())
}
pub fn remove_style(state: &mut serde_json::Value) {
    if let Some(object) = state.as_object_mut() {
        for key in STYLE_FIELDS {
            object.remove(key);
        }
    }
}
pub fn materialized(state: &serde_json::Value, defaults: &TitleStyle) -> Result<TitleStyle> {
    let mut merged = serde_json::json!({});
    defaults.write_state(&mut merged)?;
    for key in STYLE_FIELDS {
        if let Some(value) = state.get(key) {
            merged[key] = value.clone();
        }
    }
    TitleStyle::from_state(&merged)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_preserve_existing_linux_style_and_round_trip() {
        let defaults = Preferences::default();
        assert_eq!(defaults.keys, TitleStyle::default());
        defaults.validate().unwrap();
        let value = serde_json::to_value(&defaults).unwrap();
        assert_eq!(value["dials"]["showTitle"], true);
        assert_eq!(
            serde_json::from_value::<Preferences>(value).unwrap(),
            defaults
        );
    }
    #[test]
    fn key_and_dial_values_are_validated_before_application() {
        let mut value = Preferences::default();
        value.keys.font_size = 97.;
        assert!(value.validate().is_err());
        value.keys.font_size = 23.;
        value.dials.title_color = "not a color".into();
        assert!(value.validate().is_err());
        value.dials.title_color = "#abcdef".into();
        value.validate().unwrap();
        assert!(serde_json::from_str::<Preferences>(r#"{"unknown":true}"#).is_err());
    }
}
