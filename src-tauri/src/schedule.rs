use anyhow::{Context, Result, ensure};
use inventory::commands::{read, tool};
use std::{io::Write, path::Path};
fn sid() -> Result<String> {
    let out = read("identity", &["/user", "/fo", "csv", "/nh"])?;
    let id = out
        .trim()
        .split(',')
        .next_back()
        .unwrap_or("")
        .trim_matches('"');
    ensure!(
        id.starts_with("S-1-") && id[2..].bytes().all(|b| b.is_ascii_digit() || b == b'-'),
        "Could not determine Windows account."
    );
    Ok(id.into())
}
pub fn xml(file: &Path, user: &str) -> String {
    let path = file
        .to_string_lossy()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task" version="1.4">
<Triggers><CalendarTrigger><StartBoundary>2025-01-01T10:00:00</StartBoundary><ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay></CalendarTrigger></Triggers>
<Principals><Principal id="User"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><StartWhenAvailable>true</StartWhenAvailable><WakeToRun>false</WakeToRun><ExecutionTimeLimit>PT8M</ExecutionTimeLimit></Settings>
<Actions Context="User"><Exec><Command>{path}</Command></Exec></Actions>
</Task>"#
    )
}
pub fn enabled() -> Result<bool> {
    Ok(tool("task")?
        .args(["/Query", "/TN", &format!("AppManagerRust-Daily-{}", sid()?)])
        .status()?
        .success())
}
pub fn set(on: bool) -> Result<()> {
    let user = sid()?;
    let name = format!("AppManagerRust-Daily-{user}");
    let ok = if on {
        let exe = std::env::current_exe()?
            .parent()
            .context("Unknown application directory")?
            .join("app-manager-checker.exe");
        ensure!(
            exe.is_file(),
            "The checker is missing. Keep both executables in the same folder."
        );
        let mut temp = tempfile::Builder::new().suffix(".xml").tempfile()?;
        for u in std::iter::once(0xfeff).chain(xml(&exe, &user).encode_utf16()) {
            temp.write_all(&u.to_le_bytes())?;
        }
        temp.flush()?;
        let file = temp.into_temp_path();
        tool("task")?
            .args(["/Create", "/TN", &name, "/XML"])
            .arg(&file)
            .arg("/F")
            .status()?
            .success()
    } else {
        !enabled()?
            || tool("task")?
                .args(["/Delete", "/TN", &name, "/F"])
                .status()?
                .success()
    };
    ensure!(
        ok && enabled()? == on,
        "Windows Task Scheduler did not accept this change."
    );
    Ok(())
}
