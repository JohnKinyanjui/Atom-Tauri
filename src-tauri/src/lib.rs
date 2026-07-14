use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, RwLock},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

mod extensions;
mod language_servers;
mod lsp;
mod project_runner;
mod recent_projects;

fn app_database_path(app: &tauri::AppHandle) -> Result<PathBuf, AppError> {
    let directory = app
        .path()
        .app_data_dir()
        .map_err(|source| error("APP_DATA_UNAVAILABLE", source))?;
    fs::create_dir_all(&directory).map_err(|source| error("APP_DATA_CREATE_FAILED", source))?;
    Ok(directory.join("atom.sqlite3"))
}

fn app_extension_store_path(app: &tauri::AppHandle) -> Result<PathBuf, AppError> {
    let path = app
        .path()
        .app_data_dir()
        .map_err(|source| error("APP_DATA_UNAVAILABLE", source))?
        .join("extensions");
    fs::create_dir_all(&path).map_err(|source| error("EXTENSION_STORE_CREATE_FAILED", source))?;
    Ok(path)
}

#[derive(Default)]
struct AllowedRoots(RwLock<HashSet<PathBuf>>);

#[derive(Default)]
struct ExtensionResources(RwLock<HashMap<String, extensions::RegisteredResource>>);

struct ExtensionScanCache {
    fingerprint: String,
    result: extensions::ExtensionScanResult,
}

#[derive(Default)]
struct CachedExtensionScan(Mutex<Option<ExtensionScanCache>>);

fn directory_fingerprint(root: &Path) -> String {
    let Ok(entries) = fs::read_dir(root) else {
        return format!("missing:{}", root.display());
    };
    let mut parts = entries
        .filter_map(Result::ok)
        .map(|entry| {
            let path = entry.path();
            let modified = fs::metadata(&path)
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_millis())
                .unwrap_or(0);
            format!(
                "{}:{}:{}",
                path.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                modified,
                path.is_dir() as u8
            )
        })
        .collect::<Vec<_>>();
    parts.sort();
    parts.join("|")
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppError {
    code: &'static str,
    message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DirectoryEntryDto {
    name: String,
    path: String,
    kind: &'static str,
    children: Vec<DirectoryEntryDto>,
}

fn error(code: &'static str, source: impl std::fmt::Display) -> AppError {
    AppError {
        code,
        message: source.to_string(),
    }
}

fn display_path(path: &Path) -> String {
    // Windows canonicalize() yields \\?\C:\... which breaks LSP URIs and frontend path matching.
    lsp::normalize_path(path).to_string_lossy().into_owned()
}

fn ensure_allowed(path: &Path, roots: &AllowedRoots) -> Result<PathBuf, AppError> {
    let canonical = path
        .canonicalize()
        .map_err(|source| error("PATH_NOT_FOUND", source))?;
    let normalized = lsp::normalize_path(&canonical);
    let allowed = roots
        .0
        .read()
        .map_err(|_| error("STATE_POISONED", "Folder permission state is unavailable"))?;
    let file_key = normalized.to_string_lossy().to_ascii_lowercase();
    let under_root = allowed.iter().any(|root| {
        let root_norm = lsp::normalize_path(root);
        let root_key = root_norm.to_string_lossy().to_ascii_lowercase();
        file_key == root_key
            || file_key.starts_with(&(root_key.clone() + "\\"))
            || file_key.starts_with(&(root_key + "/"))
            || normalized.starts_with(&root_norm)
            || canonical.starts_with(root)
    });
    if under_root {
        Ok(normalized)
    } else {
        Err(error(
            "PATH_NOT_ALLOWED",
            "Select the containing folder before reading this path",
        ))
    }
}

fn build_tree(path: &Path, include_children: bool) -> Result<DirectoryEntryDto, AppError> {
    let metadata = fs::metadata(path).map_err(|source| error("READ_FAILED", source))?;
    let directory = metadata.is_dir();
    let mut children = Vec::new();
    if directory && include_children {
        let mut paths = fs::read_dir(path)
            .map_err(|source| error("READ_FAILED", source))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect::<Vec<_>>();
        paths.sort_by_key(|item| {
            (
                !item.is_dir(),
                item.file_name().map(|name| name.to_os_string()),
            )
        });
        for child in paths
            .into_iter()
            .filter(|item| item.file_name().is_some_and(|name| name != ".git"))
            .take(500)
        {
            if let Ok(entry) = build_tree(&child, false) {
                children.push(entry);
            }
        }
    }
    Ok(DirectoryEntryDto {
        name: path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned(),
        path: display_path(path),
        kind: if directory { "directory" } else { "file" },
        children,
    })
}

#[tauri::command]
async fn select_folder(
    app: tauri::AppHandle,
    roots: State<'_, AllowedRoots>,
) -> Result<Option<DirectoryEntryDto>, AppError> {
    let selected = app.dialog().file().blocking_pick_folder();
    let Some(folder) = selected.and_then(|path| path.into_path().ok()) else {
        return Ok(None);
    };
    let canonical = folder
        .canonicalize()
        .map_err(|source| error("PATH_NOT_FOUND", source))?;
    let normalized = lsp::normalize_path(&canonical);
    roots
        .0
        .write()
        .map_err(|_| error("STATE_POISONED", "Folder permission state is unavailable"))?
        .insert(normalized.clone());
    let database = app_database_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        recent_projects::record(&database, &normalized)?;
        build_tree(&normalized, true).map(Some)
    })
    .await
    .map_err(|source| error("FOLDER_OPEN_TASK_FAILED", source))?
}

