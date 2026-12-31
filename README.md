# <img src="brand.svg" alt="" width="40" align="left"> Windows App Manager

[![Windows 11 x64](https://img.shields.io/badge/Windows_11-x64-51216d?style=for-the-badge)](#getting-started)
[![Preview builds](https://img.shields.io/badge/Preview-builds-7c2bc0?style=for-the-badge)](https://github.com/tribaxat/Windows-App-Manager/releases)
[![User guide](https://img.shields.io/badge/User-guide-51405e?style=for-the-badge)](docs/USER-GUIDE.md)
[![License MIT](https://img.shields.io/badge/License-MIT-ffcb08?style=for-the-badge&labelColor=40104e)](LICENSE)

Windows App Manager brings desktop programs, Microsoft Store apps, portable tools and global npm packages into one searchable list. See what you have, which apps need updates and which package manager can update each copy.

A program you installed by hand might already have a matching WinGet package. Windows App Manager can link the two using installation details. If the match is uncertain, you can review it yourself.

**Checks can run daily. You decide what gets installed, updated or removed.** New versions appear in the app’s notification panel, without Windows notification pop-ups.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/dark.png">
  <img src="docs/images/light.png" alt="The All apps screen with sample installations, version numbers and update status">
</picture>

[Light theme](docs/images/light.png) · [Dark theme](docs/images/dark.png) · [Find apps](docs/images/find-apps.png)

## Getting Started

You need **Windows 11 x64** and the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). For WinGet search and installation, make sure [App Installer](https://apps.microsoft.com/detail/9nblggh4nns1) is available. Chocolatey, Scoop and npm are optional.

> [!IMPORTANT]
> This is an unsigned preview. Check the package ID, publisher and installation scope before confirming a change. Machine-wide changes may affect other users.

### Quick Start

1. Open [Releases](https://github.com/tribaxat/Windows-App-Manager/releases) and download **Windows-App-Manager-Setup-x64.exe** from a published preview. If no build is available yet, [build from source](CONTRIBUTING.md#build-on-windows).
2. Run the installer. Choose whether to check daily while signed in.
3. Open **All apps** and let the first check finish. Open **Updates**, select the apps you want and review the proposed versions.
4. Confirm your selection. **Activity** shows which changes were verified, skipped or still need attention.

> [!TIP]
> Looking for something new? Open **Find apps** and type two or more characters. You can search while the first inventory check is running. Select packages across several searches and review them together.

### Alternative Methods

<details>
<summary>Run the portable version</summary>

1. Download **Windows-App-Manager-Portable-x64.zip** from [Releases](https://github.com/tribaxat/Windows-App-Manager/releases).
2. Extract the entire archive. Open `app-manager-rust.exe` in the extracted folder.
3. Keep the checker and both DLLs beside it. Disable scheduled checks before moving the folder.

The portable build still keeps your inventory and preferences in your Windows profile.

</details>

<details>
<summary>Build from source</summary>

Install the [build prerequisites](CONTRIBUTING.md#build-on-windows), then run these commands in PowerShell 7.

```powershell
git clone https://github.com/tribaxat/Windows-App-Manager.git
Set-Location Windows-App-Manager
.\packaging\Build.ps1
```

Find the installer, portable ZIP and checksums in `artifacts`. You can also run the unpacked app from its versioned subfolder.

</details>

## Features

### Manage installed apps

- Search by name, publisher, package ID or path. Filter by installation source or update channel.
- Update one app, selected apps, all eligible apps or just the filtered results.
- Inspect pins, missing providers and conflicting records in **Needs attention**.
- Connect **Unlinked** apps to a WinGet ID, GitHub repository or publisher website.
- Uninstall one verified installation at a time, or open Windows Settings for unsupported cases.

### Install new apps

- Search the WinGet catalog and see which matches are already installed.
- Open a result to check the publisher and version. Add other packages to the same installation list.
- Review exact targets before installation. If a target changes, the app skips it.

### Track portable tools

- Watch selected folders or add individual EXEs without launching them.
- Link a trusted GitHub release to update supported single-EXE ZIPs.
- Restore the previous executable from a verified backup if you need to go back.

### Stay informed

- Schedule a daily check at 10 AM local time or use **Check now**.
- Read notifications in the app and exclude individual apps from reminders.
- Choose **Light**, **Dark** or **System** in Settings.

## Supported Sources

| Source | What the app can do |
| --- | --- |
| WinGet | Find, install, update and uninstall identified packages |
| Microsoft Store and AppX | List current-user packages and target supported Store updates |
| Standalone programs | Read Windows installation records and link reliable matches |
| Portable EXEs | Track files and update supported releases with backup and recovery |
| Chocolatey and Scoop | Check installed packages and respect manager-specific restrictions |
| npm | Manage direct global packages in the active prefix |

See the [user guide](docs/USER-GUIDE.md) for provider limits, local data, recovery and common questions.

## Roadmap

The first proposed feature is **Move to a new PC**. Export your WinGet apps before wiping Windows, then import the file on a clean machine, review the available versions and reinstall your selection. This feature is planned. See the [roadmap](docs/ROADMAP.md) for the complete backlog.

## Community & Contributions

- [Report a bug or request a feature](https://github.com/tribaxat/Windows-App-Manager/issues/new/choose). Remove private paths and application lists from reports.
- [Contribute](CONTRIBUTING.md) with a fix, test case or documentation change.
- [Report a security concern](SECURITY.md) privately.

## License

Windows App Manager is available under the [MIT License](LICENSE). Third-party components retain their [own licenses](THIRD-PARTY-NOTICES.md).
