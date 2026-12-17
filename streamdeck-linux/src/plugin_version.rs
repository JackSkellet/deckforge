//! Numeric Stream Deck manifest versions, padded to four components.
pub fn comparison(old: &str, new: &str) -> &'static str {
    fn parts(value: &str) -> Option<[u32; 4]> {
        let fields: Vec<_> = value.split('.').collect();
        if fields.is_empty() || fields.len() > 4 {
            return None;
        }
        let mut result = [0; 4];
        for (index, field) in fields.iter().enumerate() {
            result[index] = field.parse().ok()?;
        }
        Some(result)
    }
    match (parts(old), parts(new)) {
        (Some(a), Some(b)) if b > a => "upgrade",
        (Some(a), Some(b)) if b < a => "downgrade",
        (Some(_), Some(_)) => "same",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_versions_pad_without_lexical_ordering() {
        assert_eq!(comparison("1.3.0.0", "1.3"), "same");
        assert_eq!(comparison("1.9", "1.10"), "upgrade");
        assert_eq!(comparison("2.0", "1.99.99.99"), "downgrade");
        for bad in ["", "1..2", "1.2.3.4.5", "1beta", "4294967296"] {
            assert_eq!(comparison(bad, "1"), "unknown");
        }
    }
}