#[tauri::command]
fn list_recent_projects(
    app: tauri::AppHandle,
) -> Result<Vec<recent_projects::RecentProjectDto>, AppError> {
    recent_projects::list(&app_database_path(&app)?)
}

#[tauri::command]
async fn open_recent_project(
    app: tauri::AppHandle,
    path: String,
    roots: State<'_, AllowedRoots>,
) -> Result<DirectoryEntryDto, AppError> {
    let canonical = Path::new(&path)
        .canonicalize()
        .map_err(|source| error("PATH_NOT_FOUND", source))?;
    let canonical = lsp::normalize_path(&canonical);
    if !canonical.is_dir() {
        return Err(error(
            "NOT_A_DIRECTORY",
            "Recent project is no longer a directory",
        ));
    }
    roots
        .0
        .write()
        .map_err(|_| error("STATE_POISONED", "Folder permission state is unavailable"))?
        .insert(canonical.clone());
    let database = app_database_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        recent_projects::record(&database, &canonical)?;
        build_tree(&canonical, true)
    })
    .await
    .map_err(|source| error("FOLDER_OPEN_TASK_FAILED", source))?
}

#[tauri::command]
fn list_language_servers() -> Vec<language_servers::LanguageServerDto> {
    language_servers::detect()
}

#[tauri::command]
async fn list_project_runners(
    root: String,
    roots: State<'_, AllowedRoots>,
) -> Result<Vec<project_runner::ProjectRunnerDto>, AppError> {
    let root = ensure_allowed(Path::new(&root), &roots)?;
    if !root.is_dir() {
        return Err(error("NOT_A_DIRECTORY", "Project root is not a directory"));
    }
    tauri::async_runtime::spawn_blocking(move || project_runner::detect(&root))
        .await
        .map_err(|source| error("PROJECT_DETECTION_TASK_FAILED", source))
}

#[tauri::command]
fn start_project_runner(
    app: tauri::AppHandle,
    root: String,
    runner_id: String,
    roots: State<'_, AllowedRoots>,
    manager: State<'_, project_runner::ProjectRunManager>,
) -> Result<project_runner::ProjectRunnerDto, AppError> {
    let root = ensure_allowed(Path::new(&root), &roots)?;
    manager.start(&app, &root, &runner_id)
}

#[tauri::command]
fn stop_project_runner(
    app: tauri::AppHandle,
    manager: State<'_, project_runner::ProjectRunManager>,
) -> Result<bool, AppError> {
    manager.stop(&app)
}

#[tauri::command]
async fn install_language_server(
    app: tauri::AppHandle,
    id: String,
    manager: State<'_, lsp::LspManager>,
) -> Result<language_servers::InstallResultDto, AppError> {
    let result = tauri::async_runtime::spawn_blocking(move || language_servers::install(&id))
        .await
        .map_err(|source| error("LANGUAGE_SERVER_INSTALL_TASK_FAILED", source))??;
    // Immediately attach the new server to any already-open documents (VS Code behavior).
    if result.installed {
        let _ = manager.reattach_open_documents(&app);
    }
    Ok(result)
}

#[tauri::command]
fn lsp_open_document(
    app: tauri::AppHandle,
    path: String,
    root: String,
    language_id: String,
    text: String,
    manager: State<'_, lsp::LspManager>,
) -> Result<(), AppError> {
    manager.open(
        &app,
        Path::new(&path),
        Path::new(&root),
        &language_id,
        &text,
    )
}

#[tauri::command]
fn lsp_change_document(
    path: String,
    language_id: String,
    version: i32,
    text: String,
    manager: State<'_, lsp::LspManager>,
) -> Result<(), AppError> {
    manager.change(Path::new(&path), &language_id, version, &text)
}

#[tauri::command]
fn lsp_close_document(
    path: String,
    language_id: String,
    manager: State<'_, lsp::LspManager>,
) -> Result<(), AppError> {
    manager.close(Path::new(&path), &language_id)
}

#[tauri::command]
fn lsp_save_document(
    path: String,
    language_id: String,
    manager: State<'_, lsp::LspManager>,
) -> Result<(), AppError> {
    manager.save(Path::new(&path), &language_id)
}

#[tauri::command]
fn lsp_format_document(
    path: String,
    language_id: String,
    manager: State<'_, lsp::LspManager>,
) -> Result<serde_json::Value, AppError> {
    manager.format(Path::new(&path), &language_id)
}

