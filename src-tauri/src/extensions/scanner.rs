use super::manifest::{ExtensionManifestDto, RawExtensionManifest};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Component, Path, PathBuf},
};

const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionScanResult {
    pub schema_version: u32,
    pub extensions: Vec<ExtensionManifestDto>,
    pub diagnostics: Vec<ScanDiagnostic>,
    #[serde(skip)]
    pub resource_paths: BTreeMap<String, RegisteredResource>,
}

#[derive(Debug, Clone)]
pub struct RegisteredResource {
    pub extension_root: PathBuf,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanDiagnostic {
    pub code: &'static str,
    pub severity: &'static str,
    pub message: String,
    pub resource: Option<String>,
}

fn diagnostic(
    code: &'static str,
    message: impl Into<String>,
    path: Option<&Path>,
) -> ScanDiagnostic {
    ScanDiagnostic {
        code,
        severity: "warning",
        message: message.into(),
        resource: path.map(|value| value.to_string_lossy().into_owned()),
    }
}

pub fn scan_extension_directory(root: &Path) -> ExtensionScanResult {
    let mut result = ExtensionScanResult {
        schema_version: super::manifest::EXTENSION_SCHEMA_VERSION,
        extensions: Vec::new(),
        diagnostics: Vec::new(),
        resource_paths: BTreeMap::new(),
    };
    let Ok(canonical_root) = root.canonicalize() else {
        result.diagnostics.push(diagnostic(
            "EXTENSION_ROOT_NOT_FOUND",
            "Extension directory does not exist",
            Some(root),
        ));
        return result;
    };
    let Ok(entries) = fs::read_dir(&canonical_root) else {
        result.diagnostics.push(diagnostic(
            "EXTENSION_ROOT_READ_FAILED",
            "Extension directory cannot be read",
            Some(&canonical_root),
        ));
        return result;
    };

    let mut directories = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect::<Vec<_>>();
    directories.sort();
    let mut seen_ids = HashSet::new();

    for directory in directories {
        let manifest_path = directory.join("package.json");
        if !manifest_path.is_file() {
            continue;
        }
        let Ok(canonical_manifest) = manifest_path.canonicalize() else {
            result.diagnostics.push(diagnostic(
                "MANIFEST_PATH_INVALID",
                "Extension manifest path cannot be resolved",
                Some(&manifest_path),
            ));
            continue;
        };
        if !canonical_manifest.starts_with(&canonical_root) {
            result.diagnostics.push(diagnostic(
                "MANIFEST_OUTSIDE_ROOT",
                "Extension manifest resolves outside the extension store",
                Some(&manifest_path),
            ));
            continue;
        }
        let Ok(metadata) = fs::metadata(&canonical_manifest) else {
            continue;
        };
        if metadata.len() > MAX_MANIFEST_BYTES {
            result.diagnostics.push(diagnostic(
                "MANIFEST_TOO_LARGE",
                "Extension manifest exceeds the 1 MB limit",
                Some(&canonical_manifest),
            ));
            continue;
        }
        let text = match fs::read_to_string(&canonical_manifest) {
            Ok(text) => text,
            Err(error) => {
                result.diagnostics.push(diagnostic(
                    "MANIFEST_READ_FAILED",
                    error.to_string(),
                    Some(&canonical_manifest),
                ));
                continue;
            }
        };
        let raw: RawExtensionManifest = match serde_json::from_str(&text) {
            Ok(raw) => raw,
            Err(error) => {
                result.diagnostics.push(diagnostic(
                    "MANIFEST_PARSE_FAILED",
                    error.to_string(),
                    Some(&canonical_manifest),
                ));
                continue;
            }
        };
        match raw.normalize() {
            Ok(mut manifest) => {
                localize_manifest(&directory, &mut manifest, &mut result);
                if !seen_ids.insert(manifest.id.clone()) {
                    result.diagnostics.push(diagnostic(
                        "DUPLICATE_EXTENSION_ID",
                        format!("Ignoring duplicate extension identity {}", manifest.id),
                        Some(&canonical_manifest),
                    ));
                    continue;
                }
                for (index, theme) in manifest.themes.iter_mut().enumerate() {
                    if let Some(path) = register_resource(
                        &directory,
                        &theme.path,
                        &manifest.id,
                        "theme",
                        index,
                        &mut result,
                    ) {
                        theme.resource_id = Some(path);
                    }
                }
                for (index, grammar) in manifest.grammars.iter_mut().enumerate() {
                    if let Some(path) = register_resource(
                        &directory,
                        &grammar.path,
                        &manifest.id,
                        "grammar",
                        index,
                        &mut result,
                    ) {
                        grammar.resource_id = Some(path);
                    }
                }
                for (index, icon_theme) in manifest.icon_themes.iter_mut().enumerate() {
                    if let Some(path) = register_resource(
                        &directory,
                        &icon_theme.path,
                        &manifest.id,
                        "icon-theme",
                        index,
                        &mut result,
                    ) {
                        icon_theme.resource_id = Some(path);
                    }
                }
                manifest.extension_path = directory
                    .canonicalize()
                    .unwrap_or_else(|_| directory.clone())
                    .to_string_lossy()
                    .into_owned();
                // Strip Windows \\?\ prefix for stable host paths.
                if let Some(stripped) = manifest
                    .extension_path
                    .strip_prefix(r"\\?\")
                    .map(str::to_string)
                {
                    manifest.extension_path = stripped;
                }
                result.extensions.push(manifest)
            }
            Err(error) => result.diagnostics.push(diagnostic(
                "MANIFEST_INVALID",
                error,
                Some(&canonical_manifest),
            )),
        }
    }

    result
        .extensions
        .sort_by(|left, right| left.id.cmp(&right.id));
    result
}

fn localize_manifest(
    extension_root: &Path,
    manifest: &mut ExtensionManifestDto,
    result: &mut ExtensionScanResult,
) {
    let localization_path = extension_root.join("package.nls.json");
    if !localization_path.is_file() {
        return;
    }
    let values = match fs::read_to_string(&localization_path)
        .ok()
        .and_then(|text| {
            serde_json::from_str::<BTreeMap<String, serde_json::Value>>(
                text.trim_start_matches('\u{feff}'),
            )
            .ok()
            .map(|values| {
                values
                    .into_iter()
                    .filter_map(|(key, value)| value.as_str().map(|value| (key, value.to_owned())))
                    .collect::<BTreeMap<_, _>>()
            })
        }) {
        Some(values) => values,
        None => {
            result.diagnostics.push(diagnostic(
                "LOCALIZATION_PARSE_FAILED",
                format!(
                    "Unable to parse {}; manifest labels remain untranslated",
                    localization_path.display()
                ),
                Some(&localization_path),
            ));
            return;
        }
    };
    manifest.display_name = resolve_localized(&manifest.display_name, &values);
    manifest.description = manifest
        .description
        .as_deref()
        .map(|value| resolve_localized(value, &values));
    for theme in &mut manifest.themes {
        theme.label = theme
            .label
            .as_deref()
            .map(|value| resolve_localized(value, &values));
    }
}

fn resolve_localized(value: &str, values: &BTreeMap<String, String>) -> String {
    value
        .strip_prefix('%')
        .and_then(|key| key.strip_suffix('%'))
        .and_then(|key| values.get(key))
        .cloned()
        .unwrap_or_else(|| value.to_string())
}

fn register_resource(
    extension_root: &Path,
    relative: &str,
    extension_id: &str,
    kind: &str,
    index: usize,
    result: &mut ExtensionScanResult,
) -> Option<String> {
    let relative_path = Path::new(relative);
    if relative_path.is_absolute()
        || relative_path
            .components()
            .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
    {
        result.diagnostics.push(diagnostic(
            "RESOURCE_PATH_INVALID",
            "Extension resource path must remain inside its extension",
            Some(relative_path),
        ));
        return None;
    }
    let candidate = extension_root.join(relative_path);
    let canonical_root = extension_root.canonicalize().ok()?;
    let canonical = match candidate.canonicalize() {
        Ok(path) if path.starts_with(&canonical_root) && path.is_file() => path,
        _ => {
            result.diagnostics.push(diagnostic(
                "RESOURCE_NOT_FOUND",
                "Extension resource is missing or outside its extension",
                Some(&candidate),
            ));
            return None;
        }
    };
    let resource_id = format!("{extension_id}:{kind}:{index}");
    result.resource_paths.insert(
        resource_id.clone(),
        RegisteredResource {
            extension_root: canonical_root,
            path: canonical,
        },
    );
    Some(resource_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn scans_valid_extensions_and_reports_invalid_manifests() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("atom-extension-scan-{nonce}"));
        let valid = root.join("valid");
        let duplicate = root.join("valid-duplicate");
        let invalid = root.join("invalid");
        fs::create_dir_all(&valid).unwrap();
        fs::create_dir_all(&duplicate).unwrap();
        fs::create_dir_all(&invalid).unwrap();
        fs::write(
            valid.join("package.json"),
            r#"{"name":"sample","publisher":"Acme","version":"1.0.0","contributes":{"languages":[{"id":"sample","extensions":[".sample"]}]}}"#,
        )
        .unwrap();
        fs::write(
            duplicate.join("package.json"),
            r#"{"name":"sample","publisher":"ACME","version":"2.0.0"}"#,
        )
        .unwrap();
        fs::write(invalid.join("package.json"), "{").unwrap();

        let result = scan_extension_directory(&root);
        assert_eq!(result.extensions.len(), 1);
        assert_eq!(result.extensions[0].id, "acme.sample");
        assert_eq!(result.diagnostics.len(), 2);
        assert!(result
            .diagnostics
            .iter()
            .any(|item| item.code == "MANIFEST_PARSE_FAILED"));
        assert!(result
            .diagnostics
            .iter()
            .any(|item| item.code == "DUPLICATE_EXTENSION_ID"));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn localization_ignores_non_string_metadata() {
        let root = std::env::temp_dir().join(format!("atom-localization-{}", std::process::id()));
        let extension = root.join("sample");
        fs::create_dir_all(&extension).unwrap();
        fs::write(
            extension.join("package.json"),
            r#"{"name":"sample","publisher":"atom","version":"1.0.0","displayName":"%title%"}"#,
        )
        .unwrap();
        fs::write(
            extension.join("package.nls.json"),
            "\u{feff}{\"title\":\"Localized\",\"metadata\":{\"note\":true}} ",
        )
        .unwrap();
        let result = scan_extension_directory(&root);
        assert_eq!(result.extensions[0].display_name, "Localized");
        assert!(!result
            .diagnostics
            .iter()
            .any(|item| item.code == "LOCALIZATION_PARSE_FAILED"));
        fs::remove_dir_all(root).unwrap();
    }
}
