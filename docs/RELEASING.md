# Windows release checklist

The [Windows workflow](../.github/workflows/windows.yml) builds x64 packages for pull requests to `main`, pushes to `main`, manual runs and pushed `v*` tags. Only a pushed tag matching the project version can create a **draft** release. Publishing the draft is a separate maintainer action.

## Prepare the version

1. Review changes, third-party terms and known limitations. Ensure private vulnerability reporting is available before public distribution.
2. Use a numeric `major.minor.patch` version. Update `package.json`, both root version entries in `package-lock.json`, `Cargo.toml` and `src-tauri/tauri.conf.json`. Refresh `Cargo.lock` with Cargo when the workspace version changes. Review the lockfile diff.
3. From a clean Windows checkout with the [build prerequisites](../CONTRIBUTING.md#build-on-windows), verify the intended tag and build the packages.

```powershell
$version = .\packaging\Test-Version.ps1
.\packaging\Test-Version.ps1 -Tag "v$version"
.\packaging\Build.ps1
```

Confirm `artifacts` contains `Windows-App-Manager-Setup-x64.exe`, `Windows-App-Manager-Portable-x64.zip` and `SHA256SUMS.txt`. Check the portable folder for the checker, both DLLs, quick start and license notices.

## Exercise the packages

- Copy the installer and [Test-Sandbox.ps1](../packaging/Test-Sandbox.ps1) into the same folder inside a fresh Windows Sandbox with WebView2. Run `.\Test-Sandbox.ps1` there. It installs the app, checks the scheduled task and desktop views, reinstalls, removes the app and checks that user data survives.
- On a disposable Windows 11 x64 VM, test the installer with the daily check disabled. Test the extracted portable app in a path containing spaces. Confirm the themes, WinGet search, batch review, cancellation, optional provider failures and recovery with dummy applications.
- Inspect the release notes and remove any machine-specific paths or inventory data.

## Create and review the draft

After the release commit has passed the main branch checks and is approved for release, push its matching annotated tag from that commit. The following commands initiate a GitHub release build.

```powershell
$version = .\packaging\Test-Version.ps1
git tag -a "v$version" -m "Windows App Manager $version"
git push origin "refs/tags/v$version"
```

The build job has read access. It saves the three files as a workflow artifact. The release job checks their SHA-256 digests on Linux and uses the repository token with write access to attach the files to a draft. A failed build or mismatched tag must leave no new release.

Before publishing, download the draft assets, compare `Get-FileHash -Algorithm SHA256` for both packages against the downloaded checksum file and test the actual downloads. Mark unsigned previews as pre-releases and state the Windows requirements. If a draft already exists, inspect its assets before retrying.
