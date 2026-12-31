# Proposed features

Each link opens a draft GitHub issue with a user story, acceptance criteria and a verification plan. These are proposals for review. The order indicates dependencies and priorities, without a release date.

## Start with a clean Windows installation

On the old PC, export your WinGet package list and save it somewhere that will survive the wipe. On the new PC, import it, check the proposed versions and install all compatible apps or just a selection. Rerunning the import should skip apps that are already installed.

The file describes which packages to reinstall. Back up personal files, settings and licenses separately.

## Issue drafts

| Priority | Proposed issue |
| --- | --- |
| First | [Move to a new PC with WinGet export and restore](issues/01-move-to-a-new-pc.md) |
| Next | [Keep rotating backups of the WinGet app list](issues/02-scheduled-exports.md) |
| Next | [Compare this PC with a saved inventory](issues/03-compare-inventories.md) |
| Next | [Save reusable app sets for work, development and gaming](issues/04-profiles.md) |
| Independent | [Snooze an update until a date or the next release](issues/05-update-snooze.md) |
| Independent | [Show publisher release notes before updating](issues/06-release-notes.md) |
| Independent | [Explain why a package manager stopped working](issues/07-provider-recovery.md) |
| Later | [Extend migration to Scoop, Chocolatey and global npm tools](issues/08-more-managers.md) |

The first milestone is a complete WinGet round trip on a fresh Windows 11 VM. Scheduled exports, comparisons and app sets can reuse the same file format. The update and diagnostic features can proceed independently.

[Back to the README](../README.md)
