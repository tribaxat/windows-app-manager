use crate::*;
use crate::{commands::github, managers::field};
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;
use windows::{
    Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
    core::HSTRING,
};

fn metadata(path: &Path) -> (String, String, String) {
    let file = HSTRING::from(path.as_os_str());
    // Windows copies the version resource into a caller-owned buffer. Read only
    // the returned subranges and copy strings before the buffer goes out of scope.
    unsafe {
        let size = GetFileVersionInfoSizeW(&file, None);
        if size == 0 || size > 16 * 1024 * 1024 {
            return Default::default();
        }
        let mut data = vec![0u8; size as usize];
        if GetFileVersionInfoW(&file, None, size, data.as_mut_ptr().cast()).is_err() {
            return Default::default();
        }
        let query = |field: &str, bytes: usize| -> &[u8] {
            let mut ptr = std::ptr::null_mut();
            let mut len = 0;
            if !VerQueryValueW(
                data.as_ptr().cast(),
                &HSTRING::from(field),
                &mut ptr,
                &mut len,
            )
            .as_bool()
                || ptr.is_null()
            {
                return &[];
            }
            let start = (ptr as usize).wrapping_sub(data.as_ptr() as usize);
            data.get(start..start.saturating_add(len as usize * bytes))
                .unwrap_or_default()
        };
        let lang = query(r"\VarFileInfo\Translation", 1);
        let code = if lang.len() >= 4 {
            format!(
                "{:04x}{:04x}",
                u16::from_le_bytes([lang[0], lang[1]]),
                u16::from_le_bytes([lang[2], lang[3]])
            )
        } else {
            "040904b0".into()
        };
        let value = |key: &str| {
            let raw = query(&format!("\\StringFileInfo\\{code}\\{key}"), 2);
            let words: Vec<_> = raw
                .chunks_exact(2)
                .map(|v| u16::from_le_bytes([v[0], v[1]]))
                .take_while(|c| *c != 0)
                .collect();
            String::from_utf16_lossy(&words).trim().to_owned()
        };
        let mut version = value("ProductVersion");
        if numeric(&version).is_none() {
            version = value("FileVersion");
        }
        (value("ProductName"), value("CompanyName"), version)
    }
}
pub fn key(path: &Path) -> String {
    format!("file:{}", path.to_string_lossy().to_lowercase())
}
pub fn fixed_volume(path: &Path) -> bool {
    let Some(root) = path.ancestors().last() else {
        return false;
    };
    // DRIVE_FIXED. Pass an absolute volume root with its terminating backslash.
    unsafe {
        windows::Win32::Storage::FileSystem::GetDriveTypeW(&HSTRING::from(root.as_os_str())) == 3
    }
}
pub fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.file_attributes() & 0x400 != 0)
}
pub fn describe(path: &Path) -> Result<Package> {
    ensure!(
        path.is_absolute()
            && !is_link(path)
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe")),
        "Expected a regular local EXE."
    );
    let mut file = File::open(path)?;
    let mut head = [0; 64];
    file.read_exact(&mut head)?;
    ensure!(&head[..2] == b"MZ", "Invalid executable");
    file.seek(SeekFrom::Start(
        u32::from_le_bytes(head[60..64].try_into()?) as u64,
    ))?;
    let mut pe = [0; 24];
    file.read_exact(&mut pe)?;
    ensure!(
        &pe[..4] == b"PE\0\0" && u16::from_le_bytes([pe[22], pe[23]]) & 0x2000 == 0,
        "Expected a PE application."
    );
    let arch = match u16::from_le_bytes([pe[4], pe[5]]) {
        0x8664 => "x64",
        0x14c => "x86",
        0xaa64 => "ARM64",
        _ => "Other",
    };
    let (mut name, publisher, version) = metadata(path);
    if name.is_empty() {
        name = path.file_stem().unwrap().to_string_lossy().into();
    }
    let mut p = Package::new(
        key(path),
        PORTABLE,
        &path.file_name().unwrap().to_string_lossy(),
        &name,
        &version,
    );
    p.publisher = publisher;
    p.arch = arch.into();
    p.path = path.display().to_string();
    p.scope = "Folder".into();
    Ok(p)
}
pub fn files(settings: &Settings) -> Result<Vec<Package>> {
    let mut paths = BTreeMap::new();
    for file in &settings.files {
        let path = PathBuf::from(file);
        paths.insert(key(&path), (path, true));
    }
    for dir in &settings.folders {
        ensure!(
            Path::new(dir).is_dir() && !is_link(Path::new(dir)),
            "A selected portable folder is offline or linked. Check Settings."
        );
        for item in WalkDir::new(dir)
            .max_depth(9)
            .follow_links(false)
            .into_iter()
            .filter_entry(|d| {
                !is_link(d.path()) && !d.file_name().to_string_lossy().starts_with(".appmanager-")
            })
            .flatten()
        {
            if item.file_type().is_file()
                && item
                    .path()
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
            {
                paths
                    .entry(key(item.path()))
                    .or_insert((item.into_path(), false));
            }
        }
    }
    let mut rows = vec![];
    for (k, (path, manual)) in paths {
        match describe(&path) {
            Ok(p) => rows.push(p),
            Err(_) if manual => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let mut p = Package::new(k, PORTABLE, &name, &name, "");
                p.stale = true;
                p.path = path.display().to_string();
                p.note = "The selected executable is missing or unreadable.".into();
                rows.push(p)
            }
            _ => {}
        }
    }
    Ok(rows)
}
pub fn release(key: &str, link: &Link, doc: &serde_json::Value) -> Result<Package> {
    ensure!(repo(&link.target), "Invalid repository.");
    let mut p = Package::new(
        format!("release:{key}"),
        RELEASES,
        &link.target,
        &link.target,
        "",
    );
    p.url = format!("https://github.com/{}/releases/latest", link.target);
    let tag = field(doc, "tag_name");
    if numeric(tag).is_none() {
        p.manual("Review the publisher's version scheme.");
        return Ok(p);
    }
    p.next = tag.trim_start_matches(['v', 'V']).to_string();
    if link.asset.is_empty() {
        p.manual("Open the release page to update.");
        return Ok(p);
    }
    let name = link.asset.replace("{version}", &p.next);
    let assets = doc["assets"].as_array().context("Missing release assets")?;
    let hits: Vec<_> = assets.iter().filter(|a| field(a, "name") == name).collect();
    if hits.len() != 1 || !valid_id(&name) || !name.to_ascii_lowercase().ends_with(".zip") {
        p.manual("Configured ZIP is missing or ambiguous.");
        return Ok(p);
    }
    let digest = field(hits[0], "digest")
        .strip_prefix("sha256:")
        .unwrap_or_default();
    let url = field(hits[0], "browser_download_url");
    if digest.len() != 64
        || !digest.bytes().all(|b| b.is_ascii_hexdigit())
        || !url.eq_ignore_ascii_case(&format!(
            "https://github.com/{}/releases/download/{tag}/{name}",
            link.target
        ))
    {
        p.manual("ZIP URL or SHA-256 digest unavailable.");
        return Ok(p);
    }
    p.url = url.into();
    p.digest = digest.to_ascii_lowercase();
    Ok(p)
}
pub fn releases(settings: &Settings) -> Result<Vec<Package>> {
    let mut rows = vec![];
    let start = std::time::Instant::now();
    for (key, link) in settings.links.iter().filter(|(_, l)| l.source == RELEASES) {
        if !repo(&link.target) {
            bail!("Invalid linked repository.")
        }
        let fetch = || -> Result<Package> {
            ensure!(start.elapsed().as_secs() < 100, "Release check timed out.");
            release(
                key,
                link,
                &github(&format!(
                    "https://api.github.com/repos/{}/releases/latest",
                    link.target
                ))?,
            )
        };
        rows.push(fetch().unwrap_or_else(|_| {
            let mut p = Package::new(
                format!("release:{key}"),
                RELEASES,
                &link.target,
                &link.target,
                "",
            );
            p.stale = true;
            p.url = format!("https://github.com/{}/releases/latest", link.target);
            p.manual("Release unavailable. Check the repository or GitHub rate limit.");
            p
        }));
    }
    Ok(rows)
}
