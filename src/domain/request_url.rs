use ::url::Url;

/// Parses a URL typed by the user. Only `http` and `https` can be sent.
pub fn parse_request_url(input: &str) -> Result<Url, String> {
    let url = Url::parse(input.trim()).map_err(|error| format!("not a valid URL: {error}"))?;
    match url.scheme() {
        "http" | "https" => Ok(url),
        other => Err(format!("only http and https URLs can be sent, not {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_http_and_https() {
        assert!(parse_request_url("http://127.0.0.1:8080/ok").is_ok());
        assert!(parse_request_url("https://example.com/path?q=1").is_ok());
    }

    #[test]
    fn trims_surrounding_whitespace() {
        let url = parse_request_url("  http://127.0.0.1:8080/ok \n").expect("valid URL");
        assert_eq!(url.as_str(), "http://127.0.0.1:8080/ok");
    }

    #[test]
    fn rejects_other_schemes_by_name() {
        let error = parse_request_url("ftp://example.com").expect_err("ftp is not sendable");
        assert!(error.contains("ftp"), "error was: {error}");
    }

    #[test]
    fn rejects_empty_input() {
        assert!(parse_request_url("").is_err());
    }
}