#[tauri::command]
fn lsp_definition(
    path: String,
    language_id: String,
    line: u32,
    character: u32,
    manager: State<'_, lsp::LspManager>,
    roots: State<'_, AllowedRoots>,
) -> Result<serde_json::Value, AppError> {
    let result = manager.definition(Path::new(&path), &language_id, line, character)?;
    authorize_definition_targets(&result, &roots)?;
    Ok(result)
}

#[tauri::command]
fn lsp_hover(
    path: String,
    language_id: String,
    line: u32,
    character: u32,
    manager: State<'_, lsp::LspManager>,
) -> Result<serde_json::Value, AppError> {
    manager.hover(Path::new(&path), &language_id, line, character)
}

#[tauri::command]
fn lsp_completion(
    path: String,
    language_id: String,
    line: u32,
    character: u32,
    manager: State<'_, lsp::LspManager>,
) -> Result<serde_json::Value, AppError> {
    manager.completion(Path::new(&path), &language_id, line, character)
}

#[tauri::command]
fn lsp_references(
    path: String,
    language_id: String,
    line: u32,
    character: u32,
    manager: State<'_, lsp::LspManager>,
    roots: State<'_, AllowedRoots>,
) -> Result<serde_json::Value, AppError> {
    let result = manager.references(Path::new(&path), &language_id, line, character)?;
    authorize_definition_targets(&result, &roots)?;
    Ok(result)
}

#[tauri::command]
fn lsp_rename(
    path: String,
    language_id: String,
    line: u32,
    character: u32,
    new_name: String,
    manager: State<'_, lsp::LspManager>,
    roots: State<'_, AllowedRoots>,
) -> Result<serde_json::Value, AppError> {
    let result = manager.rename(Path::new(&path), &language_id, line, character, &new_name)?;
    authorize_workspace_edit_paths(&result, &roots)?;
    Ok(result)
}

fn authorize_workspace_edit_paths(
    result: &serde_json::Value,
    roots: &State<'_, AllowedRoots>,
) -> Result<(), AppError> {
    if let Some(changes) = result.get("changes").and_then(serde_json::Value::as_object) {
        for uri in changes.keys() {
            authorize_file_uri(uri, roots)?;
        }
    }
    if let Some(document_changes) = result
        .get("documentChanges")
        .and_then(serde_json::Value::as_array)
    {
        for change in document_changes {
            if let Some(uri) = change
                .get("textDocument")
                .and_then(|document| document.get("uri"))
                .and_then(serde_json::Value::as_str)
            {
                authorize_file_uri(uri, roots)?;
            }
        }
    }
    Ok(())
}

fn authorize_file_uri(uri: &str, roots: &State<'_, AllowedRoots>) -> Result<(), AppError> {
    if let Some(path) = url::Url::parse(uri)
        .ok()
        .and_then(|value| value.to_file_path().ok())
        .and_then(|value| value.canonicalize().ok())
    {
        if path.is_file() {
            let mut allowed = roots
                .0
                .write()
                .map_err(|_| error("STATE_POISONED", "Folder permission state is unavailable"))?;
            allowed.insert(path);
        }
    }
    Ok(())
}

fn authorize_definition_targets(
    result: &serde_json::Value,
    roots: &State<'_, AllowedRoots>,
) -> Result<(), AppError> {
    let locations = result
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_else(|| std::slice::from_ref(result));
    let mut allowed = roots
        .0
        .write()
        .map_err(|_| error("STATE_POISONED", "Folder permission state is unavailable"))?;
    for location in locations {
        let uri = location
            .get("uri")
            .or_else(|| location.get("targetUri"))
            .and_then(serde_json::Value::as_str);
        if let Some(path) = uri
            .and_then(|value| url::Url::parse(value).ok())
            .and_then(|value| value.to_file_path().ok())
            .and_then(|value| value.canonicalize().ok())
        {
            if path.is_file() {
                allowed.insert(path);
            }
        }
    }
    Ok(())
}

