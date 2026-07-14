use crate::{error, AppError};
use serde::Serialize;
use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
    sync::{OnceLock, RwLock},
};

static EXTRA_PATHS: OnceLock<RwLock<Vec<PathBuf>>> = OnceLock::new();

fn extra_paths() -> &'static RwLock<Vec<PathBuf>> {
    EXTRA_PATHS.get_or_init(|| RwLock::new(Vec::new()))
}

fn seed_tool_paths() {
    #[cfg(windows)]
    {
        if let Some(program_files) = env::var_os("ProgramFiles") {
            add_path(PathBuf::from(program_files).join("nodejs"));
        }
        if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
            add_path(
                PathBuf::from(local_app_data)
                    .join("Programs")
                    .join("nodejs"),
            );
        }
        // Global npm shims live here on Windows (typescript-language-server.cmd, etc.)
        if let Some(appdata) = env::var_os("APPDATA") {
            add_path(PathBuf::from(appdata).join("npm"));
        }
    }
    #[cfg(not(windows))]
    {
        if let Some(home) = env::var_os("HOME") {
            add_path(PathBuf::from(&home).join(".npm-global").join("bin"));
            add_path(PathBuf::from(&home).join(".local").join("bin"));
        }
    }
}

fn add_path(path: PathBuf) {
    if !path.is_dir() {
        return;
    }
    if let Ok(mut paths) = extra_paths().write() {
        if !paths.iter().any(|current| {
            current
                .to_string_lossy()
                .eq_ignore_ascii_case(&path.to_string_lossy())
        }) {
            paths.push(path);
        }
    }
}

/// PATH for child processes: discovered bins first, then process PATH.
pub fn path_env() -> Option<OsString> {
    seed_tool_paths();
    let Ok(paths) = extra_paths().read() else {
        return env::var_os("PATH");
    };
    let existing = env::var_os("PATH").into_iter().collect::<Vec<_>>();
    env::join_paths(
        paths
            .iter()
            .cloned()
            .chain(existing.iter().map(PathBuf::from)),
    )
    .ok()
    .or_else(|| env::var_os("PATH"))
}

pub fn configure_command(command: &mut Command) {
    if let Some(path) = path_env() {
        command.env("PATH", path);
    }
}

