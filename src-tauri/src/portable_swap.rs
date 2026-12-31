use anyhow::{Context, Result, ensure};
use inventory::{
    Backup, Db, Entry, Event, PORTABLE, Package, RELEASES,
    commands::download,
    new_id, now,
    portable::{describe, is_link},
    repo, same,
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};
use tempfile::Builder;
use zip::ZipArchive;
const LIMIT: u64 = 512 * 1024 * 1024;

fn digest(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut h = Sha256::new();
    std::io::copy(&mut file, &mut h)?;
    Ok(format!("{:x}", h.finalize()))
}
fn validate(path: &Path) -> Result<()> {
    ensure!(
        path.is_absolute()
            && !path.to_string_lossy().starts_with("\\\\")
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("exe")),
        "Choose an executable on a local disk."
    );
    for p in path.ancestors() {
        ensure!(
            !is_link(p) && fs::symlink_metadata(p)?.file_attributes() & 0x400 == 0,
            "Linked paths are not supported."
        );
    }
    ensure!(
        inventory::portable::fixed_volume(path) && fs::metadata(path)?.is_file(),
        "Expected a regular file on a fixed local drive."
    );
    Ok(())
}
fn stage(exe: &Path) -> Result<tempfile::NamedTempFile> {
    Ok(Builder::new()
        .prefix(".appmanager-")
        .suffix(".exe")
        .tempfile_in(exe.parent().context("Missing installation folder")?)?)
}
fn replace(file: &Path, with: &Path) -> Result<()> {
    // Both paths are siblings on a local volume. Windows performs the replacement as one operation.
    fs::rename(with, file)
        .context("Could not replace the EXE. Close the portable app and check folder permissions.")
}
pub fn update(db: &Db, row: &Entry) -> Result<()> {
    let p = row.feed.as_ref().context("No release source.")?;
    ensure!(
        row.app.source == PORTABLE
            && p.source == RELEASES
            && row.eligible
            && repo(&p.id)
            && p.digest.len() == 64
            && p.url.to_lowercase().starts_with(&format!(
                "https://github.com/{}/releases/download/",
                p.id.to_lowercase()
            )),
        "This release lacks a verified procedure."
    );
    validate(Path::new(&row.app.path))?;
    let zip = Builder::new()
        .suffix(".zip")
        .tempfile_in(&db.root)?
        .into_temp_path();
    download(&p.url, &zip)?;
    from_archive(db, row, &zip, |_| Ok(()))
}
pub fn from_archive(
    db: &Db,
    row: &Entry,
    archive: &Path,
    checkpoint: impl Fn(&str) -> Result<()>,
) -> Result<()> {
    let exe = Path::new(&row.app.path);
    validate(exe)?;
    let offer = row.feed.as_ref().context("Missing release")?;
    ensure!(
        fs::metadata(archive)?.len() <= LIMIT && digest(archive)? == offer.digest,
        "ZIP digest mismatch or oversized archive."
    );
    let mut zip = ZipArchive::new(File::open(archive)?)?;
    ensure!(
        zip.len() == 1,
        "Only a ZIP containing a single EXE is supported."
    );
    let mut member = zip.by_index(0)?;
    ensure!(
        member.is_file()
            && !member.is_symlink()
            && member.size() <= LIMIT
            && member
                .name()
                .eq_ignore_ascii_case(&exe.file_name().unwrap().to_string_lossy()),
        "The ZIP must contain the expected EXE at its root."
    );
    let mut staged = stage(exe)?;
    let size = std::io::copy(&mut member.by_ref().take(LIMIT + 1), staged.as_file_mut())?;
    ensure!(
        size <= LIMIT && size == member.size(),
        "Invalid executable size."
    );
    staged.as_file_mut().flush()?;
    staged.as_file().sync_all()?;
    swap(
        db,
        &row.app,
        &staged.into_temp_path(),
        &row.next,
        checkpoint,
    )
}
fn swap(
    db: &Db,
    expected: &Package,
    stage: &Path,
    version: &str,
    checkpoint: impl Fn(&str) -> Result<()>,
) -> Result<()> {
    let exe = Path::new(&expected.path);
    validate(exe)?;
    let old = describe(exe)?;
    let next = describe(stage)?;
    ensure!(
        old.key == expected.key
            && old.version == expected.version
            && old.publisher == next.publisher
            && old.name == next.name
            && old.arch == next.arch
            && old.arch != "Other"
            && same(&next.version, version),
        "The product, publisher, architecture or version did not match."
    );
    ensure!(
        db.get::<Backup>("pending", &old.key)?.is_none(),
        "An earlier change needs recovery."
    );
    let dir = db.root.join("Backups").join(new_id());
    fs::create_dir_all(&dir)?;
    let original = dir.join("original.exe");
    let b = Backup {
        key: old.key,
        exe: expected.path.clone(),
        copy: original.display().to_string(),
        digest: digest(exe)?,
        version: old.version,
        replacement: digest(stage)?,
    };
    fs::copy(exe, &original).context("Cannot create a backup. The original is unchanged.")?;
    File::options().write(true).open(&original)?.sync_all()?;
    ensure!(digest(&original)? == b.digest, "Could not verify backup.");
    db.put("pending", &b.key, &b)?;
    let result = (|| -> Result<()> {
        checkpoint("prepared")?;
        ensure!(
            digest(exe)? == b.digest && digest(stage)? == b.replacement,
            "Files changed before replacement."
        );
        replace(exe, stage)?;
        checkpoint("replaced")?;
        ensure!(
            digest(exe)? == b.replacement && same(&describe(exe)?.version, version),
            "Replacement verification failed."
        );
        db.commit_backup(&b)
    })();
    if result.is_err() {
        recover(db, &b)?;
    }
    result
}
fn backup_path(db: &Db, b: &Backup) -> Result<PathBuf> {
    let file = PathBuf::from(&b.copy);
    ensure!(
        file.starts_with(db.root.join("Backups"))
            && file
                .components()
                .all(|c| c != std::path::Component::ParentDir)
            && !is_link(&file)
            && digest(&file)? == b.digest,
        "Backup missing or damaged. Check the backup folder."
    );
    Ok(file)
}
pub fn restore(db: &Db, app: &Package, backup: &Backup) -> Result<()> {
    let exe = Path::new(&app.path);
    validate(exe)?;
    ensure!(
        app.source == PORTABLE
            && app.path == backup.exe
            && app.key == backup.key
            && digest(exe)? == backup.replacement,
        "The current executable changed since the backup. Restore manually to preserve that change."
    );
    let copy = stage(exe)?.into_temp_path();
    fs::copy(backup_path(db, backup)?, &copy)?;
    ensure!(
        digest(&copy)? == backup.digest,
        "Backup verification failed."
    );
    swap(db, app, &copy, &backup.version, |_| Ok(()))
}
fn recover(db: &Db, b: &Backup) -> Result<()> {
    let exe = Path::new(&b.exe);
    validate(exe)?;
    let actual = digest(exe)?;
    if actual != b.digest {
        ensure!(
            actual == b.replacement,
            "Recovery paused because the executable changed independently. Inspect the saved backup."
        );
        let copy = stage(exe)?.into_temp_path();
        fs::copy(backup_path(db, b)?, &copy)?;
        ensure!(digest(&copy)? == b.digest, "Backup verification failed.");
        replace(exe, &copy)?;
        ensure!(digest(exe)? == b.digest, "Rollback could not be verified.");
    }
    db.log(&Event {
        id: new_id(),
        time: now(),
        key: b.key.clone(),
        action: "Recovery".into(),
        name: exe.file_name().unwrap().to_string_lossy().into(),
        state: "Rolled back".into(),
        detail: "Previous EXE verified. Settings preserved.".into(),
        request: None,
    })?;
    db.remove("pending", &b.key)
}
pub fn recover_all(db: &Db) -> Result<()> {
    for pending in db.list::<Backup>("pending", -1)? {
        recover(db, &pending)?;
    }
    Ok(())
}
