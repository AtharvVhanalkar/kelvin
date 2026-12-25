use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::Home;
use super::agents::{self, Agent, Like};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    SignedIn,
    SignedOut,
    Unknown,
    Unsupported,
}

fn root(home: &Home, like: Like) -> PathBuf {
    home.config.with_file_name("profiles").join(like.program())
}

fn valid(name: &str) -> bool {
    !name.is_empty() && name.len() <= 64 && name.trim() == name && name.chars().all(|c| c.is_alphanumeric() || " -_".contains(c))
}

fn profile(mut agent: Agent, name: &str, path: &Path) -> io::Result<Agent> {
    let dir = path.to_str().ok_or(io::ErrorKind::InvalidInput)?;
    agent.name = format!("{} · {name}", agent.like.shown());
    agent.env = match agent.like {
        Like::Claude => vec![("CLAUDE_CONFIG_DIR".into(), dir.into())],
        Like::Codex => vec![("CODEX_HOME".into(), dir.into())],
        Like::OpenCode => ["config", "data", "cache", "state"]
            .map(|part| (format!("XDG_{}_HOME", part.to_ascii_uppercase()), path.join(part).display().to_string()))
            .to_vec(),
        Like::Droid => return Err(io::ErrorKind::Unsupported.into()),
    };
    Ok(agent)
}

fn check_dir(path: &Path) -> io::Result<()> {
    if !path.is_absolute() || !fs::symlink_metadata(path)?.is_dir() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(())
}

pub fn list(home: &Home) -> io::Result<Vec<Agent>> {
    let mut found = agents::offered(agents::detect(&home.dirs)).0;
    let mut named = Vec::new();
    for agent in &found {
        if agent.like == Like::Droid {
            continue;
        }
        let dir = root(home, agent.like);
        let parent = dir.parent().unwrap();
        if !parent.try_exists()? {
            continue;
        }
        check_dir(parent)?;
        if !dir.try_exists()? {
            continue;
        }
        check_dir(&dir)?;
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let Ok(filename) = entry.file_name().into_string() else { continue };
            if let Some(name) = filename.strip_prefix("account-")
                && valid(name)
                && entry.file_type()?.is_dir()
            {
                named.push(profile(agent.clone(), name, &entry.path())?);
            }
        }
    }
    named.sort_by(|a, b| a.name.cmp(&b.name));
    found.extend(named);
    Ok(found)
}

pub fn add(home: &Home, like: Like, name: &str) -> io::Result<Agent> {
    if !valid(name) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let agent = agents::offered(agents::detect(&home.dirs))
        .0
        .into_iter()
        .find(|agent| agent.like == like)
        .ok_or(io::ErrorKind::NotFound)?;
    let dir = root(home, like);
    let path = dir.join(format!("account-{name}"));
    let profile = profile(agent, name, &path)?;
    let parent = dir.parent().unwrap();
    fs::create_dir_all(parent)?;
    check_dir(parent)?;
    fs::create_dir_all(&dir)?;
    check_dir(&dir)?;
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path)?;
    Ok(profile)
}

fn quote(value: &str) -> String {
    let escape = if cfg!(windows) { "''" } else { "'\\''" };
    format!("'{}'", value.replace('\'', escape))
}

pub fn sign_in(agent: &Agent) -> Option<String> {
    if agent.configured {
        return None;
    }
    let args = match agent.like {
        Like::Claude | Like::OpenCode => " auth login",
        Like::Codex => " login",
        Like::Droid => "",
    };
    let program = quote(agent.program.to_str()?);
    let mut command = String::new();
    if cfg!(windows) {
        command.push_str("pwsh -NoProfile -Command ");
        let mut body = String::new();
        for (key, value) in &agent.env {
            body.push_str(&format!("$env:{key}={}; ", quote(value)));
        }
        command.push_str(&quote(&format!("{body}& {program}{args}")));
    } else {
        for (key, value) in &agent.env {
            command.push_str(&format!("{key}={} ", quote(value)));
        }
        command.push_str(&program);
        command.push_str(args);
    }
    Some(command)
}

pub fn status(agent: &Agent) -> Status {
    if agent.configured {
        return Status::Unsupported;
    }
    let args = match agent.like {
        Like::Claude => ["auth", "status"],
        Like::Codex => ["login", "status"],
        Like::Droid | Like::OpenCode => return Status::Unsupported,
    };
    let mut cmd = Command::new(&agent.program);
    cmd.args(args)
        .env_clear()
        .envs(
            agent.environment(
                std::env::vars_os()
                    .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
                    .collect(),
            ),
        )
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if let Some(dir) = agent.env.first().and_then(|(_, value)| Path::new(value).parent()) {
        cmd.current_dir(dir);
    } else if let Some(dir) = std::env::home_dir() {
        cmd.current_dir(dir);
    } else {
        return Status::Unknown;
    }
    let Ok(mut child) = cmd.spawn() else { return Status::Unknown };
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut stream = child.stderr.take().unwrap().take(8192);
    let (send, recv) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let signed_out = stream.read_to_end(&mut bytes).is_ok() && bytes.trim_ascii().eq_ignore_ascii_case(b"Not logged in");
        let _ = send.send(signed_out);
    });
    loop {
        match child.try_wait() {
            Ok(Some(exit)) if exit.success() => return Status::SignedIn,
            Ok(Some(exit)) => {
                return if exit.code() == Some(1)
                    && (agent.like == Like::Claude || recv.recv_timeout(deadline.saturating_duration_since(Instant::now())).unwrap_or(false))
                {
                    Status::SignedOut
                } else {
                    Status::Unknown
                };
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Status::Unknown;
            }
        }
    }
}

pub fn limited(failure: &str) -> bool {
    let lower = failure.to_ascii_lowercase();
    [
        "rate limit",
        "rate_limit",
        "usage limit",
        "usage_limit",
        "quota exceeded",
        "insufficient_quota",
        "too many requests",
        "http 429",
        "status 429",
        "hit your limit",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase))
}
