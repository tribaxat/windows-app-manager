# Contributing to Windows App Manager

Use a small, focused change and describe the Windows version, affected provider and tests. Keep real app lists, machine paths, credentials and package caches out of patches. Report sensitive problems through the [security policy](SECURITY.md).

## Build on Windows

Use Windows 11 x64, PowerShell 7.2 or later, Node.js 24 with npm, stable Rust for `x86_64-pc-windows-msvc` with rustfmt, Visual Studio Desktop development with C++ and a Windows SDK. Install WebView2 for the desktop UI and App Installer for live WinGet operations.

From the checkout root, run the bootstrap build before running Cargo directly. It supplies the WinGet metadata needed by `inventory/build.rs`.

```powershell
.\packaging\Build.ps1
```

The build verifies pinned downloads for the native runtime and installer compiler, uses the npm and Cargo lockfiles, tests the project and writes the installer, portable ZIP and SHA-256 checksums under `artifacts`. Use `-SkipInstaller` for a faster first build. Use `-Offline` only after priming tool archives, dependencies and caches locally.

## Development loop

```powershell
cargo build --package app-manager-checker --locked
npm.cmd run tauri dev
```

The desktop app uses your Windows account. Use a disposable VM for tests that modify installed packages, change scheduled tasks or run the installer.

| Directory | Responsibility |
| --- | --- |
| `src` | React UI, filters, selection and review |
| `inventory` | Rust providers, identification, persistence and catalog |
| `src-tauri` | Desktop commands, queues, scheduling and portable recovery |
| `checker` | Background inventory checks |
| `packaging` | Version checks, notices, installer and verification |

Run `npm.cmd run icons` after editing `brand.svg`. Review generated Windows icons before committing.

## Before opening a pull request

```powershell
cargo fmt --all -- --check
npm.cmd run build
npm.cmd test
cargo test --workspace --release --locked
```

To exercise npm removal on two generated packages in a disposable, offline prefix, run the additional test explicitly.

```powershell
cargo test --package app-manager-rust --release --locked npm_fixture -- --ignored
```

Add a regression test when fixing a bug. For package operations, cover a stale target, a conflicting identity and a failed verification. Keep checks read-only, require confirmation for changes and revalidate the exact target before executing. Use synthetic data for screenshots.

See the [roadmap](docs/ROADMAP.md) for proposed work and the [release checklist](docs/RELEASING.md) for packaging.
