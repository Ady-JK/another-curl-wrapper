//! Explicit request formatting rejects duplicate keys rather than discarding data.
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use std::{collections::HashSet, fmt};
struct UniqueJson;
impl<'de> Deserialize<'de> for UniqueJson {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        d.deserialize_any(UniqueVisitor)
    }
}
struct UniqueVisitor;
impl<'de> Visitor<'de> for UniqueVisitor {
    type Value = UniqueJson;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("JSON without duplicate object keys")
    }
    fn visit_unit<E: de::Error>(self) -> Result<UniqueJson, E> {
        Ok(UniqueJson)
    }
    fn visit_bool<E: de::Error>(self, _: bool) -> Result<UniqueJson, E> {
        Ok(UniqueJson)
    }
    fn visit_i64<E: de::Error>(self, _: i64) -> Result<UniqueJson, E> {
        Ok(UniqueJson)
    }
    fn visit_u64<E: de::Error>(self, _: u64) -> Result<UniqueJson, E> {
        Ok(UniqueJson)
    }
    fn visit_f64<E: de::Error>(self, _: f64) -> Result<UniqueJson, E> {
        Ok(UniqueJson)
    }
    fn visit_str<E: de::Error>(self, _: &str) -> Result<UniqueJson, E> {
        Ok(UniqueJson)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<UniqueJson, A::Error> {
        while seq.next_element::<UniqueJson>()?.is_some() {}
        Ok(UniqueJson)
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<UniqueJson, A::Error> {
        let mut keys = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !keys.insert(key) {
                return Err(de::Error::custom(
                    "duplicate object key; body left unchanged",
                ));
            }
            map.next_value::<UniqueJson>()?;
        }
        Ok(UniqueJson)
    }
}
pub fn format_request_json(body: &str) -> Result<String, String> {
    if body.len() > super::MAX_PRETTY_BYTES {
        return Err("Formatting supports JSON up to 2 MiB. The body is unchanged.".into());
    }
    serde_json::from_str::<UniqueJson>(body).map_err(|e| {
        format!(
            "Cannot format JSON at line {}, column {}: {}",
            e.line(),
            e.column(),
            if e.to_string().contains("duplicate object key") {
                "duplicate object key"
            } else {
                "invalid JSON"
            }
        )
    })?;
    indent_json(body)
        .ok_or_else(|| "Formatted JSON exceeds the 2 MiB budget. The body is unchanged.".into())
}
// Format validated JSON lexically: strings, escapes, keys and number lexemes remain data.
fn indent_json(body: &str) -> Option<String> {
    fn append(out: &mut String, text: &str) -> Option<()> {
        if out.len().saturating_add(text.len()) > super::MAX_PRETTY_BYTES {
            return None;
        }
        out.push_str(text);
        Some(())
    }
    fn newline(out: &mut String, depth: usize) -> Option<()> {
        append(out, "\n")?;
        for _ in 0..depth * 2 {
            append(out, " ")?;
        }
        Some(())
    }
    let mut out = String::with_capacity(body.len().min(256 * 1024));
    let mut chars = body.chars().peekable();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let mut last = None;
    while let Some(c) = chars.next() {
        let mut buffer = [0u8; 4];
        let text = c.encode_utf8(&mut buffer);
        if in_string {
            append(&mut out, text)?;
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                append(&mut out, text)?;
            }
            '{' | '[' => {
                append(&mut out, text)?;
                depth += 1;
                let close = if c == '{' { '}' } else { ']' };
                if chars.clone().find(|c| !c.is_whitespace()) != Some(close) {
                    newline(&mut out, depth)?;
                }
            }
            '}' | ']' => {
                depth = depth.checked_sub(1)?;
                let open = if c == '}' { '{' } else { '[' };
                if last != Some(open) {
                    newline(&mut out, depth)?;
                }
                append(&mut out, text)?;
            }
            ',' => {
                append(&mut out, ",")?;
                newline(&mut out, depth)?;
            }
            ':' => append(&mut out, ": ")?,
            c if c.is_whitespace() => continue,
            _ => append(&mut out, text)?,
        }
        last = Some(c);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formatting_preserves_order_number_text_and_template_strings() {
        let source = r#"{"z":129.00,"a":"{{token}}","n":123456789012345678901234567890}"#;
        let formatted = format_request_json(source).unwrap();
        assert!(formatted.find("\"z\"").unwrap() < formatted.find("\"a\"").unwrap());
        assert!(
            formatted.contains("129.00")
                && formatted.contains("{{token}}")
                && formatted.contains("123456789012345678901234567890")
        );
    }
    #[test]
    fn invalid_duplicate_and_oversized_input_are_never_replaced() {
        for body in [
            "{bad}".into(),
            r#"{"a":1,"a":2}"#.into(),
            r#"{"a":[{"x":1,"x":2}]}"#.into(),
            " ".repeat(super::super::MAX_PRETTY_BYTES + 1),
        ] {
            let before = body.clone();
            assert!(format_request_json(&body).is_err());
            assert_eq!(body, before);
        }
    }
}

#[cfg(test)]
mod preservation_tests {
    use super::*;
    #[test]
    fn reserved_looking_keys_and_string_escapes_remain_data() {
        let source = r#"{"$serde_json::private::Number":"123","path":"a\/b","a":{}}"#;
        let formatted = format_request_json(source).unwrap();
        assert!(formatted.contains(r#""$serde_json::private::Number""#));
        assert!(formatted.contains(r#""a\/b""#));
    }
}

#[cfg(test)]
mod shape_tests {
    use super::*;
    #[test]
    fn formatting_is_idempotent_for_scalars_empty_containers_and_escaped_strings() {
        for source in [
            " true ",
            "null",
            "[]",
            "{}",
            r#"[1,{},[],false,"a,b:{x}"]"#,
            r#"{"quote":"a\"b","unicode":"字体","escape":"\\"}"#,
        ] {
            let shown = format_request_json(source).unwrap();
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(source).unwrap(),
                serde_json::from_str::<serde_json::Value>(&shown).unwrap()
            );
            assert_eq!(format_request_json(&shown).unwrap(), shown);
        }
    }
    #[test]
    fn formatted_output_has_an_independent_size_bound() {
        let source = format!(
            "{}{}0{}",
            "[".repeat(100),
            "0,".repeat(12000),
            "]".repeat(100)
        );
        assert!(source.len() < super::super::MAX_PRETTY_BYTES);
        assert!(format_request_json(&source).is_err());
    }
}
