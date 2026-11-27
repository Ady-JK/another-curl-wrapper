use crate::domain::{Auth, Header, Method, RequestSpec, parse_request_url, parse_timeout};

/// Import settings travel with the request; importing never sends it.
pub struct ImportedRequest {
    pub request: RequestSpec,
    pub follow_redirects: bool,
}

impl std::fmt::Debug for ImportedRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ImportedRequest(<hidden>)")
    }
}

/// Parses a supported subset of POSIX cURL syntax. Unknown options fail closed:
/// silently discarding one could send a different request than the user expects.
pub fn from_curl(input: &str) -> Result<ImportedRequest, String> {
    if input.len() > 1024 * 1024 {
        return Err("cURL imports are limited to 1 MiB of text.".into());
    }
    let words = super::shell::words(input)?;
    if words.first().map(String::as_str) != Some("curl") {
        return Err("Paste a command starting with curl.".into());
    }
    let mut state = State::default();
    let mut args = words.iter().skip(1);
    let mut positional_only = false;
    while let Some(arg) = args.next() {
        if !positional_only && arg == "--" {
            positional_only = true;
        } else if !positional_only && arg.starts_with("--") {
            let (flag, attached) = arg
                .split_once('=')
                .map_or((arg.as_str(), None), |(k, v)| (k, Some(v)));
            if let Some(short) = long_option(flag) {
                let value = attached
                    .or_else(|| args.next().map(String::as_str))
                    .ok_or("A cURL option is missing its value.")?;
                state.value(short, value)?;
            } else if attached.is_some() {
                return Err("Unsupported cURL option. No request was imported.".into());
            } else {
                state.flag(flag)?;
            }
        } else if !positional_only && arg.starts_with('-') {
            let mut flags = arg[1..].char_indices().peekable();
            if flags.peek().is_none() {
                return Err("Unexpected standalone dash in cURL command.".into());
            }
            while let Some((index, flag)) = flags.next() {
                if matches!(flag, 'X' | 'H' | 'd' | 'u' | 'b' | 'A' | 'e' | 'm') {
                    let rest = &arg[1 + index + flag.len_utf8()..];
                    let value = if rest.is_empty() {
                        args.next()
                            .map(String::as_str)
                            .ok_or("A cURL option is missing its value.")?
                    } else {
                        rest
                    };
                    state.value(flag, value)?;
                    break;
                }
                state.flag(match flag {
                    'k' => "--insecure",
                    'L' => "--location",
                    'I' => "--head",
                    'G' => "--get",
                    's' => "--silent",
                    'S' => "--show-error",
                    _ => return Err("Unsupported cURL option. No request was imported.".into()),
                })?;
            }
        } else {
            state.set_url(arg)?;
        }
    }
    state.finish()
}

fn long_option(flag: &str) -> Option<char> {
    Some(match flag {
        "--url" => 'U',
        "--request" => 'X',
        "--header" => 'H',
        "--data" | "--data-ascii" => 'd',
        "--data-raw" => 'r',
        "--data-binary" => 'B',
        "--json" => 'j',
        "--user" => 'u',
        "--cookie" => 'b',
        "--user-agent" => 'A',
        "--referer" => 'e',
        "--max-time" => 'm',
        _ => return None,
    })
}

#[derive(Default)]
struct State {
    url: Option<String>,
    method: Option<Method>,
    head: bool,
    get: bool,
    insecure: bool,
    follow: bool,
    compressed: bool,
    headers: Vec<Header>,
    data: Option<String>,
    json: bool,
    timeout: Option<std::time::Duration>,
    auth: Option<Auth>,
}

impl State {
    fn set_url(&mut self, value: &str) -> Result<(), String> {
        if self.url.is_some() {
            return Err("Import one URL at a time.".into());
        }
        if value.contains(['{', '}']) {
            return Err("URL globbing is not supported. Import one concrete URL.".into());
        }
        let remainder = value.split_once("://").map_or(value, |(_, rest)| rest);
        let resource = remainder
            .find(['/', '?', '#'])
            .map_or("", |i| &remainder[i..]);
        if resource.contains(['[', ']']) {
            return Err("URL range globbing is not supported. Import one concrete URL.".into());
        }
        self.url = Some(value.to_owned());
        Ok(())
    }

    fn flag(&mut self, flag: &str) -> Result<(), String> {
        match flag {
            "--insecure" => self.insecure = true,
            "--location" => self.follow = true,
            "--head" => self.head = true,
            "--get" => self.get = true,
            "--silent" | "--show-error" => {}
            "--compressed" => self.compressed = true,
            _ => return Err("Unsupported cURL option. No request was imported.".into()),
        }
        Ok(())
    }

