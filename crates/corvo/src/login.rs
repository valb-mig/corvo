use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const FILE: &str = "CORVO_ENV_FILE";
const KEEP: &str = "CORVO_NO_SHELL_ENV";
const WAIT: Duration = Duration::from_secs(3);
const SKIP: [&str; 5] = ["PWD", "OLDPWD", "SHLVL", "_", FILE];

pub fn adopt() {
    if std::env::var_os(KEEP).is_some() || std::fs::File::open("/dev/tty").is_ok() {
        return;
    }
    let Some(vars) = read() else {
        return;
    };
    for (var, value) in vars {
        if SKIP.iter().any(|skip| var == *skip) {
            continue;
        }
        unsafe { std::env::set_var(var, value) };
    }
}

fn read() -> Option<Vec<(OsString, OsString)>> {
    let shell = std::env::var_os("SHELL").filter(|shell| !shell.is_empty())?;
    let file = file();
    let child = Command::new(shell)
        .args(["-l", "-i", "-c", "env -0 > \"$CORVO_ENV_FILE\""])
        .env(FILE, &file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .ok()?;
    let done = finish(child);
    let bytes = std::fs::read(&file);
    let _ = std::fs::remove_file(&file);
    if !done {
        return None;
    }
    parse(&bytes.ok()?)
}

fn file() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|dir| !dir.is_empty())
        .map_or_else(std::env::temp_dir, PathBuf::from);
    dir.join(format!("corvo-env-{}", std::process::id()))
}

fn finish(mut child: Child) -> bool {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if start.elapsed() < WAIT => std::thread::sleep(Duration::from_millis(5)),
            _ => break,
        }
    }
    if let Ok(group) = i32::try_from(child.id()) {
        unsafe { libc::kill(-group, libc::SIGKILL) };
    }
    let _ = child.wait();
    false
}

fn parse(bytes: &[u8]) -> Option<Vec<(OsString, OsString)>> {
    let vars: Vec<(OsString, OsString)> = bytes
        .split(|byte| *byte == 0)
        .filter_map(|line| {
            let eq = line.iter().position(|byte| *byte == b'=')?;
            let (var, value) = (&line[..eq], &line[eq + 1..]);
            (!var.is_empty()).then(|| {
                (
                    OsString::from_vec(var.to_vec()),
                    OsString::from_vec(value.to_vec()),
                )
            })
        })
        .collect();
    vars.iter().any(|(var, _)| var == "PATH").then_some(vars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_env_dash_zero() {
        let vars = parse(b"PATH=/a:/b\0EMPTY=\0EQ=a=b\0MULTI=one\ntwo\0").unwrap();

        let pairs: Vec<(&str, &str)> = vars
            .iter()
            .map(|(var, value)| (var.to_str().unwrap(), value.to_str().unwrap()))
            .collect();
        assert_eq!(
            pairs,
            [
                ("PATH", "/a:/b"),
                ("EMPTY", ""),
                ("EQ", "a=b"),
                ("MULTI", "one\ntwo")
            ]
        );
    }

    #[test]
    fn without_path_it_is_not_an_environment() {
        assert!(parse(b"HOME=/h\0").is_none());
        assert!(parse(b"").is_none());
    }

    #[test]
    fn skips_lines_without_a_name() {
        let vars = parse(b"=x\0junk\0PATH=/p\0").unwrap();

        assert_eq!(vars.len(), 1);
    }
}