#[tauri::command]
async fn read_directory(
    path: String,
    roots: State<'_, AllowedRoots>,
) -> Result<DirectoryEntryDto, AppError> {
    let path = ensure_allowed(Path::new(&path), &roots)?;
    tauri::async_runtime::spawn_blocking(move || build_tree(&path, true))
        .await
        .map_err(|source| error("DIRECTORY_READ_TASK_FAILED", source))?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectFileDto {
    path: String,
    name: String,
    relative: String,
}

fn should_skip_dir(name: &str) -> bool {
    matches!(
        name,
        "node_modules"
            | ".git"
            | "target"
            | "dist"
            | "build"
            | ".next"
            | ".svelte-kit"
            | "out"
            | "coverage"
            | "__pycache__"
            | ".venv"
            | "venv"
            | ".idea"
            | ".vscode"
            | "vendor"
    )
}

fn collect_project_files(root: &Path, max_files: usize) -> Result<Vec<ProjectFileDto>, AppError> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        if files.len() >= max_files {
            break;
        }
        let entries = match fs::read_dir(&directory) {
            Ok(value) => value,
            Err(_) => continue,
        };
        let mut children = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect::<Vec<_>>();
        children.sort_by_key(|item| {
            (
                !item.is_dir(),
                item.file_name().map(|name| name.to_os_string()),
            )
        });
        for child in children {
            if files.len() >= max_files {
                break;
            }
            let name = child
                .file_name()
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            let metadata = match fs::metadata(&child) {
                Ok(value) => value,
                Err(_) => continue,
            };
            if metadata.is_dir() {
                if should_skip_dir(&name) || (name.starts_with('.') && name != ".github") {
                    continue;
                }
                stack.push(child);
                continue;
            }
            if !metadata.is_file() {
                continue;
            }
            let relative = child
                .strip_prefix(root)
                .unwrap_or(&child)
                .to_string_lossy()
                .replace('/', "\\");
            files.push(ProjectFileDto {
                path: display_path(&child),
                name,
                relative,
            });
        }
    }
    files.sort_by(|left, right| {
        left.relative
            .to_ascii_lowercase()
            .cmp(&right.relative.to_ascii_lowercase())
    });
    Ok(files)
}

#[tauri::command]
async fn search_project_files(
    root: String,
    roots: State<'_, AllowedRoots>,
) -> Result<Vec<ProjectFileDto>, AppError> {
    let path = ensure_allowed(Path::new(&root), &roots)?;
    tauri::async_runtime::spawn_blocking(move || collect_project_files(&path, 8_000))
        .await
        .map_err(|source| error("PROJECT_FILE_INDEX_FAILED", source))?
}

#[tauri::command]
async fn read_text_file(path: String, roots: State<'_, AllowedRoots>) -> Result<String, AppError> {
    let path = ensure_allowed(Path::new(&path), &roots)?;
    tauri::async_runtime::spawn_blocking(move || {
        let metadata = fs::metadata(&path).map_err(|source| error("READ_FAILED", source))?;
        if metadata.len() > 5 * 1024 * 1024 {
            return Err(error(
                "FILE_TOO_LARGE",
                "Files larger than 5 MB are not opened in this milestone",
            ));
        }
        fs::read_to_string(path).map_err(|source| error("INVALID_UTF8", source))
    })
    .await
    .map_err(|source| error("FILE_READ_TASK_FAILED", source))?
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct FileStatDto {
    path: String,
    size: u64,
    modified_ms: u64,
    exists: bool,
}

#[tauri::command]
async fn stat_text_file(
    path: String,
    roots: State<'_, AllowedRoots>,
) -> Result<FileStatDto, AppError> {
    let path = ensure_allowed(Path::new(&path), &roots)?;
    tauri::async_runtime::spawn_blocking(move || {
        if !path.exists() {
            return Ok(FileStatDto {
                path: display_path(&path),
                size: 0,
                modified_ms: 0,
                exists: false,
            });
        }
        let metadata = fs::metadata(&path).map_err(|source| error("STAT_FAILED", source))?;
        let modified_ms = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as u64)
            .unwrap_or(0);
        Ok(FileStatDto {
            path: display_path(&path),
            size: metadata.len(),
            modified_ms,
            exists: true,
        })
    })
    .await
    .map_err(|source| error("STAT_TASK_FAILED", source))?
}

fn replace_text_file(path: &Path, text: &str) -> Result<(), AppError> {
    let parent = path
        .parent()
        .ok_or_else(|| error("WRITE_FAILED", "File has no parent directory"))?;
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| error("WRITE_FAILED", "File name is not valid UTF-8"))?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|source| error("WRITE_FAILED", source))?
        .as_nanos();
    let temporary = parent.join(format!(".{name}.atom-save-{}-{nonce}", std::process::id()));

    let result = (|| {
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|source| error("WRITE_TEMP_CREATE_FAILED", source))?;
        output
            .write_all(text.as_bytes())
            .map_err(|source| error("WRITE_TEMP_FAILED", source))?;
        output
            .sync_all()
            .map_err(|source| error("WRITE_TEMP_FLUSH_FAILED", source))?;
        drop(output);
        let permissions = fs::metadata(path)
            .map_err(|source| error("WRITE_FAILED", source))?
            .permissions();
        fs::set_permissions(&temporary, permissions)
            .map_err(|source| error("WRITE_TEMP_PERMISSIONS_FAILED", source))?;

        replace_file(&temporary, path)?;

        #[cfg(unix)]
        fs::File::open(parent)
            .and_then(|directory| directory.sync_all())
            .map_err(|source| error("WRITE_DIRECTORY_FLUSH_FAILED", source))?;
        Ok(())
    })();

    if temporary.exists() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(not(windows))]
