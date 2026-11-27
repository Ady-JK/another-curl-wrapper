/// Short name for a request, taken from the path of the URL text: `/ok` for
/// `http://127.0.0.1:8080/ok?x=1`. Empty input is `Untitled`; a bare host is `/`.
pub fn request_path(url_text: &str) -> String {
    let trimmed = url_text.trim();
    if trimmed.is_empty() {
        return "Untitled".to_owned();
    }

    let after_scheme = trimmed.split_once("://").map_or(trimmed, |(_, rest)| rest);
    match after_scheme.find('/') {
        None => "/".to_owned(),
        Some(start) => {
            let path = &after_scheme[start..];
            let end = path.find(['?', '#']).unwrap_or(path.len());
            path[..end].to_owned()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_path_without_query_or_fragment() {
        assert_eq!(request_path("http://127.0.0.1:8080/ok?x=1"), "/ok");
        assert_eq!(request_path("https://h/a/b#frag"), "/a/b");
    }

    #[test]
    fn a_bare_host_is_the_root() {
        assert_eq!(request_path("http://example.com"), "/");
    }

    #[test]
    fn works_without_a_scheme() {
        assert_eq!(request_path("localhost:8080/a/b"), "/a/b");
    }

    #[test]
    fn empty_input_is_untitled() {
        assert_eq!(request_path("   "), "Untitled");
    }
}
