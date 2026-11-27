//! A deliberately small POSIX command tokenizer, without evaluation.

pub(super) fn words(input: &str) -> Result<Vec<String>, String> {
    if input.contains('\0') {
        return Err("NUL bytes are not supported in imported commands.".into());
    }
    let mut chars = input.chars().peekable();
    let mut result = Vec::new();
    let mut word = String::new();
    let mut started = false;
    let mut quote = None;
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some('\''), '\'') | (Some('"'), '"') => quote = None,
            (Some('\''), _) => word.push(c),
            (_, '\\') => {
                let next = chars.next().ok_or("Incomplete escape in cURL command.")?;
                if next != '\n' {
                    if quote == Some('"') && !matches!(next, '$' | '`' | '"' | '\\') {
                        word.push('\\');
                    }
                    word.push(next);
                    started = true;
                }
            }
            (_, '$' | '`') => {
                return Err(
                    "Shell expansion is not supported. Use literal values in single quotes.".into(),
                );
            }
            (Some('"'), _) => word.push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                started = true;
            }
            (None, ';' | '|' | '&' | '<' | '>' | '(' | ')') => {
                return Err(
                    "Shell operators are not supported. Import one quoted cURL request.".into(),
                );
            }
            (None, _) if c.is_whitespace() => {
                if started {
                    result.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            _ => {
                started = true;
                word.push(c);
            }
        }
    }
    if quote.is_some() {
        return Err("Unclosed quote in cURL command.".into());
    }
    if started {
        result.push(word);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn handles_browser_style_quotes_continuations_and_empty_values() {
        assert_eq!(
            words("curl 'http://127.0.0.1/?a=1&b=2' \\\n -H \"X-Name: two words\" --data ''")
                .unwrap(),
            [
                "curl",
                "http://127.0.0.1/?a=1&b=2",
                "-H",
                "X-Name: two words",
                "--data",
                ""
            ]
        );
    }

    #[test]
    fn preserves_posix_embedded_quotes_unicode_and_literal_dollars() {
        assert_eq!(
            words(r#"curl --data 'it'\''s $5 ☕'"#).unwrap()[2],
            "it's $5 ☕"
        );
        assert_eq!(
            words(r#"curl --data "a\qb\"c\$d""#).unwrap()[2],
            "a\\qb\"c$d"
        );
    }

    #[test]
    fn rejects_evaluation_operators_bad_quotes_and_nuls_without_echoing_input() {
        for command in [
            "curl $PRIVATE_VALUE",
            "curl \"$(private-command)\"",
            "curl `private-command`",
            "curl x; private-command",
            "curl x | private-command",
            "curl x && private-command",
            "curl <private-file",
            "curl >private-file",
            "curl (private-command)",
            "curl 'PRIVATE_VALUE",
            "curl PRIVATE_VALUE\\",
            "curl PRIVATE_VALUE\0",
        ] {
            let error = words(command).expect_err("reject shell evaluation or malformed input");
            assert!(!error.contains("PRIVATE_VALUE"));
            assert!(!error.contains("private-"));
        }
    }
}
