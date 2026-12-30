use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use kelvin_engine::project::pcm::package_plugin_folder;
use serde_json::Value;

use super::{Spawned, python_environments_path, setup_log_path};

const PROBE: &str = "import importlib.util, site, sys\nsys.path.append(site.getusersitepackages())\nprint(*sys.version_info[:3], file=sys.stderr)\nfor name in ('wx', 'kikit'):\n    print(int(importlib.util.find_spec(name) is not None), file=sys.stderr)";
const PROBE_LIMIT: Duration = Duration::from_secs(20);
const INSTALL_LIMIT: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Probe {
    pub interpreter: PathBuf,
    pub python: Option<(u32, u32, u32)>,
    pub wx: bool,
    pub kikit: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Installed {
    pub folder: PathBuf,
    pub ipc_identifier: Option<String>,
    pub min_python: Option<String>,
    pub requirements: Vec<String>,
    pub problem: Option<String>,
    pub programs: Vec<(String, bool)>,
    pub setup: Option<Result<(), String>>,
}

fn start_program(path: &Path, args: &[&std::ffi::OsStr]) -> std::io::Result<Spawned> {
    let mut command = Command::new(path);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    kelvin_engine::command_line::without_a_window(&mut command).spawn().map(Spawned::from_child)
}

fn check_program(path: &Path, args: &[&str]) -> Option<String> {
    let args = args.iter().map(std::ffi::OsStr::new).collect::<Vec<_>>();
    let result = start_program(path, &args).ok()?.finish_timeout(PROBE_LIMIT);
    (result.code == 0).then_some(result.error)
}

pub fn probe(interpreter: &Path) -> Probe {
    let text = check_program(interpreter, &["-I", "-c", PROBE]).unwrap_or_default();
    let mut lines = text.lines().rev();
    let kikit = lines.next() == Some("1");
    let wx = lines.next() == Some("1");
    let python = lines.next().and_then(parse_version);
    Probe { interpreter: interpreter.to_path_buf(), python, wx, kikit }
}

pub fn java_major_version() -> Option<u32> {
    let mut paths = vec![PathBuf::from("java")];
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        paths.push(PathBuf::from(home).join("bin").join(if cfg!(windows) { "java.exe" } else { "java" }));
    }
    if cfg!(target_os = "macos") {
        paths.push(PathBuf::from("/opt/homebrew/opt/openjdk/bin/java"));
    }
    paths.into_iter().filter_map(|exe| {
        let out = check_program(&exe, &["-version"])?;
        let version = out.lines().find_map(|line| line.split_once("version \""))?.1;
        version.split(['.', '"', '-']).next()?.parse::<u32>().ok()
    }).max()
}

pub fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.split(['.', ' ']).map(str::parse);
    Some((parts.next()?.ok()?, parts.next().and_then(Result::ok).unwrap_or(0), parts.next().and_then(Result::ok).unwrap_or(0)))
}

pub fn scan(third_party: &Path, identifier: &str) -> Option<Installed> {
    let folder = package_plugin_folder(third_party, identifier);
    if !folder.is_dir() {
        return None;
    }
    let mut installed = Installed { folder: folder.clone(), ..Installed::default() };
    if let Err(message) = inspect(&mut installed) {
        installed.problem = Some(message);
    }
    Some(installed)
}

fn inspect(installed: &mut Installed) -> Result<(), String> {
    let folder = &installed.folder;
    let text = match std::fs::read_to_string(folder.join("plugin.json")) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        result => result.map_err(|error| format!("Could not read plugin.json. {error}"))?,
    };
    let manifest: Value = serde_json::from_str(&text).map_err(|error| format!("Invalid plugin.json. {error}"))?;
    let entries = manifest["actions"].as_array().filter(|actions| !actions.is_empty()).ok_or("No actions in plugin.json")?;
    let python = match manifest["runtime"]["type"].as_str() {
        Some("python") => true,
        Some("exec") => false,
        _ => return Err("Unknown plugin runtime".into()),
    };
    for action in entries {
        let entry = action["entrypoint"].as_str().ok_or("Missing action entry point")?;
        if python {
            if !folder.join(entry).is_file() {
                return Err(format!("Missing {entry}"));
            }
        } else {
            installed.programs.push((entry.to_owned(), super::is_file_executable(&folder.join(entry))));
        }
    }
    if python {
        let identifier = manifest["identifier"].as_str().ok_or("Missing plugin identifier")?;
        installed.ipc_identifier = Some(identifier.to_owned());
        installed.min_python = manifest["runtime"]["min_version"].as_str().map(str::to_owned);
        installed.setup = python_environments_path().and_then(|environments| read_log(&setup_log_path(&environments, identifier)));
        match std::fs::read_to_string(folder.join("requirements.txt")) {
            Ok(text) => installed.requirements = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).map(str::to_owned).collect(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Could not read requirements.txt. {error}")),
        }
    }
    Ok(())
}

fn read_log(path: &Path) -> Option<Result<(), String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let (first, rest) = text.split_once('\n')?;
    Some(if first == "ok" { Ok(()) } else { Err(rest.trim().to_owned()) })
}

pub fn install_wx(environment: &Path, program: &Path, base: &Path, log: &Path) -> Result<(), String> {
    if kelvin_engine::offline::network_is_forbidden() {
        return Err(format!("wxPython is not installed, {}", kelvin_engine::offline::REFUSAL));
    }
    let created = !environment.exists();
    let mut record = String::new();
    let mut step = |interpreter: &Path, args: &[&std::ffi::OsStr]| -> Result<(), String> {
        let child = start_program(interpreter, args).map_err(|error| format!("Could not start {}. {error}", interpreter.display()))?;
        let result = child.finish_timeout(INSTALL_LIMIT);
        record.push_str(&result.error);
        match result.code {
            0 => Ok(()),
            _ if result.timed_out => Err("It took longer than 15 minutes and was stopped.".to_owned()),
            code => Err(result.error.trim().lines().last().map_or_else(|| format!("error code {code}"), str::to_owned)),
        }
    };
    let made = if program.is_file() { Ok(()) } else { step(base, &["-m".as_ref(), "venv".as_ref(), "--system-site-packages".as_ref(), environment.as_os_str()]) };
    let outcome = made.and_then(|()| step(program, &["-m", "pip", "install", "--no-input", "--isolated", "--only-binary", ":all:", "--require-virtualenv", "wxPython"].map(std::ffi::OsStr::new)));
    let outcome = outcome.and_then(|()| {
        if probe(program).wx { Ok(()) } else { Err("Python still cannot find wxPython.".to_owned()) }
    });
    let saved = log.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(log, &record));
    if outcome.is_err() && created {
        let _ = std::fs::remove_dir_all(environment);
    }
    outcome.map_err(|why| match saved {
        Ok(()) => format!("wxPython was not installed. {why}"),
        Err(error) => format!("wxPython was not installed. {why} The log could not be saved. {error}"),
    })
}