/// Resolve a language-server binary to an absolute path (handles Windows .cmd shims).
pub fn resolve_binary(command: &str) -> Option<PathBuf> {
    prepare_paths();
    let path_value = path_env()?;
    let directories = env::split_paths(&path_value);

    #[cfg(windows)]
    let candidates = [
        format!("{command}.cmd"),
        format!("{command}.exe"),
        format!("{command}.bat"),
        command.to_string(),
    ];
    #[cfg(not(windows))]
    let candidates = [command.to_string()];

    for dir in directories {
        for name in &candidates {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    // Last resort: ask the shell (covers npm-global installs just completed).
    #[cfg(windows)]
    {
        if let Ok(output) = hidden_command("where.exe").arg(command).output() {
            if output.status.success() {
                if let Some(line) = String::from_utf8_lossy(&output.stdout)
                    .lines()
                    .map(str::trim)
                    .find(|line| !line.is_empty())
                {
                    let path = PathBuf::from(line);
                    if path.is_file() {
                        return Some(path);
                    }
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(output) = hidden_command("which").arg(command).output() {
            if output.status.success() {
                let line = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                let path = PathBuf::from(line);
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    None
}

/// Fast PATH-only lookup for UI discovery such as project runner buttons.
/// Unlike language-server detection, this never starts package managers or SDK tools.
pub fn resolve_binary_fast(command: &str) -> Option<PathBuf> {
    seed_tool_paths();
    resolve_binary_shallow(command)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageServerDto {
    pub id: &'static str,
    pub name: &'static str,
    pub language_ids: &'static [&'static str],
    pub command: &'static str,
    pub arguments: &'static [&'static str],
    pub installed: bool,
    pub version: Option<String>,
    pub install_hint: &'static str,
    pub binary_path: Option<String>,
}

pub struct ServerDefinition {
    pub id: &'static str,
    pub name: &'static str,
    pub language_ids: &'static [&'static str],
    pub command: &'static str,
    pub arguments: &'static [&'static str],
    pub version_arguments: &'static [&'static str],
    pub install_hint: &'static str,
    pub installer: Installer,
}

#[derive(Clone, Copy)]
pub struct Installer {
    pub program: &'static str,
    pub arguments: &'static [&'static str],
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResultDto {
    pub id: String,
    pub installed: bool,
    pub message: String,
}

pub const SERVERS: &[ServerDefinition] = &[
    ServerDefinition {
        id: "go",
        name: "gopls",
        language_ids: &["go"],
        command: "gopls",
        arguments: &[],
        version_arguments: &["version"],
        install_hint: "go install golang.org/x/tools/gopls@latest",
        installer: Installer {
            program: "go",
            arguments: &["install", "golang.org/x/tools/gopls@latest"],
        },
    },
    ServerDefinition {
        id: "rust",
        name: "rust-analyzer",
        language_ids: &["rust"],
        command: "rust-analyzer",
        arguments: &[],
        version_arguments: &["--version"],
        install_hint: "rustup component add rust-analyzer",
        installer: Installer {
            program: "rustup",
            arguments: &["component", "add", "rust-analyzer"],
        },
    },
    ServerDefinition {
        id: "typescript",
        name: "TypeScript Language Server",
        language_ids: &[
            "javascript",
            "javascriptreact",
            "typescript",
            "typescriptreact",
        ],
        command: "typescript-language-server",
        arguments: &["--stdio"],
        version_arguments: &["--version"],
        install_hint: "npm install -g typescript typescript-language-server",
        installer: Installer {
            program: "npm",
            arguments: &["install", "-g", "typescript", "typescript-language-server"],
        },
    },
    ServerDefinition {
        id: "python",
        name: "Pyright",
        language_ids: &["python"],
        command: "pyright-langserver",
        arguments: &["--stdio"],
        version_arguments: &["--version"],
        install_hint: "npm install -g pyright",
        installer: Installer {
            program: "npm",
            arguments: &["install", "-g", "pyright"],
        },
    },
    ServerDefinition {
        id: "svelte",
        name: "Svelte Language Server",
        language_ids: &["svelte"],
        command: "svelteserver",
        arguments: &["--stdio"],
        version_arguments: &["--version"],
        install_hint: "npm install -g svelte-language-server",
        installer: Installer {
            program: "npm",
            arguments: &["install", "-g", "svelte-language-server"],
        },
    },
    ServerDefinition {
        id: "clangd",
        name: "clangd",
        language_ids: &["c", "cpp", "objective-c", "objective-cpp"],
        command: "clangd",
        arguments: &[],
        version_arguments: &["--version"],
        install_hint: "Install clangd from the LLVM toolchain",
        installer: Installer {
            program: "winget",
            arguments: &[
                "install",
                "--id",
                "LLVM.LLVM",
                "-e",
                "--accept-package-agreements",
                "--accept-source-agreements",
            ],
        },
    },
];

/// All language servers that should attach for a given language id (VS Code multi-client model).
pub fn servers_for_language(language: &str) -> Vec<&'static ServerDefinition> {
    SERVERS
        .iter()
        .filter(|server| server.language_ids.iter().any(|id| *id == language))
        .collect()
}

pub fn server_by_id(id: &str) -> Option<&'static ServerDefinition> {
    SERVERS.iter().find(|server| server.id == id)
}

pub fn install(id: &str) -> Result<InstallResultDto, AppError> {
    let server = server_by_id(id)
        .ok_or_else(|| error("LANGUAGE_SERVER_UNKNOWN", "Unknown language server"))?;
    #[cfg(windows)]
    let program = if server.installer.program == "npm" {
        "npm.cmd"
    } else {
        server.installer.program
    };
    #[cfg(not(windows))]
    let program = server.installer.program;

    // Ensure npm itself is discoverable before install.
    prepare_paths();
    let mut install_cmd = if let Some(binary) = resolve_binary(program) {
        Command::new(binary)
    } else {
        hidden_command(program)
    };
    configure_command(&mut install_cmd);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        install_cmd.creation_flags(0x08000000);
    }
    let output = install_cmd
        .args(server.installer.arguments)
        .output()
        .map_err(|source| {
            error(
                "LANGUAGE_SERVER_INSTALLER_MISSING",
                format!("Could not start {}: {}", server.installer.program, source),
            )
        })?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if !output.status.success() {
        let details = if stderr.is_empty() { stdout } else { stderr };
        return Err(error(
            "LANGUAGE_SERVER_INSTALL_FAILED",
            if details.is_empty() {
                format!("{} exited with {}", server.installer.program, output.status)
            } else {
                details
            },
        ));
    }

    // Refresh PATH knowledge after npm global install.
    discover_install_path(server.id);
    // npm on Windows may write shims a moment later; probe a few times.
    let mut binary = resolve_binary(server.command);
    for _ in 0..5 {
        if binary.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        discover_install_path(server.id);
        binary = resolve_binary(server.command);
    }

    let installed = binary.as_ref().is_some_and(|path| {
        let mut cmd = Command::new(path);
        configure_command(&mut cmd);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.args(server.version_arguments)
            .output()
            .is_ok_and(|result| result.status.success())
    });

    Ok(InstallResultDto {
        id: id.to_owned(),
        installed,
        message: if installed {
            format!(
                "{} installed successfully{}.",
                server.name,
                binary
                    .as_ref()
                    .map(|path| format!(" ({})", path.display()))
                    .unwrap_or_default()
            )
        } else {
            format!(
                "{} finished installing, but the binary is not on PATH yet. Restart Atom or ensure npm global bin is on PATH ({}).",
                server.name, server.install_hint
            )
        },
    })
}

fn discover_install_path(id: &str) {
    match id {
        "typescript" | "python" | "svelte" => {
            #[cfg(windows)]
            let npm = "npm.cmd";
            #[cfg(not(windows))]
            let npm = "npm";
            if let Ok(output) = hidden_command(npm).args(["prefix", "-g"]).output() {
                let prefix = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                if !prefix.is_empty() {
                    let prefix = PathBuf::from(prefix);
                    add_path(prefix.clone());
                    // Unix global bins live in prefix/bin; Windows shims live in prefix.
                    add_path(prefix.join("bin"));
                }
            }
            if let Ok(output) = hidden_command(npm).args(["bin", "-g"]).output() {
                let bin = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                if !bin.is_empty() {
                    add_path(PathBuf::from(bin));
                }
            }
            #[cfg(windows)]
            if let Some(appdata) = env::var_os("APPDATA") {
                add_path(PathBuf::from(appdata).join("npm"));
            }
        }
        "go" => {
            if let Ok(output) = hidden_command("go").args(["env", "GOPATH"]).output() {
                let gopath = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                if !gopath.is_empty() {
                    add_path(PathBuf::from(gopath).join("bin"));
                }
            }
        }
        "rust" => {
            if let Ok(output) = hidden_command("rustup")
                .args(["which", "rust-analyzer"])
                .output()
            {
                let binary = String::from_utf8_lossy(&output.stdout).trim().to_owned();
                if let Some(parent) = Path::new(&binary).parent() {
                    add_path(parent.to_path_buf());
                }
            }
        }
        "clangd" => {
            #[cfg(windows)]
            {
                if let Ok(output) = hidden_command("where.exe").arg("clangd.exe").output() {
                    for line in String::from_utf8_lossy(&output.stdout).lines() {
                        if let Some(parent) = Path::new(line.trim()).parent() {
                            add_path(parent.to_path_buf());
                        }
                    }
                }
                if let Some(program_files) = env::var_os("ProgramFiles") {
                    add_path(PathBuf::from(program_files).join("LLVM").join("bin"));
                }
            }
        }
        _ => {}
    }
}

pub fn detect() -> Vec<LanguageServerDto> {
    prepare_paths();
    SERVERS
        .iter()
        .map(|server| {
            let binary = resolve_binary(server.command);
            let version = binary.as_ref().and_then(|path| {
                let mut cmd = Command::new(path);
                configure_command(&mut cmd);
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x08000000);
                }
                let output = cmd.args(server.version_arguments).output().ok()?;
                if !output.status.success() {
                    return None;
                }
                let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                let text = if stdout.is_empty() { stderr } else { stdout };
                if text.is_empty() {
                    None
                } else {
                    Some(text.lines().next().unwrap_or(&text).to_string())
                }
            });
            LanguageServerDto {
                id: server.id,
                name: server.name,
                language_ids: server.language_ids,
                command: server.command,
                arguments: server.arguments,
                installed: version.is_some() || binary.is_some(),
                version,
                install_hint: server.install_hint,
                binary_path: binary.map(|path| path.to_string_lossy().into_owned()),
            }
        })
        .collect()
}

pub fn prepare_paths() {
    seed_tool_paths();
    for server in SERVERS {
        discover_install_path(server.id);
    }
}

fn hidden_command(program: &str) -> Command {
    let mut command = if let Some(binary) = resolve_binary_shallow(program) {
        Command::new(binary)
    } else {
        Command::new(program)
    };
    configure_command(&mut command);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}

/// Resolve without calling prepare_paths (avoids recursion from discover).
fn resolve_binary_shallow(command: &str) -> Option<PathBuf> {
    let path_value = env::var_os("PATH")?;
    let mut directories: Vec<PathBuf> = env::split_paths(&path_value).collect();
    if let Ok(extra) = extra_paths().read() {
        for path in extra.iter().rev() {
            directories.insert(0, path.clone());
        }
    }
    #[cfg(windows)]
    let candidates = [
        format!("{command}.cmd"),
        format!("{command}.exe"),
        format!("{command}.bat"),
        command.to_string(),
    ];
    #[cfg(not(windows))]
    let candidates = [command.to_string()];
    for dir in directories {
        for name in &candidates {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}
