use super::{UploadPart, UploadSegment};

pub(super) fn validate_boundary(boundary: &str) -> Result<(), String> {
    if boundary.is_empty()
        || boundary.len() > 70
        || !boundary
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        return Err("Multipart boundary is invalid.".into());
    }
    Ok(())
}
pub(super) fn quoted_name(name: &str) -> Result<String, String> {
    if name.bytes().any(|b| b < 32 || b == 127) {
        return Err("Multipart field names cannot contain control characters.".into());
    }
    Ok(name.replace('\\', "\\\\").replace('"', "\\\""))
}
fn filename(value: &str) -> String {
    value
        .bytes()
        .map(|b| {
            if !(32..127).contains(&b) || b"\"\\%".contains(&b) {
                format!("%{b:02X}")
            } else {
                (b as char).to_string()
            }
        })
        .collect()
}
fn media_type(name: &str) -> &'static str {
    match name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "json" => "application/json",
        "xml" => "application/xml",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    }
}
pub(super) fn segments(boundary: &str, parts: &[UploadPart]) -> Result<Vec<UploadSegment>, String> {
    validate_boundary(boundary)?;
    let mut out = Vec::new();
    for part in parts {
        let name = match part {
            UploadPart::Text { name, .. } | UploadPart::File { name, .. } => quoted_name(name)?,
        };
        let mut header = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"");
        match part {
            UploadPart::Text { value, .. } => {
                if value.contains(&format!("\r\n--{boundary}"))
                    || value.starts_with(&format!("--{boundary}"))
                {
                    return Err("Multipart boundary conflicts with a text field.".into());
                }
                header.push_str("\r\n\r\n");
                out.push(UploadSegment::Bytes(header.into_bytes().into()));
                out.push(UploadSegment::Bytes(value.as_bytes().into()));
            }
            UploadPart::File { file, .. } => {
                let name = file.name();
                header.push_str(&format!(
                    "; filename=\"{}\"\r\nContent-Type: {}\r\n\r\n",
                    filename(&name),
                    media_type(&name)
                ));
                out.push(UploadSegment::Bytes(header.into_bytes().into()));
                out.push(UploadSegment::File(file.clone()));
            }
        }
        out.push(UploadSegment::Bytes(b"\r\n".as_slice().into()));
    }
    out.push(UploadSegment::Bytes(
        format!("--{boundary}--\r\n").into_bytes().into(),
    ));
    Ok(out)
}
