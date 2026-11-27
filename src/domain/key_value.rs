use super::Header;

/// One editable row in a headers or params table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyValueRow {
    pub enabled: bool,
    pub key: String,
    pub value: String,
}

impl KeyValueRow {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            enabled: true,
            key: key.into(),
            value: value.into(),
        }
    }
}

/// Headers that will be sent: enabled rows with a non-blank name.
pub fn enabled_headers(rows: &[KeyValueRow]) -> Vec<Header> {
    rows.iter()
        .filter(|row| row.enabled && !row.key.trim().is_empty())
        .map(|row| Header {
            name: row.key.trim().to_owned(),
            value: row.value.trim().to_owned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_enabled_named_rows_become_headers() {
        let mut disabled = KeyValueRow::new("X-Off", "1");
        disabled.enabled = false;
        let rows = vec![
            KeyValueRow::new("Accept", "application/json"),
            disabled,
            KeyValueRow::new("   ", "ignored"),
        ];

        let headers = enabled_headers(&rows);

        assert_eq!(headers.len(), 1);
        assert_eq!(headers[0].name, "Accept");
        assert_eq!(headers[0].value, "application/json");
    }

    #[test]
    fn names_and_values_are_trimmed() {
        let headers = enabled_headers(&[KeyValueRow::new(" X-A ", "  v ")]);
        assert_eq!(headers[0].name, "X-A");
        assert_eq!(headers[0].value, "v");
    }
}
