# Keep rotating backups of the WinGet app list

Suggested labels: `enhancement`, `migration`

I want an up-to-date recovery file even if my PC fails before I can export it. Builds on [WinGet export](01-move-to-a-new-pc.md).

## Acceptance criteria

- [ ] Let me opt in, choose a destination, frequency and number of successful exports to keep. Explain the risk of keeping the only copy on the Windows drive.
- [ ] Write and validate a temporary file before replacing an export. Rotate only files this feature created. Never replace a good backup after a partial scan.
- [ ] Show the last successful export, package count and failures inside the app. Leave the last good copy intact when the destination is unavailable.

## Verification

Simulate an unplugged USB drive, a full volume, a failed provider and a retention limit of two. Check that unrelated files survive.
