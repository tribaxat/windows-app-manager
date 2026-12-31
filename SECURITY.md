# Reporting a security issue

Please use [GitHub private vulnerability reporting](https://github.com/tribaxat/windows-app-manager/security/advisories/new) when enabled. If unavailable, ask the maintainer for a private contact channel without sharing technical details publicly.

Include the app version, Windows build, affected provider, required privileges, minimal reproduction with dummy data, expected behavior and impact. Redact paths, tokens, registry exports and package lists. Keep inventory databases and backups private.

## Preview precautions

- Current preview builds are unsigned. A checksum helps detect a damaged download. Verify where you obtained the file.
- Review package IDs, publishers and installation scope before confirming changes. Installer scripts may affect other users.
- Only link portable tools to repositories you trust. Keep a separate backup of personal files.
- If a target or backup looks wrong, stop the queue, avoid retries and preserve the activity record for private review.