    fn value(&mut self, flag: char, value: &str) -> Result<(), String> {
        match flag {
            'U' => self.set_url(value)?,
            'X' => {
                self.method =
                    Some(Method::parse(value).ok_or("Unsupported HTTP method in cURL command.")?)
            }
            'H' => {
                let (name, value) = value.split_once(':').ok_or(
                    "Headers must use Name: value syntax; header files are not supported.",
                )?;
                let name = name.trim();
                if value.trim().is_empty() {
                    return Err(
                        "Empty-header suppression is not supported by this importer.".into(),
                    );
                }
                if name.is_empty()
                    || !name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
                    || value.bytes().any(|b| b == 127 || (b < 32 && b != b'\t'))
                {
                    return Err("Invalid header name or value in cURL command.".into());
                }
                self.headers.push(Header {
                    name: name.into(),
                    value: value.trim().into(),
                });
            }
            'd' | 'r' | 'B' | 'j' => {
                if flag != 'r' && value.starts_with('@') {
                    return Err("File and stdin input are not supported. Paste a literal body with --data-raw.".into());
                }
                let json = flag == 'j';
                if self.data.is_some() && self.json != json {
                    return Err("Mixing --json with other body options is not supported.".into());
                }
                self.json = json;
                match &mut self.data {
                    Some(data) => {
                        if !json {
                            data.push('&');
                        }
                        data.push_str(value);
                    }
                    None => self.data = Some(value.into()),
                }
            }
            'u' => {
                let (username, password) = value.split_once(':').ok_or(
                    "Use --user with an explicit user:password pair; prompting is not supported.",
                )?;
                self.auth = Some(Auth::Basic {
                    username: username.into(),
                    password: password.into(),
                });
            }
            'b' if !value.contains('=') => {
                return Err(
                    "Cookie files are not supported. Use an explicit name=value cookie.".into(),
                );
            }
            'b' | 'A' | 'e' => self.value(
                'H',
                &format!(
                    "{}: {value}",
                    match flag {
                        'b' => "Cookie",
                        'A' => "User-Agent",
                        _ => "Referer",
                    }
                ),
            )?,
            'm' => {
                self.timeout = Some(
                    parse_timeout(value)
                        .map_err(|_| "Imported timeout must be between 0.1 and 300 seconds.")?,
                )
            }
            _ => return Err("Unsupported cURL option. No request was imported.".into()),
        }
        Ok(())
    }

    fn default_header(&mut self, name: &str, value: &str) {
        if !self
            .headers
            .iter()
            .any(|h| h.name.eq_ignore_ascii_case(name))
        {
            self.headers.push(Header {
                name: name.into(),
                value: value.into(),
            });
        }
    }

    fn finish(mut self) -> Result<ImportedRequest, String> {
        if self.compressed {
            self.default_header("Accept-Encoding", "gzip, br");
        }
        let url = self
            .url
            .as_deref()
            .ok_or("The cURL command needs one HTTP or HTTPS URL.")?;
        let url = parse_request_url(url)
            .map_err(|_| "The cURL URL must be a valid HTTP or HTTPS URL.")?;
        if !url.username().is_empty() || url.password().is_some() {
            return Err("Credentials in URLs are not supported. Use --user instead.".into());
        }
        if self.head && (self.data.is_some() || self.get || self.method.is_some()) {
            return Err("Combining --head with body or method options is not supported.".into());
        }
        if self.json {
            self.default_header("Accept", "application/json");
            self.default_header("Content-Type", "application/json");
        } else if self.data.is_some() && !self.get {
            self.default_header("Content-Type", "application/x-www-form-urlencoded");
        }
        let mut spec = RequestSpec::get(url);
        spec.method = self.method.unwrap_or(if self.head {
            Method::Head
        } else if self.get || self.data.is_none() {
            Method::Get
        } else {
            Method::Post
        });
        if spec.method == Method::Head && self.data.is_some() {
            return Err("Importing a HEAD request with body data is not supported.".into());
        }
        spec.verify_tls = !self.insecure;
        spec.timeout = self.timeout.unwrap_or(spec.timeout);
        spec.headers = self.headers;
        if self.get {
            if let Some(data) = self.data {
                if data.contains(['#', '\r', '\n', ' ']) {
                    return Err(
                        "Query data must be URL encoded before importing with --get.".into(),
                    );
                }
                let query = match spec.url.query() {
                    Some(query) if !query.is_empty() => format!("{query}&{data}"),
                    _ => data,
                };
                spec.url.set_query(Some(&query));
            }
        } else {
            spec.body = self.data.map(String::into_bytes);
        }
        if let Some(auth) = self.auth {
            if !spec
                .headers
                .iter()
                .any(|h| h.name.eq_ignore_ascii_case("authorization"))
            {
                auth.apply(&mut spec);
            }
        }
        Ok(ImportedRequest {
            request: spec,
            follow_redirects: self.follow,
        })
    }
}

#[cfg(test)]
mod tests;
