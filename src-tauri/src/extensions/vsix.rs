use super::manifest::RawExtensionManifest;
use crate::{error, AppError};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Write},
    path::{Component, Path},
    time::{SystemTime, UNIX_EPOCH},
};
use zip::ZipArchive;

const MAX_ARCHIVE_BYTES: u64 = 100 * 1024 * 1024;
const MAX_ENTRY_BYTES: u64 = 50 * 1024 * 1024;
const MAX_TOTAL_BYTES: u64 = 500 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;

pub fn install(vsix_path: &Path, extension_store: &Path) -> Result<String, AppError> {
    let metadata = fs::metadata(vsix_path).map_err(|source| error("VSIX_READ_FAILED", source))?;
    if metadata.len() > MAX_ARCHIVE_BYTES {
        return Err(error(
            "VSIX_TOO_LARGE",
            "VSIX archives are limited to 100 MB",
        ));
    }
    fs::create_dir_all(extension_store)
        .map_err(|source| error("EXTENSION_STORE_CREATE_FAILED", source))?;
    let file = fs::File::open(vsix_path).map_err(|source| error("VSIX_READ_FAILED", source))?;
    let mut archive = ZipArchive::new(file).map_err(|source| error("VSIX_INVALID", source))?;
    if archive.len() > MAX_ENTRIES {
        return Err(error("VSIX_TOO_MANY_FILES", "VSIX contains too many files"));
    }

    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|source| error("CLOCK_ERROR", source))?
        .as_nanos();
    let staging = extension_store.join(format!(".install-{nonce}"));
    fs::create_dir(&staging).map_err(|source| error("VSIX_STAGE_FAILED", source))?;
    let result =
        extract(&mut archive, &staging).and_then(|_| finish_install(&staging, extension_store));
    if staging.exists() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

fn extract(archive: &mut ZipArchive<fs::File>, staging: &Path) -> Result<(), AppError> {
    let mut total = 0u64;
    let mut names = HashSet::new();
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|source| error("VSIX_ENTRY_FAILED", source))?;
        let enclosed = entry
            .enclosed_name()
            .ok_or_else(|| error("VSIX_PATH_INVALID", entry.name()))?;
        let mut components = enclosed.components();
        if !matches!(components.next(), Some(Component::Normal(name)) if name == "extension") {
            continue;
        }
        let relative = components.as_path();
        if relative.as_os_str().is_empty() {
            continue;
        }
        if entry.size() > MAX_ENTRY_BYTES {
            return Err(error("VSIX_ENTRY_TOO_LARGE", entry.name()));
        }
        total = total
            .checked_add(entry.size())
            .ok_or_else(|| error("VSIX_TOO_LARGE", "Uncompressed size overflow"))?;
        if total > MAX_TOTAL_BYTES {
            return Err(error("VSIX_TOO_LARGE", "VSIX expands beyond 500 MB"));
        }
        if entry.compressed_size() > 0 && entry.size() / entry.compressed_size().max(1) > 200 {
            return Err(error("VSIX_COMPRESSION_RATIO", entry.name()));
        }
        if entry
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err(error("VSIX_SYMLINK_REJECTED", entry.name()));
        }
        let normalized = relative.to_string_lossy().replace('\\', "/").to_lowercase();
        if !names.insert(normalized) {
            return Err(error("VSIX_DUPLICATE_PATH", entry.name()));
        }
        let output = staging.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&output).map_err(|source| error("VSIX_EXTRACT_FAILED", source))?;
            continue;
        }
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent).map_err(|source| error("VSIX_EXTRACT_FAILED", source))?;
        }
        let mut target =
            fs::File::create(&output).map_err(|source| error("VSIX_EXTRACT_FAILED", source))?;
        std::io::copy(&mut entry.take(MAX_ENTRY_BYTES + 1), &mut target)
            .map_err(|source| error("VSIX_EXTRACT_FAILED", source))?;
        target
            .flush()
            .map_err(|source| error("VSIX_EXTRACT_FAILED", source))?;
    }
    if !staging.join("package.json").is_file() {
        return Err(error(
            "VSIX_MANIFEST_MISSING",
            "VSIX must contain extension/package.json",
        ));
    }
    Ok(())
}

fn finish_install(staging: &Path, extension_store: &Path) -> Result<String, AppError> {
    let manifest_text = fs::read_to_string(staging.join("package.json"))
        .map_err(|source| error("MANIFEST_READ_FAILED", source))?;
    let raw: RawExtensionManifest = serde_json::from_str(&manifest_text)
        .map_err(|source| error("MANIFEST_PARSE_FAILED", source))?;
    let manifest = raw
        .normalize()
        .map_err(|message| error("MANIFEST_INVALID", message))?;
    if !safe_segment(&manifest.id) || !safe_segment(&manifest.version) {
        return Err(error(
            "MANIFEST_ID_INVALID",
            "Extension identity or version contains unsafe characters",
        ));
    }
    let destination = extension_store.join(format!("{}-{}", manifest.id, manifest.version));
    if destination.exists() {
        return Ok(manifest.id);
    }
    fs::rename(staging, &destination).map_err(|source| error("VSIX_INSTALL_FAILED", source))?;
    Ok(manifest.id)
}

