use crate::{
    error,
    language_servers::{self, ServerDefinition},
    AppError,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{
        atomic::{AtomicI64, Ordering},
        mpsc, Arc, Mutex, RwLock,
    },
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter};
use url::Url;

#[derive(Default)]
pub struct LspManager {
    servers: RwLock<HashMap<String, ServerProcess>>,
    /// path → (languageId, version) for re-attach after install
    open_documents: RwLock<HashMap<String, OpenDocument>>,
}

struct OpenDocument {
    root: PathBuf,
    language: String,
    version: i32,
    text: String,
}

struct ServerProcess {
    child: Child,
    stdin: Arc<Mutex<ChildStdin>>,
    pending: Arc<Mutex<HashMap<i64, mpsc::Sender<Value>>>>,
    next_id: AtomicI64,
    root_path: PathBuf,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LspEvent {
    server_id: String,
    message: Value,
}

/// Strip Windows `\\?\` verbatim prefix so paths match VS Code / Node / TS/Pyright expectations.
pub fn normalize_path(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    #[cfg(windows)]
    {
        let stripped = raw
            .strip_prefix(r"\\?\UNC\")
            .map(|rest| format!(r"\\{rest}"))
            .or_else(|| raw.strip_prefix(r"\\?\").map(|rest| rest.to_string()));
        if let Some(value) = stripped {
            return PathBuf::from(value);
        }
    }
    path.to_path_buf()
}

pub fn resolve_path(path: &Path) -> Result<PathBuf, AppError> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| error("LSP_PATH_FAILED", e))?
            .join(path)
    };
    let resolved = if absolute.exists() {
        absolute
            .canonicalize()
            .map_err(|e| error("LSP_PATH_FAILED", e))?
    } else {
        absolute
    };
    Ok(normalize_path(&resolved))
}

fn uri(path: &Path) -> Result<String, AppError> {
    let normalized = resolve_path(path).unwrap_or_else(|_| normalize_path(path));
    Url::from_file_path(&normalized)
        .map(|u| u.to_string())
        .map_err(|_| {
            error(
                "LSP_URI_FAILED",
                format!("Unable to create file URI for {}", normalized.display()),
            )
        })
}

fn root_path_string(path: &Path) -> String {
    normalize_path(path).to_string_lossy().replace('\\', "/")
}

fn send(stdin: &Arc<Mutex<ChildStdin>>, message: &Value) -> Result<(), AppError> {
    let body = serde_json::to_vec(message).map_err(|e| error("LSP_ENCODE_FAILED", e))?;
    let mut writer = stdin
        .lock()
        .map_err(|_| error("STATE_POISONED", "Language server input is unavailable"))?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len())
        .map_err(|e| error("LSP_WRITE_FAILED", e))?;
    writer
        .write_all(&body)
        .map_err(|e| error("LSP_WRITE_FAILED", e))?;
    writer.flush().map_err(|e| error("LSP_WRITE_FAILED", e))
}

fn read_message(reader: &mut BufReader<ChildStdout>) -> std::io::Result<Option<Value>> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some(v) = line.strip_prefix("Content-Length:") {
            length = v.trim().parse().ok();
        }
    }
    let Some(length) = length else {
        return Ok(None);
    };
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(serde_json::from_slice(&body).ok())
}

fn configuration_value(section: Option<&str>, language: &str) -> Value {
    match section.unwrap_or("") {
        "typescript" | "javascript" | "js/ts" => json!({}),
        "python" | "python.analysis" | "pyright" => json!({
            "analysis": {
                "autoSearchPaths": true,
                "useLibraryCodeForTypes": true,
                "diagnosticMode": "workspace",
                "typeCheckingMode": "basic"
            }
        }),
        "svelte" => json!({}),
        "gopls" | "go" => json!({}),
        "rust-analyzer" => json!({}),
        "" if language == "python" => json!({
            "python": {
                "analysis": {
                    "autoSearchPaths": true,
                    "diagnosticMode": "workspace",
                    "typeCheckingMode": "basic"
                }
            }
        }),
        _ => json!({}),
    }
}

