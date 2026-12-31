# Save reusable app sets for work, development and gaming

Suggested labels: `enhancement`, `installation`

I want a small set of everyday apps on my laptop and a larger development setup on my desktop. Reuse the [WinGet importer](01-move-to-a-new-pc.md).

## Acceptance criteria

- [ ] Allow named local sets created from installed apps or Find apps. Rename, duplicate, edit and export each set.
- [ ] Merge selected sets by source and package ID. Ask about conflicting versions and show packages already installed.
- [ ] Route changes through the existing review screen. Removing a package from a set must leave installed software alone.

## Verification

Create two overlapping sets, export them and open them on a clean profile. Verify that shared packages appear only once in the review.