fn safe_segment(value: &str) -> bool {
    !value.is_empty()
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_')
        })
}

pub fn uninstall(extension_store: &Path, extension_id: &str) -> Result<bool, AppError> {
    let canonical_store = extension_store
        .canonicalize()
        .map_err(|source| error("EXTENSION_STORE_READ_FAILED", source))?;
    let scan = super::scanner::scan_extension_directory(&canonical_store);
    let Some(manifest) = scan
        .extensions
        .into_iter()
        .find(|extension| extension.id == extension_id && extension.source == "user")
    else {
        return Ok(false);
    };
    for entry in fs::read_dir(&canonical_store)
        .map_err(|source| error("EXTENSION_STORE_READ_FAILED", source))?
    {
        let path = entry
            .map_err(|source| error("EXTENSION_STORE_READ_FAILED", source))?
            .path();
        if !path.is_dir() {
            continue;
        }
        let package = path.join("package.json");
        let Ok(text) = fs::read_to_string(package) else {
            continue;
        };
        let Ok(raw) = serde_json::from_str::<RawExtensionManifest>(&text) else {
            continue;
        };
        let Ok(candidate) = raw.normalize() else {
            continue;
        };
        if candidate.id != manifest.id {
            continue;
        }
        let canonical = path
            .canonicalize()
            .map_err(|source| error("EXTENSION_REMOVE_FAILED", source))?;
        if !canonical.starts_with(&canonical_store) || canonical == canonical_store {
            return Err(error(
                "EXTENSION_REMOVE_DENIED",
                "Extension path escaped its store",
            ));
        }
        fs::remove_dir_all(canonical).map_err(|source| error("EXTENSION_REMOVE_FAILED", source))?;
        return Ok(true);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::{write::SimpleFileOptions, ZipWriter};

    fn test_root(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "atom-vsix-{name}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    fn write_vsix(path: &Path, entries: &[(&str, &[u8])]) {
        let file = fs::File::create(path).unwrap();
        let mut archive = ZipWriter::new(file);
        for (name, contents) in entries {
            archive
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            archive.write_all(contents).unwrap();
        }
        archive.finish().unwrap();
    }

    #[test]
    fn installs_and_uninstalls_a_vsix() {
        let root = test_root("roundtrip");
        let store = root.join("extensions");
        fs::create_dir_all(&root).unwrap();
        let archive_path = root.join("sample.vsix");
        write_vsix(
            &archive_path,
            &[
                (
                    "extension/package.json",
                    br#"{"name":"sample","publisher":"atom","version":"1.0.0"}"#,
                ),
                (
                    "extension/themes/sample.json",
                    br##"{"colors":{"editor.background":"#112233"}}"##,
                ),
            ],
        );

        assert_eq!(install(&archive_path, &store).unwrap(), "atom.sample");
        assert!(store.join("atom.sample-1.0.0/package.json").is_file());
        assert!(uninstall(&store, "atom.sample").unwrap());
        assert!(!store.join("atom.sample-1.0.0").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_archive_path_traversal_without_writing_outside_store() {
        let root = test_root("traversal");
        let store = root.join("extensions");
        fs::create_dir_all(&root).unwrap();
        let archive_path = root.join("malicious.vsix");
        write_vsix(
            &archive_path,
            &[
                (
                    "extension/package.json",
                    br#"{"name":"sample","publisher":"atom","version":"1.0.0"}"#,
                ),
                ("extension/../../escaped.txt", b"escaped"),
            ],
        );

        let failure = install(&archive_path, &store).unwrap_err();
        assert_eq!(failure.code, "VSIX_PATH_INVALID");
        assert!(!root.join("escaped.txt").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_case_colliding_archive_paths() {
        let root = test_root("collision");
        let store = root.join("extensions");
        fs::create_dir_all(&root).unwrap();
        let archive_path = root.join("collision.vsix");
        write_vsix(
            &archive_path,
            &[
                (
                    "extension/package.json",
                    br#"{"name":"sample","publisher":"atom","version":"1.0.0"}"#,
                ),
                ("extension/themes/Dark.json", b"{}"),
                ("extension/themes/dark.json", b"{}"),
            ],
        );

        let failure = install(&archive_path, &store).unwrap_err();
        assert_eq!(failure.code, "VSIX_DUPLICATE_PATH");
        fs::remove_dir_all(root).unwrap();
    }
}