/// Language id to send in didOpen for a given server + document language.
fn open_language_id(server: &ServerDefinition, document_language: &str) -> &'static str {
    // Prefer the document's language if the server accepts it; else first claimed id.
    if server
        .language_ids
        .iter()
        .any(|id| *id == document_language)
    {
        // Need a 'static str — map known document languages.
        match document_language {
            "javascript" => "javascript",
            "javascriptreact" => "javascriptreact",
            "typescript" => "typescript",
            "typescriptreact" => "typescriptreact",
            "python" => "python",
            "go" => "go",
            "rust" => "rust",
            "svelte" => "svelte",
            "vue" => "vue",
            "c" => "c",
            "cpp" => "cpp",
            _ => server.language_ids.first().copied().unwrap_or("plaintext"),
        }
    } else {
        server.language_ids.first().copied().unwrap_or("plaintext")
    }
}

impl LspManager {
    fn ensure_server(
        &self,
        app: &AppHandle,
        server: &ServerDefinition,
        root: &Path,
    ) -> Result<(), AppError> {
        let root = resolve_path(root)?;
        let root_uri = uri(&root)?;

        {
            let servers = self
                .servers
                .read()
                .map_err(|_| error("STATE_POISONED", "Language server registry is unavailable"))?;
            if let Some(existing) = servers.get(server.id) {
                if normalize_path(&existing.root_path) == root {
                    return Ok(());
                }
            }
        }

        if let Ok(mut servers) = self.servers.write() {
            if let Some(mut old) = servers.remove(server.id) {
                let _ = old.child.kill();
                let _ = old.child.wait();
            }
        }

        language_servers::prepare_paths();
        let binary = language_servers::resolve_binary(server.command).ok_or_else(|| {
            error(
                "LSP_START_FAILED",
                format!(
                    "Could not find `{}` on PATH. Install with: {}",
                    server.command, server.install_hint
                ),
            )
        })?;

        let mut command = Command::new(&binary);
        language_servers::configure_command(&mut command);
        command
            .args(server.arguments)
            .current_dir(&root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW — also helps .cmd via absolute path
            command.creation_flags(0x08000000);
        }

        let mut child = command.spawn().map_err(|e| {
            error(
                "LSP_START_FAILED",
                format!("{} ({}): {e}", server.command, binary.display()),
            )
        })?;
        let stdin = Arc::new(Mutex::new(
            child
                .stdin
                .take()
                .ok_or_else(|| error("LSP_START_FAILED", "Missing stdin"))?,
        ));
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| error("LSP_START_FAILED", "Missing stdout"))?;

        let folder_name = root
            .file_name()
            .unwrap_or(root.as_os_str())
            .to_string_lossy()
            .into_owned();
        let root_path_param = root_path_string(&root);

