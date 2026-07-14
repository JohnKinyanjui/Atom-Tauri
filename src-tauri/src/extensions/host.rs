//! Isolated Node.js extension host lifecycle and JSON-RPC transport.
//!
//! Extensions never load in the webview or the Rust process. The host is a child
//! Node process that speaks a versioned newline-delimited JSON protocol.

use crate::{error, language_servers, AppError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    env,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicI64, AtomicU64, Ordering},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter};

const PROTOCOL_VERSION: u32 = 1;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
const STARTUP_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostExtensionDescriptor {
    pub id: String,
    pub display_name: String,
    pub version: String,
    pub extension_path: String,
    pub main: String,
    pub activation_events: Vec<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionHostStatus {
    pub running: bool,
    pub trusted: bool,
    pub node_path: Option<String>,
    pub host_script: Option<String>,
    pub pid: Option<u32>,
    pub activated: Vec<String>,
    pub last_error: Option<String>,
    pub protocol_version: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceTrustState {
    Restricted,
    Trusted,
}

struct PendingRequest {
    sender: mpsc::Sender<Result<Value, AppError>>,
}

struct HostProcess {
    child: Child,
    stdin: Arc<Mutex<ChildStdin>>,
    pending: Arc<Mutex<HashMap<i64, PendingRequest>>>,
    next_id: AtomicI64,
    activated: Arc<Mutex<Vec<String>>>,
}

#[derive(Default)]
pub struct ExtensionHostManager {
    process: Mutex<Option<HostProcess>>,
    trust: Mutex<WorkspaceTrustState>,
    last_error: Mutex<Option<String>>,
    /// Monotonic generation so late reader threads exit cleanly after restart.
    generation: AtomicU64,
}

impl Default for WorkspaceTrustState {
    fn default() -> Self {
        Self::Restricted
    }
}

impl ExtensionHostManager {
    pub fn status(&self) -> ExtensionHostStatus {
        let process = self.process.lock().ok();
        let running = process
            .as_ref()
            .and_then(|guard| guard.as_ref())
            .is_some();
        let pid = process
            .as_ref()
            .and_then(|guard| guard.as_ref())
            .map(|host| host.child.id());
        let activated = process
            .as_ref()
            .and_then(|guard| guard.as_ref())
            .and_then(|host| host.activated.lock().ok().map(|items| items.clone()))
            .unwrap_or_default();
        let trusted = matches!(
            self.trust.lock().map(|value| *value).unwrap_or(WorkspaceTrustState::Restricted),
            WorkspaceTrustState::Trusted
        );
        ExtensionHostStatus {
            running,
            trusted,
            node_path: resolve_node_binary().map(|path| path.display().to_string()),
            host_script: resolve_host_script().map(|path| path.display().to_string()),
            pid,
            activated,
            last_error: self.last_error.lock().ok().and_then(|value| value.clone()),
            protocol_version: PROTOCOL_VERSION,
        }
    }

    pub fn set_workspace_trust(&self, trusted: bool) {
        if let Ok(mut trust) = self.trust.lock() {
            *trust = if trusted {
                WorkspaceTrustState::Trusted
            } else {
                WorkspaceTrustState::Restricted
            };
        }
        if !trusted {
            let _ = self.stop();
        }
    }

    pub fn is_trusted(&self) -> bool {
        matches!(
            self.trust.lock().map(|value| *value).unwrap_or(WorkspaceTrustState::Restricted),
            WorkspaceTrustState::Trusted
        )
    }

    pub fn stop(&self) -> Result<bool, AppError> {
        self.generation.fetch_add(1, Ordering::SeqCst);
        let mut slot = self
            .process
            .lock()
            .map_err(|_| error("STATE_POISONED", "Extension host state is unavailable"))?;
        if let Some(mut host) = slot.take() {
            let _ = send_notification(
                &host.stdin,
                "shutdown",
                json!({ "reason": "editor-stop" }),
            );
            // Give the host a brief chance to exit cleanly.
            let deadline = Instant::now() + Duration::from_millis(400);
            loop {
                match host.child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(40));
                    }
                    _ => {
                        terminate_child(&mut host.child);
                        break;
                    }
                }
            }
            if let Ok(mut pending) = host.pending.lock() {
                for (_, request) in pending.drain() {
                    let _ = request.sender.send(Err(error(
                        "EXTENSION_HOST_STOPPED",
                        "Extension host stopped before the request completed",
                    )));
                }
            }
            return Ok(true);
        }
        Ok(false)
    }

    pub fn start(
        &self,
        app: AppHandle,
        workspace_folder: Option<String>,
        extensions: Vec<HostExtensionDescriptor>,
    ) -> Result<ExtensionHostStatus, AppError> {
        if !self.is_trusted() {
            return Err(error(
                "WORKSPACE_NOT_TRUSTED",
                "Enable workspace trust before running Node extensions",
            ));
        }
        let node = resolve_node_binary().ok_or_else(|| {
            error(
                "NODE_NOT_FOUND",
                "Node.js was not found on PATH. Install Node.js LTS to run extensions.",
            )
        })?;
        let script = resolve_host_script().ok_or_else(|| {
            error(
                "EXTENSION_HOST_SCRIPT_MISSING",
                "extension-host bootstrap script was not found next to the app sources",
            )
        })?;

        let _ = self.stop();
        let generation_at_start = self.generation.load(Ordering::SeqCst);

        let mut command = Command::new(&node);
        language_servers::configure_command(&mut command);
        // Intentionally narrow environment: keep PATH for require resolution, drop shell pollution.
        command.env_clear();
        if let Some(path) = language_servers::path_env() {
            command.env("PATH", path);
        }
        if let Ok(system_root) = env::var("SystemRoot") {
            command.env("SystemRoot", system_root);
        }
        if let Ok(temp) = env::var("TEMP") {
            command.env("TEMP", &temp);
            command.env("TMP", temp);
        }
        command.env("ATOM_EXTENSION_HOST", "1");
        command.env("NODE_NO_WARNINGS", "1");
        command
            .arg(&script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }

        let mut child = command.spawn().map_err(|source| {
            error(
                "EXTENSION_HOST_START_FAILED",
                format!("Failed to start Node extension host: {source}"),
            )
        })?;
        let stdin = Arc::new(Mutex::new(
            child
                .stdin
                .take()
                .ok_or_else(|| error("EXTENSION_HOST_START_FAILED", "Missing host stdin"))?,
        ));
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| error("EXTENSION_HOST_START_FAILED", "Missing host stdout"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| error("EXTENSION_HOST_START_FAILED", "Missing host stderr"))?;

        let pending: Arc<Mutex<HashMap<i64, PendingRequest>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let activated = Arc::new(Mutex::new(Vec::new()));
        let next_id = AtomicI64::new(1);

        // stderr -> app log events
        {
            let app = app.clone();
            thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().flatten() {
                    let _ = app.emit(
                        "extension-host-log",
                        json!({ "level": "stderr", "message": line }),
                    );
                }
            });
        }

        // stdout reader
        {
            let app = app.clone();
            let pending = Arc::clone(&pending);
            let activated = Arc::clone(&activated);
            thread::spawn(move || {
                let _generation = generation_at_start;
                let reader = BufReader::new(stdout);
                for line in reader.lines().flatten() {
                    let Ok(message) = serde_json::from_str::<Value>(&line) else {
                        continue;
                    };
                    if let Some(id) = message.get("id").and_then(Value::as_i64) {
                        if message.get("method").is_none() {
                            // response
                            if let Ok(mut map) = pending.lock() {
                                if let Some(request) = map.remove(&id) {
                                    if let Some(err) = message.get("error") {
                                        let text = err
                                            .get("message")
                                            .and_then(Value::as_str)
                                            .unwrap_or("Extension host request failed");
                                        let _ = request.sender.send(Err(error(
                                            "EXTENSION_HOST_REQUEST_FAILED",
                                            text,
                                        )));
                                    } else {
                                        let result =
                                            message.get("result").cloned().unwrap_or(Value::Null);
                                        let _ = request.sender.send(Ok(result));
                                    }
                                }
                            }
                            continue;
                        }
                    }
                    // notifications / host->rust requests without waiting for responses in MVP
                    let method = message
                        .get("method")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let params = message.get("params").cloned().unwrap_or(Value::Null);
                    match method {
                        "host/log" => {
                            let _ = app.emit("extension-host-log", params);
                        }
                        "host/registerCommand" => {
                            let _ = app.emit("extension-host-command-registered", params);
                        }
                        "host/showMessage" => {
                            let _ = app.emit("extension-host-message", params);
                        }
                        "host/activated" => {
                            if let Some(id) = params.get("extensionId").and_then(Value::as_str) {
                                if let Ok(mut list) = activated.lock() {
                                    if !list.iter().any(|item| item == id) {
                                        list.push(id.to_string());
                                    }
                                }
                            }
                            let _ = app.emit("extension-host-activated", params);
                        }
                        "host/error" => {
                            let _ = app.emit("extension-host-error", params);
                        }
                        _ => {
                            let _ = app.emit(
                                "extension-host-log",
                                json!({ "level": "debug", "message": format!("Unhandled host method: {method}") }),
                            );
                        }
                    }
                }
            });
        }

        let host = HostProcess {
            child,
            stdin: Arc::clone(&stdin),
            pending: Arc::clone(&pending),
            next_id,
            activated: Arc::clone(&activated),
        };

        {
            let mut slot = self
                .process
                .lock()
                .map_err(|_| error("STATE_POISONED", "Extension host state is unavailable"))?;
            *slot = Some(host);
        }

        // Initialize
        let init_result = self.request(
            "initialize",
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "workspaceFolder": workspace_folder,
                "extensions": extensions,
            }),
            STARTUP_TIMEOUT,
        );
        match init_result {
            Ok(_) => {
                if let Ok(mut err) = self.last_error.lock() {
                    *err = None;
                }
                let _ = app.emit(
                    "extension-host-status",
                    json!({ "running": true, "trusted": true }),
                );
            }
            Err(err) => {
                let message = err.message.clone();
                if let Ok(mut last) = self.last_error.lock() {
                    *last = Some(message.clone());
                }
                let _ = self.stop();
                return Err(error("EXTENSION_HOST_INIT_FAILED", message));
            }
        }

        // Activate eager extensions
        let _ = self.request(
            "activateEligible",
            json!({ "reason": "startup" }),
            REQUEST_TIMEOUT,
        );

        Ok(self.status())
    }

    pub fn execute_command(&self, command: &str, args: Value) -> Result<Value, AppError> {
        self.request(
            "executeCommand",
            json!({ "command": command, "args": args }),
            REQUEST_TIMEOUT,
        )
    }

    pub fn activate_extension(&self, extension_id: &str) -> Result<Value, AppError> {
        self.request(
            "activateExtension",
            json!({ "extensionId": extension_id }),
            REQUEST_TIMEOUT,
        )
    }

    fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, AppError> {
        let slot = self
            .process
            .lock()
            .map_err(|_| error("STATE_POISONED", "Extension host state is unavailable"))?;
        let host = slot
            .as_ref()
            .ok_or_else(|| error("EXTENSION_HOST_NOT_RUNNING", "Extension host is not running"))?;
        let id = host.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = mpsc::channel();
        host.pending
            .lock()
            .map_err(|_| error("STATE_POISONED", "Extension host request registry unavailable"))?
            .insert(id, PendingRequest { sender });
        let payload = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        });
        send_raw(&host.stdin, &payload)?;
        drop(slot);
        receiver.recv_timeout(timeout).map_err(|_| {
            error(
                "EXTENSION_HOST_TIMEOUT",
                format!("{method} timed out after {}s", timeout.as_secs()),
            )
        })?
    }
}

