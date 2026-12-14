use std::fs::{self, File};
use std::io::{self, Read};
use std::path::Path;

use serde_json::Value;

pub(super) fn read_template(path: &Path) -> io::Result<(Option<String>, Option<String>)> {
    let config = read_json(&path.join("config.json"))?;
    let tokenizer = read_json(&path.join("tokenizer_config.json"))?;
    if [&config, &tokenizer]
        .into_iter()
        .flatten()
        .any(|value| value.pointer("/auto_map/AutoTokenizer").is_some())
    {
        return Ok((None, None));
    }
    let name = config
        .as_ref()
        .and_then(|config| config.get("_name_or_path"))
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty() && value.len() <= 4096)
        .map(str::to_owned);

    // Transformers uses the standalone template before the legacy JSON field.
    let template = match read_file(&path.join("chat_template.jinja"), 128 * 1024)? {
        Some(bytes) => Some(
            String::from_utf8(bytes)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?,
        ),
        None => tokenizer
            .as_ref()
            .and_then(|config| config.get("chat_template"))
            .and_then(default_chat_template)
            .filter(|template| template.len() <= 128 * 1024)
            .map(str::to_owned),
    };
    Ok((name, template))
}

fn default_chat_template(value: &Value) -> Option<&str> {
    if let Some(template) = value.as_str() {
        return Some(template);
    }
    if let Some(templates) = value.as_array() {
        return templates
            .iter()
            .find(|entry| entry.get("name").and_then(Value::as_str) == Some("default"))
            .and_then(|entry| entry.get("template"))
            .and_then(Value::as_str);
    }
    value.get("default").and_then(Value::as_str)
}

fn read_json(path: &Path) -> io::Result<Option<Value>> {
    read_file(path, 1024 * 1024)?
        .map(|bytes| serde_json::from_slice(&bytes).map_err(io::Error::from))
        .transpose()
}

fn read_file(path: &Path, max: u64) -> io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() && metadata.len() <= max => {}
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "metadata is not a bounded regular file",
            ))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    }

    let mut bytes = Vec::new();
    File::open(path)?.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "metadata exceeds size limit",
        ));
    }
    Ok(Some(bytes))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn selects_the_default_chat_template_and_ignores_tool_templates() {
        assert_eq!(default_chat_template(&json!("plain")), Some("plain"));
        assert_eq!(
            default_chat_template(&json!({"tool_use": "tools", "default": "chat"})),
            Some("chat")
        );
        assert_eq!(
            default_chat_template(&json!([
                {"name": "tool_use", "template": "tools"},
                {"name": "default", "template": "chat"}
            ])),
            Some("chat")
        );
        assert_eq!(default_chat_template(&json!({"tool_use": "tools"})), None);
    }
}