        send(
            &stdin,
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "processId": std::process::id(),
                    "clientInfo": { "name": "atom-tauri", "version": "0.1.0" },
                    "locale": "en",
                    "rootPath": root_path_param,
                    "rootUri": root_uri,
                    "capabilities": {
                        "workspace": {
                            "applyEdit": true,
                            "workspaceEdit": { "documentChanges": true },
                            "didChangeConfiguration": { "dynamicRegistration": true },
                            "didChangeWatchedFiles": { "dynamicRegistration": true },
                            "configuration": true,
                            "workspaceFolders": true
                        },
                        "textDocument": {
                            "publishDiagnostics": {
                                "relatedInformation": true,
                                "tagSupport": { "valueSet": [1, 2] },
                                "versionSupport": true
                            },
                            "synchronization": {
                                "dynamicRegistration": true,
                                "willSave": true,
                                "willSaveWaitUntil": true,
                                "didSave": true
                            },
                            "completion": {
                                "dynamicRegistration": true,
                                "completionItem": {
                                    "snippetSupport": true,
                                    "documentationFormat": ["markdown", "plaintext"]
                                },
                                "contextSupport": true
                            },
                            "hover": {
                                "dynamicRegistration": true,
                                "contentFormat": ["markdown", "plaintext"]
                            },
                            "definition": { "dynamicRegistration": true, "linkSupport": true },
                            "typeDefinition": { "dynamicRegistration": true, "linkSupport": true },
                            "implementation": { "dynamicRegistration": true, "linkSupport": true },
                            "references": { "dynamicRegistration": true },
                            "documentHighlight": { "dynamicRegistration": true },
                            "documentSymbol": { "dynamicRegistration": true },
                            "codeAction": { "dynamicRegistration": true },
                            "formatting": { "dynamicRegistration": true },
                            "rangeFormatting": { "dynamicRegistration": true },
                            "rename": { "dynamicRegistration": true },
                            "signatureHelp": { "dynamicRegistration": true }
                        },
                        "window": {
                            "workDoneProgress": true,
                            "showMessage": { "messageActionItem": { "additionalPropertiesSupport": true } }
                        },
                        "general": { "positionEncodings": ["utf-16"] }
                    },
                    "initializationOptions": {},
                    "trace": "off",
                    "workspaceFolders": [{ "uri": root_uri, "name": folder_name }]
                }
            }),
        )?;

        let mut reader = BufReader::new(stdout);
        loop {
            let response = read_message(&mut reader)
                .map_err(|source| error("LSP_INITIALIZE_FAILED", source))?
                .ok_or_else(|| {
                    error(
                        "LSP_INITIALIZE_FAILED",
                        format!("{} closed during initialization", server.name),
                    )
                })?;
            if response.get("id").and_then(Value::as_i64) == Some(1) {
                if let Some(server_error) = response.get("error") {
                    return Err(error("LSP_INITIALIZE_FAILED", server_error));
                }
                break;
            }
        }

        send(
            &stdin,
            &json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        )?;
        send(
            &stdin,
            &json!({
                "jsonrpc": "2.0",
                "method": "workspace/didChangeConfiguration",
                "params": { "settings": configuration_value(None, server.language_ids.first().copied().unwrap_or("")) }
            }),
        )?;

        let app = app.clone();
        let server_id = server.id.to_string();
        let event_id = server_id.clone();
        let language_owned = server.language_ids.first().unwrap_or(&"").to_string();
        let pending = Arc::new(Mutex::new(HashMap::<i64, mpsc::Sender<Value>>::new()));
        let reader_pending = pending.clone();
        let reader_stdin = stdin.clone();
        let folders = json!([{ "uri": root_uri, "name": folder_name }]);
        let folders_for_reader = folders.clone();

        thread::spawn(move || {
            while let Ok(Some(message)) = read_message(&mut reader) {
                if let (Some(id), Some(method)) = (
                    message.get("id").cloned(),
                    message.get("method").and_then(Value::as_str),
                ) {
                    let result = match method {
                        "workspace/configuration" => {
                            let items = message
                                .pointer("/params/items")
                                .and_then(Value::as_array)
                                .cloned()
                                .unwrap_or_default();
                            Value::Array(
                                items
                                    .iter()
                                    .map(|item| {
                                        let section = item.get("section").and_then(Value::as_str);
                                        configuration_value(section, &language_owned)
                                    })
                                    .collect(),
                            )
                        }
                        "workspace/workspaceFolders" => folders_for_reader.clone(),
                        "workspace/applyEdit" => {
                            json!({"applied":false,"failureReason":"Workspace edits are not enabled yet"})
                        }
                        "client/registerCapability"
                        | "client/unregisterCapability"
                        | "window/workDoneProgress/create"
                        | "window/showMessageRequest" => Value::Null,
                        _ => Value::Null,
                    };
                    let _ = send(
                        &reader_stdin,
                        &json!({"jsonrpc":"2.0","id":id,"result":result}),
                    );
                    continue;
                }
                if let Some(id) = message.get("id").and_then(Value::as_i64) {
                    if let Some(sender) = reader_pending
                        .lock()
                        .ok()
                        .and_then(|mut requests| requests.remove(&id))
                    {
                        let _ = sender.send(message);
                        continue;
                    }
                }
                let _ = app.emit(
                    "lsp-message",
                    LspEvent {
                        server_id: event_id.clone(),
                        message,
                    },
                );
            }
        });

        self.servers
            .write()
            .map_err(|_| error("STATE_POISONED", "Language server registry is unavailable"))?
            .insert(
                server_id,
                ServerProcess {
                    child,
                    stdin,
                    pending,
                    next_id: AtomicI64::new(2),
                    root_path: root,
                },
            );
        Ok(())
    }

    pub fn open(
        &self,
        app: &AppHandle,
        path: &Path,
        root: &Path,
        language: &str,
        text: &str,
    ) -> Result<(), AppError> {
        let file = resolve_path(path)?;
        let mut workspace = resolve_path(root).unwrap_or_else(|_| normalize_path(root));
        if !file.starts_with(&workspace) {
            if let Some(parent) = file.parent() {
                workspace = parent.to_path_buf();
            }
        }
        let file_uri = uri(&file)?;
        let servers = language_servers::servers_for_language(language);
        if servers.is_empty() {
            return Err(error("LSP_UNSUPPORTED_LANGUAGE", language));
        }

        let mut started = 0usize;
        let mut last_error: Option<AppError> = None;
        for server in &servers {
            // Only attach installed servers; skip missing ones so multi-LSP still works.
            if language_servers::resolve_binary(server.command).is_none() {
                continue;
            }
            match self.ensure_server(app, server, &workspace) {
                Ok(()) => {
                    let language_id = open_language_id(server, language);
                    if let Ok(servers_map) = self.servers.read() {
                        if let Some(process) = servers_map.get(server.id) {
                            let _ = send(
                                &process.stdin,
                                &json!({
                                    "jsonrpc": "2.0",
                                    "method": "textDocument/didOpen",
                                    "params": {
                                        "textDocument": {
                                            "uri": file_uri,
                                            "languageId": language_id,
                                            "version": 1,
                                            "text": text
                                        }
                                    }
                                }),
                            );
                            started += 1;
                        }
                    }
                }
                Err(error) => last_error = Some(error),
            }
        }

        if let Ok(mut docs) = self.open_documents.write() {
            docs.insert(
                file.to_string_lossy().into_owned(),
                OpenDocument {
                    root: workspace,
                    language: language.to_string(),
                    version: 1,
                    text: text.to_string(),
                },
            );
        }

        if started == 0 {
            return Err(last_error.unwrap_or_else(|| {
                error(
                    "LSP_NOT_INSTALLED",
                    format!("No language server installed for `{language}`"),
                )
            }));
        }
        Ok(())
    }

    /// Re-open all tracked documents on newly available servers (called after install).
    pub fn reattach_open_documents(&self, app: &AppHandle) -> Result<usize, AppError> {
        let snapshot: Vec<(String, OpenDocument)> = self
            .open_documents
            .read()
            .map_err(|_| error("STATE_POISONED", "Open document registry is unavailable"))?
            .iter()
            .map(|(path, doc)| {
                (
                    path.clone(),
                    OpenDocument {
                        root: doc.root.clone(),
                        language: doc.language.clone(),
                        version: doc.version,
                        text: doc.text.clone(),
                    },
                )
            })
            .collect();
        let mut attached = 0usize;
        for (path, doc) in snapshot {
            if self
                .open(app, Path::new(&path), &doc.root, &doc.language, &doc.text)
                .is_ok()
            {
                attached += 1;
            }
        }
        Ok(attached)
    }

    pub fn change(
        &self,
        path: &Path,
        language: &str,
        version: i32,
        text: &str,
    ) -> Result<(), AppError> {
        let file_uri = uri(path)?;
        let servers = language_servers::servers_for_language(language);
        let servers_map = self
            .servers
            .read()
            .map_err(|_| error("STATE_POISONED", "Language server registry is unavailable"))?;
        for server in servers {
            if let Some(process) = servers_map.get(server.id) {
                let _ = send(
                    &process.stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "method": "textDocument/didChange",
                        "params": {
                            "textDocument": { "uri": file_uri, "version": version },
                            "contentChanges": [{ "text": text }]
                        }
                    }),
                );
            }
        }
        if let Ok(mut docs) = self.open_documents.write() {
            let key = resolve_path(path)
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_else(|_| path.to_string_lossy().into_owned());
            if let Some(doc) = docs.get_mut(&key) {
                doc.version = version;
                doc.text = text.to_string();
            }
        }
        Ok(())
    }

    pub fn close(&self, path: &Path, language: &str) -> Result<(), AppError> {
        let file_uri = uri(path)?;
        let servers = language_servers::servers_for_language(language);
        let servers_map = self
            .servers
            .read()
            .map_err(|_| error("STATE_POISONED", "Language server registry is unavailable"))?;
        for server in servers {
            if let Some(process) = servers_map.get(server.id) {
                let _ = send(
                    &process.stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "method": "textDocument/didClose",
                        "params": { "textDocument": { "uri": file_uri } }
                    }),
                );
            }
        }
        if let Ok(mut docs) = self.open_documents.write() {
            let key = resolve_path(path)
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_else(|_| path.to_string_lossy().into_owned());
            docs.remove(&key);
        }
        Ok(())
    }

    pub fn save(&self, path: &Path, language: &str) -> Result<(), AppError> {
        let file_uri = uri(path)?;
        let servers = language_servers::servers_for_language(language);
        let servers_map = self
            .servers
            .read()
            .map_err(|_| error("STATE_POISONED", "Language server registry is unavailable"))?;
        for server in servers {
            if let Some(process) = servers_map.get(server.id) {
                let _ = send(
                    &process.stdin,
                    &json!({
                        "jsonrpc": "2.0",
                        "method": "textDocument/didSave",
                        "params": { "textDocument": { "uri": file_uri } }
                    }),
                );
            }
        }
        Ok(())
    }

    pub fn format(&self, path: &Path, language: &str) -> Result<Value, AppError> {
        self.request_first(
            path,
            language,
            "textDocument/formatting",
            json!({
                "textDocument": { "uri": uri(path)? },
                "options": {
                    "tabSize": 2,
                    "insertSpaces": true,
                    "trimTrailingWhitespace": true,
                    "insertFinalNewline": true,
                    "trimFinalNewlines": true
                }
            }),
            Duration::from_secs(8),
        )
    }

    pub fn definition(
        &self,
        path: &Path,
        language: &str,
        line: u32,
        character: u32,
    ) -> Result<Value, AppError> {
        self.request_first(
            path,
            language,
            "textDocument/definition",
            json!({
                "textDocument": { "uri": uri(path)? },
                "position": { "line": line, "character": character }
            }),
            Duration::from_secs(5),
        )
    }

    pub fn hover(
        &self,
        path: &Path,
        language: &str,
        line: u32,
        character: u32,
    ) -> Result<Value, AppError> {
        // Merge markdown from all attached servers (VS Code multi-client style).
        let servers = language_servers::servers_for_language(language);
        let file_uri = uri(path)?;
        let params = json!({
            "textDocument": { "uri": file_uri },
            "position": { "line": line, "character": character }
        });
        let mut parts: Vec<String> = Vec::new();
        for server in servers {
            if let Ok(result) = self.request_server(
                server.id,
                "textDocument/hover",
                params.clone(),
                Duration::from_secs(5),
            ) {
                if let Some(text) = hover_text(&result) {
                    if !text.trim().is_empty() {
                        parts.push(text);
                    }
                }
            }
        }
        if parts.is_empty() {
            return Ok(Value::Null);
        }
        Ok(json!({
            "contents": {
                "kind": "markdown",
                "value": parts.join("\n\n---\n\n")
            }
        }))
    }

    pub fn completion(
        &self,
        path: &Path,
        language: &str,
        line: u32,
        character: u32,
    ) -> Result<Value, AppError> {
        self.request_first(
            path,
            language,
            "textDocument/completion",
            json!({
                "textDocument": { "uri": uri(path)? },
                "position": { "line": line, "character": character },
                "context": { "triggerKind": 1 }
            }),
            Duration::from_secs(5),
        )
    }

    pub fn references(
        &self,
        path: &Path,
        language: &str,
        line: u32,
        character: u32,
    ) -> Result<Value, AppError> {
        self.request_first(
            path,
            language,
            "textDocument/references",
            json!({
                "textDocument": { "uri": uri(path)? },
                "position": { "line": line, "character": character },
                "context": { "includeDeclaration": true }
            }),
            Duration::from_secs(8),
        )
    }

    pub fn rename(
        &self,
        path: &Path,
        language: &str,
        line: u32,
        character: u32,
        new_name: &str,
    ) -> Result<Value, AppError> {
        self.request_first(
            path,
            language,
            "textDocument/rename",
            json!({
                "textDocument": { "uri": uri(path)? },
                "position": { "line": line, "character": character },
                "newName": new_name
            }),
            Duration::from_secs(8),
        )
    }

    fn request_first(
        &self,
        path: &Path,
        language: &str,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, AppError> {
        let _ = uri(path)?;
        let servers = language_servers::servers_for_language(language);
        let mut last_error = None;
        for server in servers {
            match self.request_server(server.id, method, params.clone(), timeout) {
                Ok(value) if !value.is_null() => return Ok(value),
                Ok(_) => continue,
                Err(error) => last_error = Some(error),
            }
        }
        Err(last_error.unwrap_or_else(|| error("LSP_NOT_RUNNING", language)))
    }

    fn request_server(
        &self,
        server_id: &str,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> Result<Value, AppError> {
        let servers = self
            .servers
            .read()
            .map_err(|_| error("STATE_POISONED", "Language server registry is unavailable"))?;
        let process = servers
            .get(server_id)
            .ok_or_else(|| error("LSP_NOT_RUNNING", server_id))?;
        let id = process.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = mpsc::channel();
        process
            .pending
            .lock()
            .map_err(|_| error("STATE_POISONED", "LSP request registry is unavailable"))?
            .insert(id, sender);
        send(
            &process.stdin,
            &json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}),
        )?;
        let response = receiver
            .recv_timeout(timeout)
            .map_err(|_| error("LSP_REQUEST_TIMEOUT", format!("{method} timed out")))?;
        if let Some(server_error) = response.get("error") {
            return Err(error("LSP_REQUEST_FAILED", server_error));
        }
        Ok(response.get("result").cloned().unwrap_or(Value::Null))
    }
}

fn hover_text(result: &Value) -> Option<String> {
    if result.is_null() {
        return None;
    }
    let contents = result.get("contents")?;
    if let Some(text) = contents.as_str() {
        return Some(text.to_string());
    }
    if let Some(value) = contents.get("value").and_then(Value::as_str) {
        return Some(value.to_string());
    }
    if let Some(items) = contents.as_array() {
        let joined = items
            .iter()
            .filter_map(|item| {
                item.as_str().map(str::to_string).or_else(|| {
                    item.get("value")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        if joined.is_empty() {
            None
        } else {
            Some(joined)
        }
    } else {
        None
    }
}

impl Drop for LspManager {
    fn drop(&mut self) {
        if let Ok(servers) = self.servers.get_mut() {
            for process in servers.values_mut() {
                let _ = process.child.kill();
                let _ = process.child.wait();
            }
        }
    }
}