fn replace_file(temporary: &Path, destination: &Path) -> Result<(), AppError> {
    fs::rename(temporary, destination).map_err(|source| error("WRITE_REPLACE_FAILED", source))
}

#[cfg(windows)]
fn replace_file(temporary: &Path, destination: &Path) -> Result<(), AppError> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;

    let destination = destination
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect::<Vec<_>>();
    let temporary = temporary
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect::<Vec<_>>();
    let replaced = unsafe {
        ReplaceFileW(
            destination.as_ptr(),
            temporary.as_ptr(),
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if replaced == 0 {
        Err(error(
            "WRITE_REPLACE_FAILED",
            std::io::Error::last_os_error(),
        ))
    } else {
        Ok(())
    }
}

#[tauri::command]
async fn write_text_file(
    path: String,
    text: String,
    roots: State<'_, AllowedRoots>,
) -> Result<(), AppError> {
    let path = ensure_allowed(Path::new(&path), &roots)?;
    if !path.is_file() {
        return Err(error("NOT_A_FILE", "Only existing files can be saved"));
    }
    tauri::async_runtime::spawn_blocking(move || replace_text_file(&path, &text))
        .await
        .map_err(|source| error("FILE_WRITE_TASK_FAILED", source))?
}

#[tauri::command]
async fn list_installed_extensions(
    app: tauri::AppHandle,
    resources: State<'_, ExtensionResources>,
    cache: State<'_, CachedExtensionScan>,
) -> Result<extensions::ExtensionScanResult, AppError> {
    let extension_root = app_extension_store_path(&app)?;
    // Only load the curated Atom built-in language/theme packs shipped with the app.
    // Never fall back to a full VS Code checkout — those packages do not run as Atom
    // extensions and flood the Packages UI with non-functional entries.
    let packaged_builtins = app
        .path()
        .resource_dir()
        .ok()
        .map(|path| path.join("builtin-extensions"));
    let development_builtins = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("builtin-extensions");
    let builtin_root = packaged_builtins.filter(|path| path.is_dir()).or_else(|| {
        if development_builtins.is_dir() {
            Some(development_builtins)
        } else {
            None
        }
    });

    let fingerprint = {
        let mut parts = vec![directory_fingerprint(&extension_root)];
        if let Some(root) = &builtin_root {
            parts.push(directory_fingerprint(root));
        }
        parts.join("||")
    };

    if let Ok(guard) = cache.0.lock() {
        if let Some(cached) = guard.as_ref() {
            if cached.fingerprint == fingerprint {
                let mut registered = resources.0.write().map_err(|_| {
                    error(
                        "STATE_POISONED",
                        "Extension resource registry is unavailable",
                    )
                })?;
                registered.clear();
                registered.extend(
                    cached
                        .result
                        .resource_paths
                        .iter()
                        .map(|(id, resource)| (id.clone(), resource.clone())),
                );
                return Ok(extensions::ExtensionScanResult {
                    schema_version: cached.result.schema_version,
                    extensions: cached.result.extensions.clone(),
                    diagnostics: cached.result.diagnostics.clone(),
                    resource_paths: cached.result.resource_paths.clone(),
                });
            }
        }
    }

    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut result = extensions::scan_extension_directory(&extension_root);
        if let Some(builtin_root) = builtin_root {
            let builtins = extensions::scan_extension_directory(&builtin_root);
            let mut known_ids = result
                .extensions
                .iter()
                .map(|extension| extension.id.clone())
                .collect::<HashSet<_>>();
            for mut extension in builtins.extensions {
                extension.source = "builtin".to_string();
                if known_ids.insert(extension.id.clone()) {
                    result.extensions.push(extension);
                }
            }
            for (id, resource) in builtins.resource_paths {
                result.resource_paths.entry(id).or_insert(resource);
            }
            result.diagnostics.extend(builtins.diagnostics);
            result
                .extensions
                .sort_by(|left, right| left.id.cmp(&right.id));
        }
        result
    })
    .await
    .map_err(|source| error("EXTENSION_SCAN_TASK_FAILED", source))?;
    let mut registered = resources.0.write().map_err(|_| {
        error(
            "STATE_POISONED",
            "Extension resource registry is unavailable",
        )
    })?;
    registered.clear();
    registered.extend(
        result
            .resource_paths
            .iter()
            .map(|(id, resource)| (id.clone(), resource.clone())),
    );
    if let Ok(mut guard) = cache.0.lock() {
        *guard = Some(ExtensionScanCache {
            fingerprint,
            result: extensions::ExtensionScanResult {
                schema_version: result.schema_version,
                extensions: result.extensions.clone(),
                diagnostics: result.diagnostics.clone(),
                resource_paths: result.resource_paths.clone(),
            },
        });
    }
    Ok(result)
}

