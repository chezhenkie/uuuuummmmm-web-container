//! Secret references: exactly one `{"env":"NAME"}` or `{"file":"path"}`
//! object, never a nested one and never a literal value. Errors name the
//! config field, the path, and the limit, and never print the value.

use serde_json::Value;
use std::fmt;
use std::path::{Component, Path};

#[derive(Debug, Clone)]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

impl FieldError {
    pub fn new(field: &str, message: impl Into<String>) -> Self {
        Self {
            field: field.to_string(),
            message: message.into(),
        }
    }
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.field, self.message)
    }
}

impl std::error::Error for FieldError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretRef {
    File(String),
    Env(String),
}

pub const SECRET_FILE_CAP: u64 = 1_048_576;

impl SecretRef {
    pub fn parse(value: &Value, field: &str) -> Result<Self, FieldError> {
        let err = |m: &str| FieldError::new(field, m.to_string());
        let obj = value
            .as_object()
            .ok_or_else(|| err("must be one env or file reference object"))?;
        if obj.len() != 1 {
            return Err(err("must be exactly one env or file reference"));
        }
        if let Some(v) = obj.get("file") {
            let s = v.as_str().filter(|s| !s.is_empty()).ok_or_else(|| {
                err("file reference must be a non-empty string")
            })?;
            Ok(SecretRef::File(s.to_string()))
        } else if let Some(v) = obj.get("env") {
            let s = v.as_str().filter(|s| !s.is_empty()).ok_or_else(|| {
                err("env reference must be a non-empty string")
            })?;
            Ok(SecretRef::Env(s.to_string()))
        } else {
            Err(err("must be one env or file reference object"))
        }
    }

    /// Resolve to the secret value. A missing file or unset variable
    /// resolves to None, which callers treat as an absent secret, not an
    /// error. Shape, escape, and size problems are errors naming the field.
    pub fn resolve(
        &self,
        config_dir: &Path,
        field: &str,
    ) -> Result<Option<String>, FieldError> {
        match self {
            SecretRef::Env(name) => match std::env::var(name) {
                Ok(v) if !v.is_empty() => Ok(Some(v)),
                Ok(_) => Ok(None),
                Err(std::env::VarError::NotPresent) => Ok(None),
                Err(_) => Err(FieldError::new(
                    field,
                    format!("environment variable {name} is not valid text"),
                )),
            },
            SecretRef::File(rel) => {
                let rel_path = Path::new(rel);
                let escapes = !matches!(
                    rel_path.components().next(),
                    Some(Component::Normal(_))
                ) || rel_path
                    .components()
                    .any(|c| matches!(c, Component::ParentDir))
                    || rel_path.is_absolute();
                if escapes {
                    return Err(FieldError::new(
                        field,
                        format!("file reference {rel} escapes the config directory"),
                    ));
                }
                let full = config_dir.join(rel_path);
                let meta = match std::fs::metadata(&full) {
                    Ok(m) => m,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                    Err(e) => {
                        return Err(FieldError::new(
                            field,
                            format!("cannot read {}: {e}", full.display()),
                        ))
                    }
                };
                if meta.len() > SECRET_FILE_CAP {
                    return Err(FieldError::new(
                        field,
                        format!(
                            "file {} exceeds the {SECRET_FILE_CAP} byte limit",
                            full.display()
                        ),
                    ));
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if meta.permissions().mode() & 0o077 != 0 {
                        return Err(FieldError::new(
                            field,
                            format!(
                                "file {} is group or world accessible (mode {:o})",
                                full.display(),
                                meta.permissions().mode() & 0o777
                            ),
                        ));
                    }
                }
                let text = std::fs::read_to_string(&full).map_err(|e| {
                    FieldError::new(field, format!("cannot read {}: {e}", full.display()))
                })?;
                let trimmed = text
                    .strip_suffix("\r\n")
                    .or_else(|| text.strip_suffix('\n'))
                    .unwrap_or(&text)
                    .to_string();
                if trimmed.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(trimmed))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_requires_exactly_one_reference() {
        assert!(SecretRef::parse(&json!({"env":"X"}), "model.key").is_ok());
        assert!(SecretRef::parse(&json!({"file":"k"}), "model.key").is_ok());
        assert!(SecretRef::parse(&json!({"file":"k","env":"X"}), "model.key").is_err());
        assert!(SecretRef::parse(&json!("literal"), "model.key").is_err());
        assert!(SecretRef::parse(&json!({}), "model.key").is_err());
    }

    #[test]
    fn file_reference_rejects_escapes() {
        let r = SecretRef::File("../outside.key".to_string());
        let e = r.resolve(Path::new("/root"), "model.key").unwrap_err();
        assert_eq!(e.field, "model.key");
        let r = SecretRef::File("/abs/key".to_string());
        assert!(r.resolve(Path::new("/root"), "model.key").is_err());
    }

    #[test]
    fn missing_file_and_env_resolve_to_none() {
        let dir = std::env::temp_dir();
        let r = SecretRef::File("no-such-key-file-xyz".to_string());
        assert_eq!(r.resolve(&dir, "model.key").unwrap(), None);
        let r = SecretRef::Env("WEBSTACK_NO_SUCH_ENV_XYZ".to_string());
        assert_eq!(r.resolve(&dir, "model.key").unwrap(), None);
    }
}
