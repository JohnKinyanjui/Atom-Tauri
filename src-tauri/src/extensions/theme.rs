use super::scanner::RegisteredResource;
use crate::{error, AppError};
use serde_json::{Map, Value};
use std::{collections::HashSet, fs, path::Path};

const MAX_THEME_BYTES: u64 = 5 * 1024 * 1024;
const MAX_INCLUDE_DEPTH: usize = 8;

pub fn load(resource: &RegisteredResource) -> Result<Value, AppError> {
    let root = resource
        .extension_root
        .canonicalize()
        .map_err(|e| error("THEME_ROOT_INVALID", e))?;
    let path = resource
        .path
        .canonicalize()
        .map_err(|e| error("THEME_PATH_INVALID", e))?;
    let mut seen = HashSet::new();
    load_file(&root, &path, 0, &mut seen)
}

fn load_file(
    root: &Path,
    path: &Path,
    depth: usize,
    seen: &mut HashSet<std::path::PathBuf>,
) -> Result<Value, AppError> {
    if depth > MAX_INCLUDE_DEPTH {
        return Err(error(
            "THEME_INCLUDE_DEPTH",
            "Theme include depth exceeds 8",
        ));
    }
    let path = path
        .canonicalize()
        .map_err(|e| error("THEME_PATH_INVALID", e))?;
    if !path.starts_with(root) || !path.is_file() {
        return Err(error(
            "THEME_PATH_DENIED",
            "Theme must remain inside its extension",
        ));
    }
    if !seen.insert(path.clone()) {
        return Err(error("THEME_INCLUDE_CYCLE", "Theme includes form a cycle"));
    }
    if fs::metadata(&path)
        .map_err(|e| error("THEME_READ_FAILED", e))?
        .len()
        > MAX_THEME_BYTES
    {
        return Err(error("THEME_TOO_LARGE", "Theme files are limited to 5 MB"));
    }
    let text = fs::read_to_string(&path).map_err(|e| error("THEME_READ_FAILED", e))?;
    let current: Value = json5::from_str(&text).map_err(|e| error("THEME_PARSE_FAILED", e))?;
    let include = current
        .get("include")
        .and_then(Value::as_str)
        .map(str::to_owned);
    let parent = path
        .parent()
        .ok_or_else(|| error("THEME_PATH_INVALID", "Theme has no parent directory"))?;
    let mut merged = if let Some(include) = include {
        load_file(root, &parent.join(include), depth + 1, seen)?
    } else {
        Value::Object(Map::new())
    };
    merge(&mut merged, current);

    // VS Code allows tokenColors / colors to be a relative JSON path string.
    resolve_path_field(root, parent, &mut merged, "tokenColors", depth, seen)?;
    resolve_path_field(root, parent, &mut merged, "colors", depth, seen)?;

    // tokenColors may also be an array that itself includes path strings (rare).
    if let Some(Value::Array(items)) = merged.get_mut("tokenColors") {
        let mut expanded = Vec::new();
        for item in items.drain(..) {
            if let Value::String(path_str) = item {
                let nested = load_file(root, &parent.join(path_str), depth + 1, seen)?;
                if let Some(Value::Array(mut rules)) = nested.get("tokenColors").cloned() {
                    expanded.append(&mut rules);
                } else if nested.is_array() {
                    if let Value::Array(mut rules) = nested {
                        expanded.append(&mut rules);
                    }
                }
            } else {
                expanded.push(item);
            }
        }
        *items = expanded;
    }

    seen.remove(&path);
    Ok(merged)
}

fn resolve_path_field(
    root: &Path,
    parent: &Path,
    theme: &mut Value,
    field: &str,
    depth: usize,
    seen: &mut HashSet<std::path::PathBuf>,
) -> Result<(), AppError> {
    let Some(Value::String(path_str)) = theme.get(field).cloned() else {
        return Ok(());
    };
    let nested = load_file(root, &parent.join(path_str), depth + 1, seen)?;
    // Path may be a full theme document or a bare array/object for that field.
    if let Some(value) = nested.get(field).cloned() {
        if let Some(obj) = theme.as_object_mut() {
            obj.insert(field.to_string(), value);
        }
    } else if nested.is_array() || nested.is_object() {
        if let Some(obj) = theme.as_object_mut() {
            obj.insert(field.to_string(), nested);
        }
    }
    Ok(())
}

fn merge(base: &mut Value, overlay: Value) {
    let (Some(base), Value::Object(overlay)) = (base.as_object_mut(), overlay) else {
        return;
    };
    for (key, value) in overlay {
        if key == "include" {
            continue;
        }
        if key == "tokenColors" && value.is_array() {
            if let Some(Value::Array(existing)) = base.get_mut(&key) {
                if let Value::Array(mut added) = value {
                    existing.append(&mut added);
                }
                continue;
            }
        }
        if let (Some(existing), Value::Object(_)) = (base.get_mut(&key), &value) {
            merge(existing, value);
        } else {
            base.insert(key, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extensions::scanner::RegisteredResource;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn test_root(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "atom-theme-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn resolves_jsonc_includes_and_merges_colors_and_token_rules() {
        let root = test_root("include");
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("base.json"),
            r##"{
                // JSONC is accepted by VS Code themes.
                colors: { "editor.background": "#101010", "editor.foreground": "#eeeeee" },
                tokenColors: [{ scope: "comment", settings: { foreground: "#777777" } }],
            }"##,
        )
        .unwrap();
        fs::write(
            root.join("child.json"),
            r##"{
                include: "./base.json",
                colors: { "editor.background": "#202020" },
                tokenColors: [{ scope: "keyword", settings: { foreground: "#ff00ff" } }],
            }"##,
        )
        .unwrap();

        let loaded = load(&RegisteredResource {
            extension_root: root.clone(),
            path: root.join("child.json"),
        })
        .unwrap();

        assert_eq!(loaded["colors"]["editor.background"], "#202020");
        assert_eq!(loaded["colors"]["editor.foreground"], "#eeeeee");
        assert_eq!(loaded["tokenColors"].as_array().unwrap().len(), 2);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_theme_include_cycles() {
        let root = test_root("cycle");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("a.json"), r#"{ include: "./b.json" }"#).unwrap();
        fs::write(root.join("b.json"), r#"{ include: "./a.json" }"#).unwrap();

        let failure = load(&RegisteredResource {
            extension_root: root.clone(),
            path: root.join("a.json"),
        })
        .unwrap_err();

        assert_eq!(failure.code, "THEME_INCLUDE_CYCLE");
        fs::remove_dir_all(root).unwrap();
    }
}
