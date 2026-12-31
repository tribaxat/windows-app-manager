# Using Windows App Manager

[Getting started](../README.md#getting-started) · [Supported sources](#how-each-source-works) · [Portable recovery](#update-or-restore-a-portable-tool) · [Local data](#local-data-and-removal)

## Review your first scan

Open **All apps**. The first check builds your inventory. Later launches show cached results while you work. Use **Check now** after installing something in another manager. A check never installs software.

Search by name, publisher, ID or location. The discovery source tells you where the app was found. The update channel tells you which provider can change it. For example, an installer you downloaded directly may have an exact match in WinGet.

- **Updates** shows available versions. Select individual rows, **Update shown** for filtered results or **Update all** for the entire eligible inventory. Review and deselect exceptions before confirming.
- **Needs attention** lists holds, stale results and conflicts. Resolve a pin in its original manager, then refresh. If one provider is missing, the others can still run.
- **Unlinked** lets you enter an exact WinGet ID, GitHub repository or HTTPS publisher page. Check the publisher, edition and architecture. A website gives you a manual reference.
- **Activity** records each outcome. A successful command can stay pending until the installed version is verified. Stopping a queue lets its current command finish. Review failed items before retrying.

## Install something new

1. Open **Find apps**. Type at least two characters, then pause or press Enter. You can do this during an inventory scan.
2. Open a result to inspect the publisher, ID and version. If you reach the 80-result limit, narrow the search with a package ID.
3. Select packages across searches and use **Install all** to review the list. Confirm the exact targets. Existing installations and changed targets are skipped.

If results are missing, check **Settings** for provider errors. Confirm that App Installer and the WinGet community source work in the same Windows account. Try `winget search --source winget --id 7zip.7zip --exact` in a terminal to isolate a source problem.

## How each source works

| Source | What to check |
| --- | --- |
| Standalone | Both registry views, for this account and the machine. Matching requires more than a similar name. |
| WinGet | Updates require an identifiable package, supported commands, a recognized source and a clear pin status. |
| Store and AppX | Current-user packages only. If an exact Store target is unavailable, use the Microsoft Store to update it. |
| Chocolatey | Chocolatey CLI 2, with pins respected. Machine-wide changes may require elevation. |
| Scoop | User and global installations. Refresh stale buckets in Scoop. Held packages, persistent data and custom scripts can require manual handling. |
| npm | Direct global packages in the active prefix. Project dependencies are excluded. Check `npm prefix -g` if you use multiple Node installations. |
| Portable | Add an EXE or a folder in **Settings**. The scanner reads file metadata up to eight subfolder levels deep without launching programs. |

## Update or restore a portable tool

Link a trusted GitHub repository as `owner/project`. Use an exact asset pattern such as `Tool-{version}-x64.zip` or leave it blank for manual downloads. Check that the repository belongs to the publisher. A file digest alone cannot tell you who published it.

Automatic replacement after confirmation requires a stable numeric release, a published SHA-256 digest, a ZIP up to 512 MiB and a single root EXE matching the expected file name, product, publisher, architecture and version. Close the tool first.

The app verifies a backup before replacing the executable on a fixed disk. If verification fails, the app attempts recovery. Interrupted swaps are checked at the next desktop launch. If either file has changed unexpectedly, recovery stops for manual review. To undo a successful swap, choose **Restore previous EXE** in the app details. Keep separate backups of your settings and documents.

## Remove an application

Open an app in **All apps** and select **Uninstall**. Review the version, location, ID and scope. Back up your data, tick the confirmation box and confirm. Removal runs one app at a time and cannot be undone. A machine-wide removal affects other accounts.

Direct removal is available for uniquely verified WinGet targets, supported Chocolatey and Scoop packages and global npm packages in the active prefix. A manual link alone cannot authorize removal. **Uninstall in Windows** opens **Installed apps** for other supported cases. Refresh afterward. Removing a watched folder from Settings stops tracking it and leaves its files in place.

## Checks, notifications and appearance

In **Settings**, choose **System**, **Light** or **Dark**. Optionally enable the daily check at 10 AM local time. The checker runs while you are signed in, catches up after a missed check and exits. Read reminders under **Notifications** or exclude individual apps. Windows and third-party installers can still prompt during a change you confirm.

## Local data and removal

Both the installed and portable editions store inventory, preferences and backups under `%LOCALAPPDATA%\AppManagerRust\Data`. Keep these files private. The scheduled task name starts with `AppManagerRust-Daily-`.

To move or remove a portable copy, disable scheduled checks first. To remove an installed copy, use Windows **Settings → Apps → Installed apps**. The uninstaller removes the task and retains your data and backups.
