# Proposed features

Follow each proposal on GitHub or read the original plan here. The order reflects priorities and dependencies. Release dates are still open.

## Start with a clean Windows installation

On the old PC, export your WinGet package list and save it somewhere that will survive the wipe. On the new PC, import it, check the proposed versions and install all compatible apps or just a selection. Rerunning the import should skip apps that are already installed.

The file describes which packages to reinstall. Back up personal files, settings and licenses separately.

## GitHub issues

| Priority | GitHub | Proposal |
| --- | --- | --- |
| First | [#1](https://github.com/tribaxat/windows-app-manager/issues/1) | [Move to a new PC with WinGet export and restore](issues/01-move-to-a-new-pc.md) |
| Next | [#2](https://github.com/tribaxat/windows-app-manager/issues/2) | [Keep rotating backups of the WinGet app list](issues/02-scheduled-exports.md) |
| Next | [#3](https://github.com/tribaxat/windows-app-manager/issues/3) | [Compare this PC with a saved inventory](issues/03-compare-inventories.md) |
| Next | [#4](https://github.com/tribaxat/windows-app-manager/issues/4) | [Save reusable app sets for work, development and gaming](issues/04-profiles.md) |
| Independent | [#5](https://github.com/tribaxat/windows-app-manager/issues/5) | [Snooze an update until a date or the next release](issues/05-update-snooze.md) |
| Independent | [#6](https://github.com/tribaxat/windows-app-manager/issues/6) | [Show publisher release notes before updating](issues/06-release-notes.md) |
| Independent | [#7](https://github.com/tribaxat/windows-app-manager/issues/7) | [Explain why a package manager stopped working](issues/07-provider-recovery.md) |
| Later | [#8](https://github.com/tribaxat/windows-app-manager/issues/8) | [Extend migration to Scoop, Chocolatey and global npm tools](issues/08-more-managers.md) |

The first milestone is a complete WinGet round trip on a fresh Windows 11 VM. Scheduled exports, comparisons and app sets can reuse the same file format. The update and diagnostic features can proceed independently.

[Back to the README](../README.md)
