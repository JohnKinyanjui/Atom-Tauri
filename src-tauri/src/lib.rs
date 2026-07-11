use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::RwLock,
};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

mod extensions;
mod language_servers;
mod lsp;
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

fn build_tree(path: &Path, depth: usize) -> Result<DirectoryEntryDto, AppError> {
    let metadata = fs::metadata(path).map_err(|source| error("READ_FAILED", source))?;
    let directory = metadata.is_dir();
    let mut children = Vec::new();
    if directory && depth < 8 {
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
            if let Ok(entry) = build_tree(&child, depth + 1) {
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
fn select_folder(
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
    recent_projects::record(&app_database_path(&app)?, &normalized)?;
    build_tree(&normalized, 0).map(Some)
}

#[tauri::command]
fn list_recent_projects(
    app: tauri::AppHandle,
) -> Result<Vec<recent_projects::RecentProjectDto>, AppError> {
    recent_projects::list(&app_database_path(&app)?)
}

#[tauri::command]
fn open_recent_project(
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
    recent_projects::record(&app_database_path(&app)?, &canonical)?;
    build_tree(&canonical, 0)
}

#[tauri::command]
fn list_language_servers() -> Vec<language_servers::LanguageServerDto> {
    language_servers::detect()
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
fn read_directory(
    path: String,
    roots: State<'_, AllowedRoots>,
) -> Result<DirectoryEntryDto, AppError> {
    let path = ensure_allowed(Path::new(&path), &roots)?;
    build_tree(&path, 0)
}

#[tauri::command]
fn read_text_file(path: String, roots: State<'_, AllowedRoots>) -> Result<String, AppError> {
    let path = ensure_allowed(Path::new(&path), &roots)?;
    let metadata = fs::metadata(&path).map_err(|source| error("READ_FAILED", source))?;
    if metadata.len() > 5 * 1024 * 1024 {
        return Err(error(
            "FILE_TOO_LARGE",
            "Files larger than 5 MB are not opened in this milestone",
        ));
    }
    fs::read_to_string(path).map_err(|source| error("INVALID_UTF8", source))
}

#[tauri::command]
fn write_text_file(
    path: String,
    text: String,
    roots: State<'_, AllowedRoots>,
) -> Result<(), AppError> {
    let path = ensure_allowed(Path::new(&path), &roots)?;
    if !path.is_file() {
        return Err(error("NOT_A_FILE", "Only existing files can be saved"));
    }
    fs::write(path, text).map_err(|source| error("WRITE_FAILED", source))
}

#[tauri::command]
fn list_installed_extensions(
    app: tauri::AppHandle,
    resources: State<'_, ExtensionResources>,
) -> Result<extensions::ExtensionScanResult, AppError> {
    let extension_root = app_extension_store_path(&app)?;
    let mut result = extensions::scan_extension_directory(&extension_root);

    // Only load the curated Atom built-in language/theme packs shipped with the app.
    // Never fall back to a full VS Code checkout — those packages do not run as Atom
    // extensions and flood the Packages UI with non-functional entries.
    let packaged_builtins = app
        .path()
        .resource_dir()
        .ok()
        .map(|path| path.join("builtin-extensions"));
    let development_builtins =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("builtin-extensions");
    let builtin_root = packaged_builtins
        .filter(|path| path.is_dir())
        .or_else(|| {
            if development_builtins.is_dir() {
                Some(development_builtins)
            } else {
                None
            }
        });
    if let Some(builtin_root) = builtin_root {
        let builtins = extensions::scan_extension_directory(&builtin_root);
        let mut known_ids = result
            .extensions
            .iter()
            .map(|extension| extension.id.clone())
            .collect::<HashSet<_>>();
        for mut extension in builtins.extensions {
            extension.source = "builtin".to_string();
            // Built-ins only contribute grammars/themes; mark capabilities honestly.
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
    Ok(result)
}

#[tauri::command]
fn install_extension(app: tauri::AppHandle) -> Result<Option<String>, AppError> {
    let selected = app
        .dialog()
        .file()
        .add_filter("VS Code Extension", &["vsix"])
        .blocking_pick_file();
    let Some(path) = selected.and_then(|value| value.into_path().ok()) else {
        return Ok(None);
    };
    extensions::install_vsix(&path, &app_extension_store_path(&app)?).map(Some)
}

#[tauri::command]
fn uninstall_extension(app: tauri::AppHandle, extension_id: String) -> Result<bool, AppError> {
    extensions::uninstall_extension(&app_extension_store_path(&app)?, &extension_id)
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
) -> Result<String, AppError> {
    extensions::install_marketplace_extension(
        &namespace,
        &name,
        &version,
        &app_extension_store_path(&app)?,
    )
    .await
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
    let root = resource
        .extension_root
        .canonicalize()
        .map_err(|source| error("RESOURCE_READ_FAILED", source))?;
    let parent = resource
        .path
        .parent()
        .ok_or_else(|| error("RESOURCE_PATH_CHANGED", "Registered resource has no parent"))?;
    let path = parent
        .join(&relative_path)
        .canonicalize()
        .or_else(|_| root.join(&relative_path).canonicalize())
        .map_err(|source| error("RESOURCE_READ_FAILED", source))?;
    if !path.starts_with(&root) || !path.is_file() {
        return Err(error(
            "RESOURCE_PATH_CHANGED",
            "Asset is no longer inside its extension",
        ));
    }
    let bytes = fs::read(&path).map_err(|source| error("RESOURCE_READ_FAILED", source))?;
    if bytes.len() > 512 * 1024 {
        return Err(error(
            "RESOURCE_TOO_LARGE",
            "Icon assets are limited to 512 KB",
        ));
    }
    let mime = match path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => {
            return Err(error(
                "ICON_FORMAT_UNSUPPORTED",
                "Icon must be SVG, PNG, JPEG, GIF, or WebP",
            ))
        }
    };
    Ok(format!("data:{mime};base64,{}", BASE64.encode(bytes)))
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AllowedRoots::default())
        .manage(ExtensionResources::default())
        .manage(lsp::LspManager::default())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            select_folder,
            read_directory,
            read_text_file,
            write_text_file,
            list_installed_extensions,
            install_extension,
            uninstall_extension,
            search_extension_marketplace,
            install_marketplace_extension,
            read_extension_resource,
            read_extension_asset,
            load_extension_theme,
            list_recent_projects,
            open_recent_project,
            list_language_servers,
            install_language_server,
            lsp_open_document,
            lsp_change_document,
            lsp_close_document,
            lsp_save_document,
            lsp_format_document,
            lsp_definition,
            lsp_hover
        ])
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                window.set_title("Atom")?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Atom");
}
