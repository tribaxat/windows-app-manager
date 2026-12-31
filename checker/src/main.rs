#![windows_subsystem = "windows"]
use inventory::*;
use std::path::PathBuf;
fn main() {
    if run().is_err() {
        std::process::exit(1)
    }
}
fn run() -> anyhow::Result<()> {
    // Keep WinRT active across provider threads and subsequent catalog calls.
    let _runtime = Apartment::enter();
    let args: Vec<_> = std::env::args().skip(1).collect();
    let provider = match args.as_slice() {
        [mode] if mode == "--inventory" => Some(catalog::installed_in_worker()?),
        [mode, q] if mode == "--search" || mode == "--exact" => {
            Some(catalog::search_in_worker(q, mode == "--exact")?)
        }
        _ => None,
    };
    if let Some(items) = provider {
        serde_json::to_writer(std::io::stdout().lock(), &items)?;
        return Ok(());
    }
    let diagnostics =
        args.len() == 2 && matches!(args[0].as_str(), "--diagnostics" | "--probe-search");
    anyhow::ensure!(
        args.is_empty() || diagnostics,
        "Unexpected checker arguments"
    );
    let db = if diagnostics {
        Db::open(PathBuf::from(&args[1]))?
    } else {
        Db::local()?
    };
    let result = scan(&db, |_, _| {})?;
    if diagnostics {
        let rows = merge(&result, &db.settings()?);
        let mut report = result
            .reports
            .iter()
            .map(|r| {
                format!(
                    "{}: {} rows, {}ms {}",
                    r.source,
                    r.items.len(),
                    r.elapsed_ms,
                    r.error
                )
            })
            .collect::<Vec<_>>();
        report.push(format!(
            "{} entries, {} eligible, {} unlinked",
            rows.len(),
            rows.iter().filter(|r| r.eligible).count(),
            rows.iter().filter(|r| r.feed.is_none()).count()
        ));
        std::fs::write(db.root.join("sources.txt"), report.join("\n"))?;
        if args[0] == "--probe-search" {
            report.push(format!(
                "Exact search: {:?}",
                catalog::search("7zip.7zip", true).map(|v| v.len())
            ));
            report.push(format!(
                "Text search: {:?}",
                catalog::search("7zip", false).map(|v| v.len())
            ));
        }
        std::fs::write(db.root.join("sources.txt"), report.join("\n"))?;
    }
    Ok(())
}
