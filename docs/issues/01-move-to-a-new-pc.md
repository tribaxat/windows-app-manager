# Move to a new PC with WinGet export and restore

Suggested labels: `enhancement`, `migration`

Before I wipe my PC, I want to save my apps to a file I can take with me. After reinstalling Windows, I want to see which apps I can restore and reinstall them together.

## Proposed flow

1. On the old PC, open **Move to a new PC → Export**. Refresh the inventory and start with all identified WinGet packages selected.
2. Review exclusions and save a WinGet-compatible JSON file to an external drive or another location that will survive the wipe. Show the final package count and verify that the saved file can be read back.
3. On the new PC, install Windows App Manager, open **Import** and choose the file. Preview which packages are available, already present, unavailable or require a decision.
4. Choose **Install selected** or **Install all compatible**, review the exact targets and confirm once. Show progress, failures and a retry option in **Activity**.

## File format

Use the standard [WinGet export format](https://learn.microsoft.com/en-us/windows/package-manager/winget/export) so the same file works with [WinGet import](https://learn.microsoft.com/en-us/windows/package-manager/winget/import). Group packages by `Sources[].SourceDetails`. Store `PackageIdentifier` under `Sources[].Packages[]`. Omit `Version` by default to request the latest compatible release. Offer an opt-in snapshot of exact versions.

Keep unresolved applications in a separate optional report. Explain that this file saves a software list. Users still need separate backups for documents, settings, licenses and portable binaries.

## Acceptance criteria

- [ ] Include all resolvable WinGet packages, including verified standalone matches. Show each exclusion and its reason. Flag an incomplete scan before saving.
- [ ] Keep only required source metadata, IDs and optional versions. Exclude secrets, user paths, custom commands and installation arguments. Never add a source from an import.
- [ ] Validate the schema and file size locally. Deduplicate by source and ID. Report conflicts, unavailable versions, unknown sources and ambiguous matches. Never silently switch versions or sources.
- [ ] Preview without modifying the PC. Skip installed copies, respect pins and show existing version differences separately. Require explicit confirmation for all changes.
- [ ] Reuse the existing queue and recheck targets immediately before installing. Record verified, failed, skipped and restart-pending results. Allow retry after a reboot without repeating completed installs.

## Verification

Round-trip a sample file through both WinGet and the app in a clean Windows 11 VM. Import it twice. The second pass should propose zero installs. Include a missing version, duplicate ID, malicious source URL, interrupted batch and offline source. Confirm that canceling the preview leaves the machine unchanged.