fn send_notification(
    stdin: &Arc<Mutex<ChildStdin>>,
    method: &str,
    params: Value,
) -> Result<(), AppError> {
    send_raw(
        stdin,
        &json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        }),
    )
}

fn send_raw(stdin: &Arc<Mutex<ChildStdin>>, value: &Value) -> Result<(), AppError> {
    let mut guard = stdin
        .lock()
        .map_err(|_| error("STATE_POISONED", "Extension host stdin unavailable"))?;
    let mut line = serde_json::to_string(value)
        .map_err(|source| error("EXTENSION_HOST_ENCODE_FAILED", source))?;
    line.push('\n');
    guard
        .write_all(line.as_bytes())
        .map_err(|source| error("EXTENSION_HOST_WRITE_FAILED", source))?;
    guard
        .flush()
        .map_err(|source| error("EXTENSION_HOST_WRITE_FAILED", source))?;
    Ok(())
}

fn terminate_child(child: &mut Child) {
    #[cfg(windows)]
    {
        let mut command = Command::new("taskkill.exe");
        command
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let _ = command.status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub fn resolve_node_binary() -> Option<PathBuf> {
    language_servers::prepare_paths();
    language_servers::resolve_binary("node")
        .or_else(|| language_servers::resolve_binary("node.exe"))
}

pub fn resolve_host_script() -> Option<PathBuf> {
    let mut candidates = vec![
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../extension-host/bootstrap.js"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("extension-host/bootstrap.js"),
    ];
    if let Ok(exe) = env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("extension-host/bootstrap.js"));
            candidates.push(parent.join("resources/extension-host/bootstrap.js"));
            candidates.push(parent.join("../Resources/extension-host/bootstrap.js"));
        }
    }
    candidates.into_iter().find(|path| path.is_file())
}

