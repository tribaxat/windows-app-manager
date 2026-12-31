use crate::commands::read;
use crate::*;
use anyhow::{Result, bail};
use windows::ApplicationModel::PackageSignatureKind;
use windows::Management::Deployment::PackageManager;
use windows::core::HSTRING;
use winreg::{RegKey, enums::*};

pub fn registry() -> Result<Vec<Package>> {
    let mut rows: Vec<Package> = vec![];
    for (hive, scope) in [(HKEY_LOCAL_MACHINE, "Machine"), (HKEY_CURRENT_USER, "User")] {
        for (view, arch) in [
            (KEY_WOW64_64KEY, "64-bit view"),
            (KEY_WOW64_32KEY, "32-bit view"),
        ] {
            let base = RegKey::predef(hive);
            let Ok(apps) = base.open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
                KEY_READ | view,
            ) else {
                continue;
            };
            for id in apps.enum_keys().flatten() {
                let Ok(item) = apps.open_subkey_with_flags(&id, KEY_READ | view) else {
                    continue;
                };
                let field = |key: &str| {
                    item.get_value::<String, _>(key)
                        .unwrap_or_default()
                        .trim()
                        .to_owned()
                };
                let name = field("DisplayName");
                if name.is_empty()
                    || item.get_value::<u32, _>("SystemComponent").ok() == Some(1)
                    || !field("ParentKeyName").is_empty()
                    || matches!(
                        field("ReleaseType").as_str(),
                        "Update" | "Hotfix" | "Security Update"
                    )
                {
                    continue;
                }
                let path = field("InstallLocation").trim_matches('"').to_owned();
                let version = field("DisplayVersion");
                if scope == "User"
                    && rows.iter().any(|x| {
                        x.scope == scope
                            && x.id == id
                            && x.path == path
                            && x.version == version
                            && x.name == name
                    })
                {
                    continue;
                }
                let mut p = Package::new(
                    format!("reg:{scope}:{arch}:{id}"),
                    WINDOWS,
                    &id,
                    &name,
                    &version,
                );
                p.path = path;
                p.arch = arch.into();
                p.scope = scope.into();
                p.publisher = field("Publisher");
                p.codes.push(id);
                let url = field("URLInfoAbout");
                if https(&url) {
                    p.url = url;
                }
                rows.push(p);
            }
        }
    }
    if rows.is_empty() {
        bail!("Unable to read the Windows uninstall records.")
    }
    Ok(rows)
}

pub fn store() -> Result<Vec<Package>> {
    let packages = PackageManager::new()?.FindPackagesByUserSecurityId(&HSTRING::new())?;
    let mut rows = vec![];
    for pkg in packages {
        if pkg.IsFramework()? || pkg.IsBundle()? || pkg.IsResourcePackage()? {
            continue;
        }
        let info = pkg.Id()?;
        let family = info.FamilyName()?.to_string();
        let name = pkg
            .DisplayName()
            .map(|s| s.to_string())
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or(info.Name()?.to_string());
        let v = info.Version()?;
        let version = format!("{}.{}.{}.{}", v.Major, v.Minor, v.Build, v.Revision);
        let arch = match info.Architecture()?.0 {
            0 => "x86",
            5 => "ARM",
            9 => "x64",
            11 => "Neutral",
            12 => "ARM64",
            _ => "Unknown",
        };
        let signed = pkg.SignatureKind()? == PackageSignatureKind::Store;
        let mut p = Package::new(
            format!("appx:{family}:{arch}"),
            if signed { STORE } else { APPX },
            &family,
            &name,
            &version,
        );
        p.scope = "User".into();
        p.arch = arch.into();
        p.codes.push(family);
        p.publisher = pkg
            .PublisherDisplayName()
            .or_else(|_| info.Publisher())
            .unwrap_or_default()
            .to_string();
        if signed {
            p.manual("Open Microsoft Store to check this product.");
            p.url = "ms-windows-store://downloadsandupdates".into();
        } else {
            p.note = "No confirmed Store origin.".into();
        }
        rows.push(p);
    }
    if read(STORE, &["updates", "--help"]).is_ok_and(|s| s.contains("--apply"))
        && let Ok(output) = read(STORE, &["updates", "--apply", "false"])
    {
        apply_store_output(&mut rows, &output);
    }
    Ok(rows)
}
pub fn apply_store_output(rows: &mut [Package], text: &str) {
    let none = text.lines().any(|l| l.trim() == "No updates found.");
    let names: Vec<_> = rows.iter().map(|r| r.name.clone()).collect();
    for p in rows.iter_mut().filter(|p| p.source == STORE) {
        if none {
            p.manual = false;
            p.note.clear();
            continue;
        }
        if names.iter().filter(|n| **n == p.name).count() != 1 {
            continue;
        }
        let matched: Vec<Vec<_>> = text
            .lines()
            .map(|l| l.split('│').map(str::trim).collect::<Vec<_>>())
            .filter(|f| f.contains(&p.name.as_str()) && f.contains(&p.version.as_str()))
            .collect();
        if matched.len() != 1 {
            continue;
        }
        let newer_versions: Vec<_> = matched[0].iter().filter(|v| newer(&p.version, v)).collect();
        if newer_versions.len() != 1 {
            continue;
        }
        p.next = newer_versions[0].to_string();
        let ids: Vec<_> = matched[0]
            .iter()
            .filter(|v| {
                v.len() == 12
                    && **v != p.name
                    && v.bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
            })
            .collect();
        if ids.len() == 1 {
            p.id = ids[0].to_string();
            p.manual = false;
            p.note.clear();
        }
    }
}
