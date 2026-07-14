use crate::{error, language_servers, AppError};
use serde::Serialize;
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRunnerDto {
    pub id: String,
    pub name: String,
    pub command: String,
    pub available: bool,
    pub tool_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectRunEvent {
    runner_id: String,
    kind: &'static str,
    text: String,
}

struct RunnerSpec {
    id: String,
    name: String,
    program: String,
    arguments: Vec<String>,
}

struct RunningProject {
    runner_id: String,
    child: Child,
}

#[derive(Default)]
pub struct ProjectRunManager {
    running: Arc<Mutex<Option<RunningProject>>>,
}

fn project_specs(root: &Path) -> Vec<RunnerSpec> {
    let mut specs = Vec::new();
    let pubspec = root.join("pubspec.yaml");
    if pubspec.is_file() {
        let contents = fs::read_to_string(&pubspec).unwrap_or_default();
        if contents.lines().any(|line| line.trim() == "flutter:")
            || contents.contains("sdk: flutter")
        {
            specs.push(RunnerSpec {
                id: "flutter".into(),
                name: "Flutter".into(),
                program: "flutter".into(),
                arguments: vec!["run".into()],
            });
        } else {
            specs.push(RunnerSpec {
                id: "dart".into(),
                name: "Dart".into(),
                program: "dart".into(),
                arguments: vec!["run".into()],
            });
        }
    }
    if root.join("Cargo.toml").is_file() {
        specs.push(RunnerSpec {
            id: "rust".into(),
            name: "Rust".into(),
            program: "cargo".into(),
            arguments: vec!["run".into()],
        });
    }
    if root.join("go.mod").is_file() {
        specs.push(RunnerSpec {
            id: "go".into(),
            name: "Go".into(),
            program: "go".into(),
            arguments: vec!["run".into(), ".".into()],
        });
    }
    let package_json = root.join("package.json");
    if package_json.is_file() {
        let script = fs::read_to_string(package_json)
            .ok()
            .and_then(|contents| serde_json::from_str::<Value>(&contents).ok())
            .and_then(|manifest| {
                let scripts = manifest.get("scripts")?.as_object()?;
                ["dev", "start"]
                    .into_iter()
                    .find(|name| scripts.get(*name).and_then(Value::as_str).is_some())
                    .map(str::to_string)
            });
        if let Some(script) = script {
            specs.push(RunnerSpec {
                id: format!("npm:{script}"),
                name: format!("npm: {script}"),
                program: if cfg!(windows) { "npm.cmd" } else { "npm" }.into(),
                arguments: vec!["run".into(), script],
            });
        }
    }
    specs
}

fn resolve_tool(program: &str) -> Option<std::path::PathBuf> {
    language_servers::resolve_binary_fast(program)
}

fn terminate_child(child: &mut Child) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let pid = child.id().to_string();
        let mut command = Command::new("taskkill.exe");
        command
            .args(["/PID", pid.as_str(), "/T", "/F"])
            .creation_flags(0x08000000);
        if command.status().is_ok_and(|status| status.success()) {
            let _ = child.wait();
            return Ok(());
        }
    }
    child.kill()
}

pub fn detect(root: &Path) -> Vec<ProjectRunnerDto> {
    project_specs(root)
        .into_iter()
        .map(|spec| {
            let tool = resolve_tool(&spec.program);
            ProjectRunnerDto {
                id: spec.id,
                name: spec.name,
                command: std::iter::once(spec.program)
                    .chain(spec.arguments)
                    .collect::<Vec<_>>()
                    .join(" "),
                available: tool.is_some(),
                tool_path: tool.map(|path| path.to_string_lossy().into_owned()),
            }
        })
        .collect()
}

fn emit_line(app: &AppHandle, runner_id: &str, kind: &'static str, text: impl Into<String>) {
    let mut text = text.into();
    if text.len() > 32 * 1024 {
        text.truncate(32 * 1024);
        text.push_str(" … [line truncated]");
    }
    let _ = app.emit(
        "project-run-output",
        ProjectRunEvent {
            runner_id: runner_id.to_string(),
            kind,
            text,
        },
    );
}

fn stream<R: std::io::Read + Send + 'static>(
    app: AppHandle,
    runner_id: String,
    kind: &'static str,
    reader: R,
) {
    thread::spawn(move || {
        for line in BufReader::new(reader).lines().map_while(Result::ok) {
            emit_line(&app, &runner_id, kind, line);
        }
    });
}

