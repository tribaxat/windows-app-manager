use crate::*;
use anyhow::{Context, Result, bail};
use std::{
    io::Read,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

fn locate(file: &str) -> Result<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|p| p.is_absolute())
        .map(|p| p.join(file))
        .find(|p| p.is_file())
        .with_context(|| format!("{file} is not installed or not on PATH."))
}
fn system() -> PathBuf {
    PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32")
}
pub fn hidden(path: impl AsRef<Path>) -> Command {
    let mut c = Command::new(path.as_ref());
    c.creation_flags(0x08000000)
        .current_dir(system())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env("NO_COLOR", "1")
        .env("NPM_CONFIG_UPDATE_NOTIFIER", "false")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "Never");
    c
}
pub fn tool(source: &str) -> Result<Command> {
    Ok(match source {
        WINGET | STORE => hidden(
            PathBuf::from(
                std::env::var_os("LOCALAPPDATA").context("Missing local application folder")?,
            )
            .join("Microsoft/WindowsApps")
            .join(if source == WINGET {
                "winget.exe"
            } else {
                "store.exe"
            }),
        ),
        NPM => {
            let npm = locate("npm.cmd")?
                .parent()
                .unwrap()
                .join("node_modules/npm/bin/npm-cli.js");
            if !npm.is_file() {
                bail!("Could not locate the active npm CLI.")
            }
            let mut cmd = hidden(locate("node.exe")?);
            cmd.arg(npm);
            cmd
        }
        SCOOP => {
            let mut cmd = hidden(system().join("WindowsPowerShell/v1.0/powershell.exe"));
            cmd.args(["-NoProfile", "-NonInteractive", "-File"])
                .arg(locate("scoop.ps1")?);
            cmd
        }
        CHOCO => hidden(locate("choco.exe")?),
        "curl" => hidden(system().join("curl.exe")),
        "task" => hidden(system().join("schtasks.exe")),
        "identity" => hidden(system().join("whoami.exe")),
        "catalog" => hidden(std::env::current_exe()?.with_file_name("app-manager-checker.exe")),
        _ => bail!("Unsupported tool"),
    })
}
// Keep diagnostic output in memory. Logs never contain raw tool output.
pub fn read(source: &str, args: &[&str]) -> Result<String> {
    let lookup = source == "catalog" && matches!(args.first(), Some(&"--search" | &"--exact"));
    let timeout = Duration::from_secs(if lookup { 15 } else { 90 });
    let mut child = tool(source)?
        .args(args)
        .stdout(Stdio::piped())
        .spawn()
        .with_context(|| format!("Unable to start {source}."))?;
    let mut stream = child.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut buf = Vec::new();
        stream
            .by_ref()
            .take(16 * 1024 * 1024)
            .read_to_end(&mut buf)?;
        Ok::<_, std::io::Error>(buf)
    });
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            if lookup {
                bail!(
                    "WinGet did not respond within 15 seconds. Check your connection and try again."
                )
            }
            bail!("{source} timed out.")
        }
        thread::sleep(Duration::from_millis(60))
    };
    let out = reader
        .join()
        .map_err(|_| anyhow::anyhow!("Unable to read {source} output"))??;
    if !status.success()
        && !(source == NPM && args.first() == Some(&"outdated") && status.code() == Some(1))
    {
        if lookup {
            bail!(
                "WinGet could not load the catalog. Check App Installer, the winget source and your connection, then try again."
            )
        }
        bail!(
            "{source} returned {}. Check the connection, permissions and source terms.",
            status.code().unwrap_or(-1)
        )
    }
    Ok(String::from_utf8_lossy(&out)
        .trim_start_matches('\u{feff}')
        .trim()
        .into())
}
pub fn github(url: &str) -> Result<serde_json::Value> {
    let text = read(
        "curl",
        &[
            "-q",
            "--fail",
            "--silent",
            "--proto",
            "=https",
            "--max-time",
            "18",
            "--max-filesize",
            "4194304",
            "--user-agent",
            "AppManagerRust/0.1",
            url,
        ],
    )?;
    Ok(serde_json::from_str(&text)?)
}
pub fn download(url: &str, output: &Path) -> Result<()> {
    let status = tool("curl")?
        .args([
            "-q",
            "--fail",
            "--silent",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-time",
            "300",
            "--max-filesize",
            "536870912",
            "--user-agent",
            "AppManagerRust/0.1",
            "--output",
        ])
        .arg(output)
        .arg(url)
        .status()?;
    if !status.success() {
        bail!("Could not download a verified release within 512 MB.")
    }
    Ok(())
}