/// Validate that extension main resolves inside its extension root.
pub fn resolve_extension_main(extension_path: &str, main: &str) -> Result<PathBuf, AppError> {
    let root = Path::new(extension_path)
        .canonicalize()
        .map_err(|source| error("EXTENSION_PATH_INVALID", source))?;
    let relative = main.trim_start_matches("./");
    let candidate = root.join(relative);
    let path = candidate
        .canonicalize()
        .or_else(|_| {
            // allow missing .js extension
            let with_js = root.join(format!("{relative}.js"));
            with_js.canonicalize()
        })
        .map_err(|source| error("EXTENSION_MAIN_MISSING", source))?;
    if !path.starts_with(&root) {
        return Err(error(
            "EXTENSION_MAIN_ESCAPE",
            "Extension main path escapes the extension directory",
        ));
    }
    if !path.is_file() {
        return Err(error(
            "EXTENSION_MAIN_MISSING",
            format!("Extension main is not a file: {}", path.display()),
        ));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn rejects_main_path_escape() {
        let root = std::env::temp_dir().join(format!(
            "atom-host-escape-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("extension.js"), "exports.activate=()=>{}").unwrap();
        let result = resolve_extension_main(root.to_str().unwrap(), "../outside.js");
        assert!(result.is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolves_main_inside_extension() {
        let root = std::env::temp_dir().join(format!(
            "atom-host-ok-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("extension.js"), "exports.activate=()=>{}").unwrap();
        let path = resolve_extension_main(root.to_str().unwrap(), "./extension.js").unwrap();
        assert!(path.ends_with("extension.js"));
        let _ = fs::remove_dir_all(&root);
    }
}