impl ProjectRunManager {
    pub fn start(
        &self,
        app: &AppHandle,
        root: &Path,
        runner_id: &str,
    ) -> Result<ProjectRunnerDto, AppError> {
        let spec = project_specs(root)
            .into_iter()
            .find(|spec| spec.id == runner_id)
            .ok_or_else(|| error("PROJECT_RUNNER_NOT_FOUND", runner_id))?;
        let tool = resolve_tool(&spec.program).ok_or_else(|| {
            error(
                "PROJECT_RUNNER_TOOL_MISSING",
                format!("{} is required to run this project", spec.program),
            )
        })?;
        let mut running = self
            .running
            .lock()
            .map_err(|_| error("STATE_POISONED", "Project runner state is unavailable"))?;
        if let Some(current) = running.as_ref() {
            return Err(error(
                "PROJECT_ALREADY_RUNNING",
                format!("{} is already running", current.runner_id),
            ));
        }

        let mut command = Command::new(&tool);
        command
            .args(&spec.arguments)
            .current_dir(root)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command
            .spawn()
            .map_err(|source| error("PROJECT_RUN_FAILED", source))?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        *running = Some(RunningProject {
            runner_id: spec.id.clone(),
            child,
        });
        drop(running);

        emit_line(
            app,
            &spec.id,
            "system",
            format!("Running {} in {}", spec.name, root.display()),
        );
        if let Some(stdout) = stdout {
            stream(app.clone(), spec.id.clone(), "stdout", stdout);
        }
        if let Some(stderr) = stderr {
            stream(app.clone(), spec.id.clone(), "stderr", stderr);
        }

        let state = self.running.clone();
        let monitor_app = app.clone();
        let monitored_id = spec.id.clone();
        thread::spawn(move || loop {
            thread::sleep(Duration::from_millis(120));
            let status = {
                let Ok(mut guard) = state.lock() else { return };
                let Some(process) = guard.as_mut() else {
                    return;
                };
                if process.runner_id != monitored_id {
                    return;
                }
                match process.child.try_wait() {
                    Ok(Some(status)) => {
                        *guard = None;
                        Some(Ok(status))
                    }
                    Ok(None) => None,
                    Err(source) => {
                        *guard = None;
                        Some(Err(source))
                    }
                }
            };
            if let Some(status) = status {
                match status {
                    Ok(status) => emit_line(
                        &monitor_app,
                        &monitored_id,
                        "exit",
                        format!("Process exited with {status}"),
                    ),
                    Err(source) => emit_line(
                        &monitor_app,
                        &monitored_id,
                        "exit",
                        format!("Unable to read process status: {source}"),
                    ),
                }
                return;
            }
        });

        Ok(ProjectRunnerDto {
            id: spec.id,
            name: spec.name,
            command: std::iter::once(spec.program)
                .chain(spec.arguments)
                .collect::<Vec<_>>()
                .join(" "),
            available: true,
            tool_path: Some(tool.to_string_lossy().into_owned()),
        })
    }

    pub fn stop(&self, app: &AppHandle) -> Result<bool, AppError> {
        let mut running = self
            .running
            .lock()
            .map_err(|_| error("STATE_POISONED", "Project runner state is unavailable"))?;
        let Some(mut process) = running.take() else {
            return Ok(false);
        };
        terminate_child(&mut process.child)
            .map_err(|source| error("PROJECT_STOP_FAILED", source))?;
        let _ = process.child.wait();
        emit_line(app, &process.runner_id, "stopped", "Process stopped");
        Ok(true)
    }
}

impl Drop for ProjectRunManager {
    fn drop(&mut self) {
        if let Ok(mut running) = self.running.lock() {
            if let Some(mut process) = running.take() {
                let _ = terminate_child(&mut process.child);
                let _ = process.child.wait();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn detects_flutter_before_other_project_runners() {
        let root = std::env::temp_dir().join(format!(
            "atom-runner-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        fs::write(
            root.join("pubspec.yaml"),
            "name: sample\ndependencies:\n  flutter:\n    sdk: flutter\n",
        )
        .unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname='sample'\n").unwrap();

        let specs = project_specs(&root);
        assert_eq!(specs[0].id, "flutter");
        assert!(specs.iter().any(|spec| spec.id == "rust"));
        fs::remove_dir_all(root).unwrap();
    }
}
