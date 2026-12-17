//! Independent SVG artwork; downloaded images arrive as normalized embedded PNGs.
fn escaped(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(20)
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn svg(value: Option<f64>, maximum: f64, vertical: bool, muted: bool, label: &str) -> String {
    let maximum = if maximum.is_finite() && maximum > 0.0 {
        maximum
    } else {
        100.0
    };
    let value = value
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, maximum));
    let ratio = value.unwrap_or(0.0) / maximum;
    let color = if muted { "#ed998e" } else { "#8ae0c7" };
    let number = value
        .map(|v| format!("{v:.0}%"))
        .unwrap_or_else(|| "--".into());
    let meter = if vertical {
        format!(
            r##"<rect x="114" y="46" width="10" height="76" rx="5" fill="#394052"/><rect x="114" y="{:.2}" width="10" height="{:.2}" rx="5" fill="{color}"/>"##,
            122.0 - 76.0 * ratio,
            76.0 * ratio
        )
    } else {
        format!(
            r##"<rect x="16" y="94" width="112" height="10" rx="5" fill="#394052"/><rect x="16" y="94" width="{:.2}" height="10" rx="5" fill="{color}"/>"##,
            112.0 * ratio
        )
    };
    let note = if muted {
        "Muted"
    } else if value.is_none() {
        "Unavailable"
    } else {
        ""
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 144 144"><rect width="144" height="144" rx="16" fill="#171b24"/><text x="72" y="27" text-anchor="middle" font-family="sans-serif" font-size="14" fill="#dce3ef">{}</text><text x="{}" y="74" text-anchor="middle" font-family="sans-serif" font-size="28" fill="{color}">{number}</text>{meter}<text x="72" y="134" text-anchor="middle" font-family="sans-serif" font-size="12" fill="#dce3ef">{note}</text></svg>"##,
        escaped(label),
        if vertical { 60 } else { 72 }
    )
}

pub fn fader(value: Option<f64>, maximum: f64, vertical: bool, muted: bool, label: &str) -> String {
    use std::fmt::Write;
    let mut uri = String::from("data:image/svg+xml,");
    for byte in svg(value, maximum, vertical, muted, label).bytes() {
        write!(&mut uri, "%{byte:02X}").unwrap();
    }
    uri
}

fn is_png_uri(image: &&str) -> bool {
    image
        .strip_prefix("data:image/png;base64,")
        .is_some_and(|encoded| {
            !encoded.is_empty()
                && encoded
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='))
        })
}

