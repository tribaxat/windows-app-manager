# Extend migration to Scoop, Chocolatey and global npm tools

Suggested labels: `enhancement`, `migration`

I want to recover command-line tools alongside desktop apps. Build on the [WinGet restore flow](01-move-to-a-new-pc.md) while keeping the WinGet JSON interoperable.

## Acceptance criteria

- [ ] Offer a separate, versioned manifest of provider, package identity, scope and optional version. Include only direct global npm packages. Exclude local projects and credentials.
- [ ] Show missing managers, unresolved buckets, private sources and incompatible scopes. Never install a manager, register a repository or run manifest-provided scripts automatically.
- [ ] Preview operations by provider, reuse confirmation and verification, and save a retryable report. Keep unsupported packages in a manual checklist.

## Verification

Test a scoped npm package, a held Scoop app, a pinned Chocolatey package and two managers exposing the same display name. Verify an absent manager does not stop supported groups.