#[tauri::command]
async fn install_extension(
    app: tauri::AppHandle,
    cache: State<'_, CachedExtensionScan>,
) -> Result<Option<String>, AppError> {
    let selected = app
        .dialog()
        .file()
        .add_filter("VS Code Extension", &["vsix"])
        .blocking_pick_file();
    let Some(path) = selected.and_then(|value| value.into_path().ok()) else {
        return Ok(None);
    };
    let store = app_extension_store_path(&app)?;
    let installed = tauri::async_runtime::spawn_blocking(move || {
        extensions::install_vsix(&path, &store).map(Some)
    })
    .await
    .map_err(|source| error("VSIX_INSTALL_TASK_FAILED", source))??;
    if installed.is_some() {
        if let Ok(mut guard) = cache.0.lock() {
            *guard = None;
        }
    }
    Ok(installed)
}

#[tauri::command]
async fn uninstall_extension(
    app: tauri::AppHandle,
    extension_id: String,
    cache: State<'_, CachedExtensionScan>,
) -> Result<bool, AppError> {
    let store = app_extension_store_path(&app)?;
    let removed = tauri::async_runtime::spawn_blocking(move || {
        extensions::uninstall_extension(&store, &extension_id)
    })
    .await
    .map_err(|source| error("EXTENSION_REMOVE_TASK_FAILED", source))??;
    if removed {
        if let Ok(mut guard) = cache.0.lock() {
            *guard = None;
        }
    }
    Ok(removed)
}

#[tauri::command]
async fn search_extension_marketplace(
    query: String,
    themes: bool,
) -> Result<extensions::MarketplaceSearchDto, AppError> {
    extensions::search_marketplace(&query, themes.then_some("Themes")).await
}

#[tauri::command]
async fn install_marketplace_extension(
    app: tauri::AppHandle,
    namespace: String,
    name: String,
    version: String,
    cache: State<'_, CachedExtensionScan>,
) -> Result<String, AppError> {
    let installed = extensions::install_marketplace_extension(
        &namespace,
        &name,
        &version,
        &app_extension_store_path(&app)?,
    )
    .await?;
    if let Ok(mut guard) = cache.0.lock() {
        *guard = None;
    }
    Ok(installed)
}

#[tauri::command]
fn read_extension_resource(
    resource_id: String,
    resources: State<'_, ExtensionResources>,
) -> Result<String, AppError> {
    let registered = resources.0.read().map_err(|_| {
        error(
            "STATE_POISONED",
            "Extension resource registry is unavailable",
        )
    })?;
    let resource = registered.get(&resource_id).ok_or_else(|| {
        error(
            "RESOURCE_NOT_REGISTERED",
            "Refresh installed extensions before reading this resource",
        )
    })?;
    let canonical_root = resource
        .extension_root
        .canonicalize()
        .map_err(|source| error("RESOURCE_READ_FAILED", source))?;
    let canonical_path = resource
        .path
        .canonicalize()
        .map_err(|source| error("RESOURCE_READ_FAILED", source))?;
    if !canonical_path.starts_with(&canonical_root) || !canonical_path.is_file() {
        return Err(error(
            "RESOURCE_PATH_CHANGED",
            "Extension resource is no longer inside its registered extension",
        ));
    }
    let metadata =
        fs::metadata(&canonical_path).map_err(|source| error("RESOURCE_READ_FAILED", source))?;
    if metadata.len() > 5 * 1024 * 1024 {
        return Err(error(
            "RESOURCE_TOO_LARGE",
            "Extension resources are limited to 5 MB",
        ));
    }
    fs::read_to_string(canonical_path).map_err(|source| error("RESOURCE_READ_FAILED", source))
}

fn asset_mime(path: &Path) -> Result<&'static str, AppError> {
    match path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "svg" => Ok("image/svg+xml"),
        "png" => Ok("image/png"),
        "jpg" | "jpeg" => Ok("image/jpeg"),
        "gif" => Ok("image/gif"),
        "webp" => Ok("image/webp"),
        "woff" => Ok("font/woff"),
        "woff2" => Ok("font/woff2"),
        "ttf" => Ok("font/ttf"),
        "otf" => Ok("font/otf"),
        _ => Err(error(
            "ICON_FORMAT_UNSUPPORTED",
            "Asset must be SVG, PNG, JPEG, GIF, WebP, WOFF, WOFF2, TTF, or OTF",
        )),
    }
}

