//! Typed request body drafts and pure wire assembly. File selections are session-only.
mod multipart;
#[cfg(test)]
mod tests;
mod upload;

use super::{Header, Resolver};
use serde::{Deserialize, Serialize};
pub use upload::{SelectedFile, UploadPart, UploadSegment, UploadSpec};
pub const MAX_FORM_FIELDS: usize = 1000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyMode {
    None,
    #[default]
    Text,
    Json,
    Xml,
    UrlEncoded,
    Multipart,
    Binary,
}
impl BodyMode {
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::Json,
        Self::Text,
        Self::Xml,
        Self::UrlEncoded,
        Self::Multipart,
        Self::Binary,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Text => "Text",
            Self::Json => "JSON",
            Self::Xml => "XML",
            Self::UrlEncoded => "Form URL encoded",
            Self::Multipart => "Multipart form",
            Self::Binary => "Binary file",
        }
    }
    pub fn content_type(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Text => Some("text/plain; charset=utf-8"),
            Self::Json => Some("application/json"),
            Self::Xml => Some("application/xml"),
            Self::UrlEncoded => Some("application/x-www-form-urlencoded"),
            Self::Multipart => Some("multipart/form-data"),
            Self::Binary => Some("application/octet-stream"),
        }
    }
    pub fn is_text(self) -> bool {
        matches!(self, Self::Text | Self::Json | Self::Xml)
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormField {
    pub enabled: bool,
    pub key: String,
    pub value: String,
}
impl std::fmt::Debug for FormField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FormField")
            .field("enabled", &self.enabled)
            .field("content", &"<hidden>")
            .finish()
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartKind {
    #[default]
    Text,
    File,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultipartField {
    #[serde(flatten)]
    pub field: FormField,
    #[serde(default)]
    pub kind: PartKind,
    #[serde(skip)]
    pub file: Option<SelectedFile>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BodySettings {
    pub mode: BodyMode,
    pub text_mode: BodyMode,
    /// None preserves legacy raw-body behavior until a mode is explicitly chosen.
    pub content_type: Option<String>,
    pub form: Vec<FormField>,
    pub multipart: Vec<MultipartField>,
    #[serde(skip)]
    pub file: Option<SelectedFile>,
}
pub struct BuiltBody {
    pub inline: Option<Vec<u8>>,
    pub upload: Option<UploadSpec>,
    pub content_type: Option<String>,
}
impl std::fmt::Debug for BuiltBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BuiltBody")
            .field("inline_bytes", &self.inline.as_ref().map(Vec::len))
            .field("upload", &self.upload)
            .finish()
    }
}
impl BodySettings {
    pub fn validate(&self) -> Result<(), String> {
        if self.form.len() > MAX_FORM_FIELDS || self.multipart.len() > MAX_FORM_FIELDS {
            return Err("A body supports up to 1000 fields per form mode.".into());
        }
        if !self.text_mode.is_text() {
            return Err("The saved text body mode is invalid.".into());
        }
        if self
            .content_type
            .as_ref()
            .is_some_and(|v| v.len() > 256 || v.bytes().any(|b| b < 32 || b == 127))
        {
            return Err("Body Content-Type is invalid.".into());
        }
        Ok(())
    }

    pub fn set_mode(&mut self, mode: BodyMode) {
        self.mode = mode;
        if mode.is_text() {
            self.text_mode = mode;
        }
        self.content_type = mode.content_type().map(str::to_owned);
    }
    pub fn build(&self, raw: &str, resolver: &Resolver<'_>) -> Result<BuiltBody, String> {
        let boundary = format!("acw-{}", uuid::Uuid::new_v4().simple());
        self.build_with_boundary(raw, resolver, &boundary)
    }
    /// Use a stable random session boundary for unchanged editor previews.
    pub fn build_with_boundary(
        &self,
        raw: &str,
        resolver: &Resolver<'_>,
        boundary: &str,
    ) -> Result<BuiltBody, String> {
        self.validate()?;
        let mut built = BuiltBody {
            inline: None,
            upload: None,
            content_type: self.content_type.clone(),
        };
        match self.mode {
            BodyMode::None => built.content_type = None,
            mode if mode.is_text() => {
                if !raw.is_empty() {
                    built.inline = Some(resolver.render(raw)?.into_bytes());
                }
            }
            BodyMode::UrlEncoded => {
                let mut pairs = url::form_urlencoded::Serializer::new(String::new());
                for field in self.form.iter().filter(|f| f.enabled) {
                    if let Some((key, value)) = resolve_field(field, resolver)? {
                        pairs.append_pair(&key, &value);
                    }
                }
                built.inline = Some(pairs.finish().into_bytes());
                built.content_type = Some("application/x-www-form-urlencoded".into());
            }
            BodyMode::Multipart => {
                multipart::validate_boundary(boundary)?;
                let mut parts = Vec::new();
                for part in self.multipart.iter().filter(|p| p.field.enabled) {
                    let resolved = if part.kind == PartKind::File {
                        let name = resolver.render(&part.field.key)?;
                        if name.trim().is_empty() {
                            None
                        } else {
                            Some((name, String::new()))
                        }
                    } else {
                        resolve_field(&part.field, resolver)?
                    };
                    let Some((name, value)) = resolved else {
                        if part.kind == PartKind::File {
                            return Err("Each attachment needs a form field name.".into());
                        }
                        continue;
                    };
                    multipart::quoted_name(&name)?;
                    parts.push(match part.kind {
                        PartKind::Text => UploadPart::Text {
                            name,
                            value: value.into(),
                        },
                        PartKind::File => UploadPart::File {
                            name,
                            file: part
                                .file
                                .clone()
                                .ok_or("Choose a file for each enabled attachment.")?,
                        },
                    });
                }
                built.content_type = Some(format!("multipart/form-data; boundary={boundary}"));
                built.upload = Some(UploadSpec::Multipart {
                    boundary: boundary.into(),
                    parts,
                });
            }
            BodyMode::Binary => {
                let file = self
                    .file
                    .clone()
                    .ok_or("Choose a file to send. File selections clear on restart.")?;
                built.upload = Some(UploadSpec::Binary(file));
                if built.content_type.is_none() {
                    built.content_type = Some("application/octet-stream".into());
                }
            }
            _ => unreachable!("text modes handled above"),
        }
        Ok(built)
    }
}
fn resolve_field(
    field: &FormField,
    resolver: &Resolver<'_>,
) -> Result<Option<(String, String)>, String> {
    if field.key.trim().is_empty() && field.value.is_empty() {
        return Ok(None);
    }
    let key = resolver.render(&field.key)?;
    if key.trim().is_empty() {
        return Err("Each enabled form field needs a name.".into());
    }
    Ok(Some((key, resolver.render(&field.value)?)))
}
impl BuiltBody {
    pub fn content_length(&self) -> Result<u64, String> {
        match &self.upload {
            Some(u) => u.content_length(),
            None => Ok(self.inline.as_ref().map_or(0, |b| b.len() as u64)),
        }
    }
    /// Respect explicit media types; refuse mismatched lengths and fix a bare
    /// multipart media type to include the actual generated boundary.
    pub fn apply_headers(&self, headers: &mut Vec<Header>) -> Result<(), String> {
        let length = self.content_length()?;
        if self
            .content_type
            .as_ref()
            .is_some_and(|value| value.bytes().any(|b| b < 32 || b == 127))
        {
            return Err("Body Content-Type cannot contain control characters.".into());
        }
        let mut type_seen = false;
        let mut length_seen = false;
        for header in headers.iter_mut() {
            if header.name.eq_ignore_ascii_case("content-length") {
                if length_seen || header.value.trim().parse::<u64>() != Ok(length) {
                    return Err("Content-Length does not match the selected request body. Remove it to calculate it automatically.".into());
                }
                length_seen = true;
            }
            if header.name.eq_ignore_ascii_case("transfer-encoding") {
                return Err(
                    "Remove Transfer-Encoding; ACW frames the selected body automatically.".into(),
                );
            }
            if header.name.eq_ignore_ascii_case("content-type") {
                if type_seen {
                    return Err("Use one Content-Type header for the request body.".into());
                }
                type_seen = true;
                if matches!(self.upload, Some(UploadSpec::Multipart { .. })) {
                    let expected = self.content_type.as_deref().unwrap();
                    if header
                        .value
                        .trim()
                        .eq_ignore_ascii_case("multipart/form-data")
                    {
                        header.value = expected.into();
                    } else if header.value.trim() != expected {
                        return Err("Multipart Content-Type must use the generated boundary. Remove the explicit header or use multipart/form-data.".into());
                    }
                }
            }
        }
        if !length_seen && self.upload.is_some() {
            headers.push(Header {
                name: "Content-Length".into(),
                value: length.to_string(),
            });
        }
        if !type_seen && let Some(value) = &self.content_type {
            headers.push(Header {
                name: "Content-Type".into(),
                value: value.clone(),
            });
        }
        Ok(())
    }
}
