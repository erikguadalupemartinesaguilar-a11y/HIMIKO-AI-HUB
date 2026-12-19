//! Terminal controlada: sin shell, solo ejecutables permitidos, con tiempo máximo y cancelación.
use himiko_core::{HimikoError, Result};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const ALLOWED: &[&str] = &[
    "git",
    "cargo",
    "gradle",
    "./gradlew",
    "ls",
    "pwd",
    "echo",
    "cat",
    "rustc",
    "node",
    "python3",
];
const FORBIDDEN_CHARS: &[char] = &[';', '|', '&', '>', '<', '`', '$', '\n', '(', ')'];

/// Divide un comando en argumentos (admite comillas simples/dobles) sin invocar ningún shell.
pub fn parse(cmd: &str) -> Result<Vec<String>> {
    let (mut args, mut cur, mut quote) = (vec![], String::new(), None::<char>);
    let mut in_arg = false;
    for ch in cmd.chars() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => {
                quote = Some(ch);
                in_arg = true;
            }
            (None, c) if c.is_whitespace() => {
                if in_arg {
                    args.push(std::mem::take(&mut cur));
                    in_arg = false;
                }
            }
            (None, c) if FORBIDDEN_CHARS.contains(&c) => {
                return Err(HimikoError::Security(format!(
                    "carácter no permitido: {c:?}"
                )));
            }
            (None, c) => {
                cur.push(c);
                in_arg = true;
            }
        }
    }
    if quote.is_some() {
        return Err(HimikoError::Security("comillas sin cerrar".into()));
    }
    if in_arg {
        args.push(cur);
    }
    if args.is_empty() {
        return Err(HimikoError::NotFound("comando vacío".into()));
    }
    Ok(args)
}

pub fn validate(args: &[String]) -> Result<()> {
    if !ALLOWED.contains(&args[0].as_str()) {
        return Err(HimikoError::Security(format!(
            "comando no permitido: {}",
            args[0]
        )));
    }
    if args[0] == "git"
        && args
            .iter()
            .any(|a| a == "--upload-pack" || a.starts_with("--exec") || a == "-c")
    {
        return Err(HimikoError::Security("opción de git no permitida".into()));
    }
    // Los argumentos que parecen rutas no pueden salir del proyecto.
    if args[1..]
        .iter()
        .any(|a| a.split('/').any(|p| p == "..") || a.starts_with('/'))
    {
        return Err(HimikoError::Security(
            "rutas fuera del proyecto no permitidas".into(),
        ));
    }
    Ok(())
}

#[derive(Debug)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub cancelled: bool,
    pub timed_out: bool,
}

pub fn run(cwd: &Path, cmd: &str, timeout: Duration, cancel: &AtomicBool) -> Result<Output> {
    let args = parse(cmd)?;
    validate(&args)?;
    let mut child = Command::new(&args[0])
        .args(&args[1..])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| HimikoError::NotFound(format!("{}: {e}", args[0])))?;
    let start = Instant::now();
    let (mut cancelled, mut timed_out) = (false, false);
    loop {
        if child
            .try_wait()
            .map_err(|e| HimikoError::NotFound(e.to_string()))?
            .is_some()
        {
            break;
        }
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
        }
        if start.elapsed() > timeout {
            timed_out = true;
        }
        if cancelled || timed_out {
            let _ = child.kill();
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let o = child
        .wait_with_output()
        .map_err(|e| HimikoError::NotFound(e.to_string()))?;
    Ok(Output {
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
        exit_code: o.status.code(),
        cancelled,
        timed_out,
    })
}

/// Herramientas realmente presentes en el dispositivo (no se asume nada).
pub fn detect_capabilities() -> Vec<(&'static str, bool)> {
    ALLOWED
        .iter()
        .filter(|c| !c.starts_with("./"))
        .map(|c| {
            let ok = Command::new(c)
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok();
            (*c, ok)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quotes() {
        assert_eq!(
            parse("git commit -m 'hola mundo'").unwrap(),
            vec!["git", "commit", "-m", "hola mundo"]
        );
    }

    #[test]
    fn rejects_injection() {
        for bad in [
            "ls; rm -rf /",
            "ls | cat",
            "echo $(id)",
            "ls && pwd",
            "echo `id`",
            "cat > x",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn rejects_unlisted_commands_and_paths() {
        assert!(validate(&parse("rm -rf x").unwrap()).is_err());
        assert!(validate(&parse("sudo ls").unwrap()).is_err());
        assert!(validate(&parse("cat /etc/passwd").unwrap()).is_err());
        assert!(validate(&parse("cat ../x").unwrap()).is_err());
        assert!(validate(&parse("git -c core.sshCommand=x fetch").unwrap()).is_err());
    }

    #[test]
    fn runs_allowed_command() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("f.txt"), "x").unwrap();
        let o = run(
            d.path(),
            "ls",
            Duration::from_secs(5),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert!(o.stdout.contains("f.txt") && o.exit_code == Some(0));
    }

    #[test]
    fn cancel_stops_process() {
        let d = tempfile::tempdir().unwrap();
        let o = run(
            d.path(),
            "python3 -c 'import time; time.sleep(30)'",
            Duration::from_secs(20),
            &AtomicBool::new(true),
        )
        .unwrap();
        assert!(o.cancelled);
    }
}