pub struct Portrait<'a> {
    pub name: &'a str,
    pub image: Option<&'a str>,
    pub speaking: bool,
    pub muted: bool,
    pub deafened: bool,
}
/// Original 144px layout geometry; glyphs and colors are independently drawn.
pub fn voice_activity(people: &[Portrait<'_>], count: usize) -> String {
    let people = &people[..people.len().min(3)];
    let (scale, positions): (f64, Vec<(f64, f64)>) = match people.len() {
        0 | 1 => (120.0, vec![(12.0, 12.0)]),
        2 => (86.4, vec![(0.0, 28.8), (57.6, 28.8)]),
        _ => (72.0, vec![(0.0, 36.0), (36.0, 36.0), (72.0, 36.0)]),
    };
    let mut body = String::from(r##"<rect width="144" height="144" rx="16" fill="#171b24"/>"##);
    for (index, person) in people.iter().enumerate().rev() {
        let (x, y) = positions[index];
        let radius = scale / 2.0 - 3.0;
        let cx = x + scale / 2.0;
        let cy = y + scale / 2.0;
        let border = if person.speaking && !person.muted && !person.deafened {
            "#8ae0c7"
        } else {
            "#596174"
        };
        body.push_str(&format!(r##"<defs><clipPath id="face{index}"><circle cx="{cx}" cy="{cy}" r="{radius}"/></clipPath></defs><circle cx="{cx}" cy="{cy}" r="{}" fill="#394052" stroke="{border}" stroke-width="4"/>"##,radius+1.0));
        if let Some(image) = person.image.filter(is_png_uri) {
            body.push_str(&format!(r##"<image href="{image}" x="{x}" y="{y}" width="{scale}" height="{scale}" clip-path="url(#face{index})"/>"##));
        } else {
            let initial = escaped(&person.name.chars().next().unwrap_or('?').to_string());
            body.push_str(&format!(r##"<text x="{cx}" y="{}" text-anchor="middle" font-family="sans-serif" font-size="{}" fill="#dce3ef">{initial}</text>"##,cy+scale*0.12,scale*0.38));
        }
        if person.muted || person.deafened {
            let label = if person.deafened { "D" } else { "M" };
            let bx = cx + scale * 0.24;
            let by = cy + scale * 0.24;
            body.push_str(&format!(r##"<circle cx="{bx}" cy="{by}" r="12" fill="#c34848"/><text x="{bx}" y="{}" text-anchor="middle" font-family="sans-serif" font-weight="bold" font-size="14" fill="white">{label}</text>"##,by+5.0));
        }
    }
    if people.is_empty() {
        body.push_str(r##"<circle cx="72" cy="66" r="24" fill="#394052"/><path d="M43 113a29 29 0 0 1 58 0" fill="#394052"/>"##);
    }
    body.push_str(&format!(r##"<rect x="98" y="119" width="42" height="22" rx="10" fill="#171b24"/><text x="119" y="135" text-anchor="middle" font-family="sans-serif" font-size="14" fill="#dce3ef">{count}</text>"##));
    data_uri(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 144 144">{body}</svg>"##
    ))
}
/// Independent server icon composition with optional, truthful count badges.
pub fn server_stats(
    name: &str,
    image: Option<&str>,
    messages: Option<u64>,
    users: Option<(&str, Option<u64>)>,
) -> String {
    let mut body = String::from(r##"<rect width="144" height="144" rx="16" fill="#171b24"/>"##);
    if let Some(image) = image.filter(is_png_uri) {
        body.push_str(&format!(r##"<defs><clipPath id="server"><circle cx="72" cy="54" r="48"/></clipPath></defs><image href="{image}" x="24" y="6" width="96" height="96" clip-path="url(#server)"/>"##));
    } else {
        let initials: String = name
            .split_whitespace()
            .take(2)
            .filter_map(|word| word.chars().next())
            .collect();
        body.push_str(&format!(r##"<circle cx="72" cy="54" r="48" fill="#394052"/><text x="72" y="67" text-anchor="middle" font-family="sans-serif" font-size="36" fill="#dce3ef">{}</text>"##,escaped(if initials.is_empty(){"?"}else{&initials})));
    }
    let mut badges = Vec::new();
    if let Some(messages) = messages {
        badges.push(("Messages", Some(messages)));
    }
    if let Some(users) = users {
        badges.push(users);
    }
    if badges.is_empty() {
        body.push_str(&format!(r##"<text x="72" y="132" text-anchor="middle" font-family="sans-serif" font-size="12" fill="#dce3ef">{}</text>"##,escaped(name)));
    } else {
        let width = if badges.len() == 1 { 128.0 } else { 62.0 };
        for (index, (label, count)) in badges.iter().enumerate() {
            let x = 8.0 + index as f64 * 66.0;
            let center = x + width / 2.0;
            let text = count.map(|n| n.to_string()).unwrap_or_else(|| "?".into());
            let size = (width / ((text.len().max(1) as f64) * 0.65)).min(18.0);
            let description = if count.is_none() {
                format!("{label} unavailable")
            } else {
                format!("{label}: {text}")
            };
            body.push_str(&format!(r##"<g><title>{}</title><rect x="{x}" y="106" width="{width}" height="34" rx="7" fill="#252c3b"/><text x="{center}" y="117" text-anchor="middle" font-family="sans-serif" font-size="9" fill="#abb4c6">{}</text><text x="{center}" y="136" text-anchor="middle" font-family="sans-serif" font-size="{size}" fill="#dce3ef">{text}</text></g>"##,escaped(&description),escaped(label)));
        }
    }
    data_uri(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 144 144">{body}</svg>"##
    ))
}
fn data_uri(svg: &str) -> String {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renderers_embed_only_png_data_attributes() {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        let png = "data:image/png;base64,AA+/=";
        for (image, allowed) in [
            (png, true),
            ("data:image/png;base64,", false),
            ("data:image/png;base64,AA\" onload=\"injected", false),
            ("https://example.org/avatar.png", false),
        ] {
            let portrait = Portrait {
                name: "User",
                image: Some(image),
                speaking: false,
                muted: false,
                deafened: false,
            };
            for output in [
                voice_activity(&[portrait], 1),
                server_stats("Server", Some(image), None, None),
            ] {
                let (_, encoded) = output.split_once(',').unwrap();
                let svg = String::from_utf8(STANDARD.decode(encoded).unwrap()).unwrap();
                assert_eq!(svg.contains("<image href="), allowed);
                assert_eq!(svg.contains(png), allowed);
                assert!(!svg.contains("onload"));
            }
        }
    }

    #[test]
    fn orientations_and_ranges_are_visible_in_geometry() {
        assert!(svg(Some(50.0), 100.0, false, false, "Volume").contains("width=\"56.00\""));
        let vertical = svg(Some(100.0), 200.0, true, false, "Volume");
        assert!(vertical.contains("y=\"84.00\"") && vertical.contains("height=\"38.00\""));
        assert!(svg(Some(900.0), 200.0, false, false, "Volume").contains(">200%</text>"));
        assert!(svg(Some(-1.0), 200.0, false, false, "Volume").contains("width=\"0.00\""));
    }
    #[test]
    fn unavailable_mute_and_escaped_labels_do_not_invent_volume_or_markup() {
        let text = svg(Some(f64::NAN), 100.0, false, false, "<user>&");
        assert!(
            text.contains("&lt;user&gt;&amp;")
                && text.contains("Unavailable")
                && text.contains(">--</text>")
        );
        let text = svg(Some(75.0), 100.0, false, true, "Volume");
        assert!(text.contains("Muted") && text.contains(">75%</text>"));
        let uri = fader(Some(1.0), 100.0, false, false, "Volume");
        assert!(uri.starts_with("data:image/svg+xml,%3C%73%76%67"));
    }
}