/// Case-insensitive containment check that ignores Windows `\\?\` prefixes.
fn path_is_inside(root: &Path, candidate: &Path) -> bool {
    let normalize = |path: &Path| -> String {
        path.to_string_lossy()
            .trim_start_matches(r"\\?\")
            .replace('/', "\\")
            .to_ascii_lowercase()
    };
    let root_key = normalize(root);
    let candidate_key = normalize(candidate);
    candidate_key == root_key
        || candidate_key.starts_with(&(root_key.clone() + "\\"))
        || candidate_key.starts_with(&(root_key + "/"))
}

fn resolve_extension_asset_path(
    resource: &extensions::RegisteredResource,
    relative_path: &str,
) -> Result<PathBuf, AppError> {
    let root = resource
        .extension_root
        .canonicalize()
        .map_err(|source| error("RESOURCE_READ_FAILED", source))?;
    let parent = resource
        .path
        .parent()
        .ok_or_else(|| error("RESOURCE_PATH_CHANGED", "Registered resource has no parent"))?;
    let normalized = relative_path
        .trim_start_matches("./")
        .replace('\\', "/");
    // Material Icon Theme uses paths like `./../icons/file.svg` relative to dist/.
    // Try theme directory, extension root, and icons/ under the root.
    let candidates = [
        parent.join(&normalized),
        root.join(&normalized),
        root.join("icons").join(Path::new(&normalized).file_name().unwrap_or_default()),
        parent
            .join("icons")
            .join(Path::new(&normalized).file_name().unwrap_or_default()),
    ];
    let mut last_error = None;
    for candidate in candidates {
        match candidate.canonicalize() {
            Ok(path) if path.is_file() && path_is_inside(&root, &path) => return Ok(path),
            Ok(_) => {
                last_error = Some(error(
                    "RESOURCE_PATH_CHANGED",
                    "Asset is no longer inside its extension",
                ));
            }
            Err(source) => {
                last_error = Some(error("RESOURCE_READ_FAILED", source));
            }
        }
    }
    Err(last_error.unwrap_or_else(|| {
        error(
            "RESOURCE_READ_FAILED",
            format!("Icon asset not found: {normalized}"),
        )
    }))
}

fn read_asset_data_url(path: &Path) -> Result<String, AppError> {
    let bytes = fs::read(path).map_err(|source| error("RESOURCE_READ_FAILED", source))?;
    if bytes.len() > 1024 * 1024 {
        return Err(error(
            "RESOURCE_TOO_LARGE",
            "Icon/font assets are limited to 1 MB",
        ));
    }
    let mime = asset_mime(path)?;
    Ok(format!("data:{mime};base64,{}", BASE64.encode(bytes)))
}

#[tauri::command]
fn read_extension_asset(
    resource_id: String,
    relative_path: String,
    resources: State<'_, ExtensionResources>,
) -> Result<String, AppError> {
    let registered = resources.0.read().map_err(|_| {
        error(
            "STATE_POISONED",
            "Extension resource registry is unavailable",
        )
    })?;
    let resource = registered.get(&resource_id).ok_or_else(|| {
        error(
            "RESOURCE_NOT_REGISTERED",
            "Refresh extensions before reading icon assets",
        )
    })?;
    let path = resolve_extension_asset_path(resource, &relative_path)?;
    read_asset_data_url(&path)
}

/// Batch-load icon/font assets for one theme resource in a single IPC round-trip.
#[tauri::command]
async fn read_extension_assets(
    resource_id: String,
    relative_paths: Vec<String>,
    resources: State<'_, ExtensionResources>,
) -> Result<HashMap<String, String>, AppError> {
    let resource = {
        let registered = resources.0.read().map_err(|_| {
            error(
                "STATE_POISONED",
                "Extension resource registry is unavailable",
            )
        })?;
        registered.get(&resource_id).cloned().ok_or_else(|| {
            error(
                "RESOURCE_NOT_REGISTERED",
                "Refresh extensions before reading icon assets",
            )
        })?
    };

    let paths = relative_paths
        .into_iter()
        .take(2_000)
        .map(|path| path.trim_start_matches("./").replace('\\', "/"))
        .filter(|path| !path.is_empty())
        .collect::<Vec<_>>();

    tauri::async_runtime::spawn_blocking(move || {
        let mut loaded = HashMap::new();
        for relative in paths {
            if let Ok(path) = resolve_extension_asset_path(&resource, &relative) {
                if let Ok(data_url) = read_asset_data_url(&path) {
                    loaded.insert(relative, data_url);
                }
            }
        }
        Ok(loaded)
    })
    .await
    .map_err(|source| error("ASSET_BATCH_TASK_FAILED", source))?
}

#[tauri::command]
fn load_extension_theme(
    resource_id: String,
    resources: State<'_, ExtensionResources>,
) -> Result<serde_json::Value, AppError> {
    let registered = resources.0.read().map_err(|_| {
        error(
            "STATE_POISONED",
            "Extension resource registry is unavailable",
        )
    })?;
    let resource = registered.get(&resource_id).ok_or_else(|| {
        error(
            "RESOURCE_NOT_REGISTERED",
            "Refresh extensions before loading this theme",
        )
    })?;
    extensions::load_theme(resource)
}

#[tauri::command]
fn extension_host_status(
    host: State<'_, extensions::ExtensionHostManager>,
) -> extensions::ExtensionHostStatus {
    host.status()
}

#[tauri::command]
fn set_workspace_trust(
    trusted: bool,
    host: State<'_, extensions::ExtensionHostManager>,
) -> extensions::ExtensionHostStatus {
    host.set_workspace_trust(trusted);
    host.status()
}

#[tauri::command]
fn start_extension_host(
    app: tauri::AppHandle,
    workspace_folder: Option<String>,
    extensions_list: Vec<extensions::HostExtensionDescriptor>,
    host: State<'_, extensions::ExtensionHostManager>,
) -> Result<extensions::ExtensionHostStatus, AppError> {
    // Validate mains stay inside their roots before spawning Node.
    let mut validated = Vec::new();
    for item in extensions_list {
        if !item.enabled || item.main.trim().is_empty() || item.extension_path.trim().is_empty() {
            continue;
        }
        let main_path = extensions::resolve_extension_main(&item.extension_path, &item.main)?;
        let mut next = item;
        next.main = main_path
            .file_name()
            .and_then(|value| value.to_str())
            .map(|value| format!("./{value}"))
            .unwrap_or(next.main);
        // Prefer path relative to extension root for host require.
        if let Ok(root) = PathBuf::from(&next.extension_path).canonicalize() {
            if let Ok(relative) = main_path.strip_prefix(&root) {
                next.main = format!("./{}", relative.to_string_lossy().replace('\\', "/"));
            }
        }
        validated.push(next);
    }
    host.start(app, workspace_folder, validated)
}

#[tauri::command]
fn stop_extension_host(
    host: State<'_, extensions::ExtensionHostManager>,
) -> Result<bool, AppError> {
    host.stop()
}

#[tauri::command]
fn extension_host_execute_command(
    command: String,
    args: Option<serde_json::Value>,
    host: State<'_, extensions::ExtensionHostManager>,
) -> Result<serde_json::Value, AppError> {
    host.execute_command(&command, args.unwrap_or(serde_json::Value::Null))
}

#[tauri::command]
fn extension_host_activate(
    extension_id: String,
    host: State<'_, extensions::ExtensionHostManager>,
) -> Result<serde_json::Value, AppError> {
    host.activate_extension(&extension_id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AllowedRoots::default())
        .manage(ExtensionResources::default())
        .manage(CachedExtensionScan::default())
        .manage(extensions::ExtensionHostManager::default())
        .manage(lsp::LspManager::default())
        .manage(project_runner::ProjectRunManager::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            select_folder,
            read_directory,
            search_project_files,
            read_text_file,
            stat_text_file,
            write_text_file,
            list_installed_extensions,
            install_extension,
            uninstall_extension,
            search_extension_marketplace,
            install_marketplace_extension,
            read_extension_resource,
            read_extension_asset,
            read_extension_assets,
            load_extension_theme,
            list_recent_projects,
            open_recent_project,
            list_language_servers,
            install_language_server,
            list_project_runners,
            start_project_runner,
            stop_project_runner,
            lsp_open_document,
            lsp_change_document,
            lsp_close_document,
            lsp_save_document,
            lsp_format_document,
            lsp_definition,
            lsp_hover,
            lsp_completion,
            lsp_references,
            lsp_rename,
            extension_host_status,
            set_workspace_trust,
            start_extension_host,
            stop_extension_host,
            extension_host_execute_command,
            extension_host_activate
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                window.set_title("Atom")?;
                // Keep the webview active so GPU compositing is not suspended when focus moves.
                let _ = window.set_focus();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Atom");
}

#[cfg(test)]
mod file_tests {
    use super::*;

    #[test]
    fn indexes_project_files_and_skips_heavy_directories() {
        let root = std::env::temp_dir().join(format!(
            "atom-index-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("node_modules").join("pkg")).unwrap();
        fs::write(root.join("src").join("main.rs"), "fn main() {}").unwrap();
        fs::write(
            root.join("node_modules").join("pkg").join("index.js"),
            "export {}",
        )
        .unwrap();
        fs::write(root.join("README.md"), "# demo").unwrap();

        let files = collect_project_files(&root, 100).unwrap();
        let paths = files
            .iter()
            .map(|file| file.relative.replace('\\', "/"))
            .collect::<Vec<_>>();
        assert!(paths.iter().any(|path| path.ends_with("src/main.rs")
            || path.ends_with("src\\main.rs")
            || path.contains("main.rs")));
        assert!(paths.iter().any(|path| path.contains("README.md")));
        assert!(!paths.iter().any(|path| path.contains("node_modules")));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn replaces_existing_text_without_leaving_save_artifacts() {
        let root = std::env::temp_dir().join(format!(
            "atom-save-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("document.txt");
        fs::write(&path, "before").unwrap();

        replace_text_file(&path, "after\n").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "after\n");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn directory_listing_is_shallow_for_large_workspace_responsiveness() {
        let root = std::env::temp_dir().join(format!(
            "atom-tree-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let nested = root.join("first").join("second");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("deep.txt"), "content").unwrap();

        let listing = build_tree(&root, true).unwrap();
        let first = listing
            .children
            .iter()
            .find(|entry| entry.name == "first")
            .unwrap();

        assert!(first.children.is_empty());
        fs::remove_dir_all(root).unwrap();
    }
}
