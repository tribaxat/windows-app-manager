# Compare this PC with a saved inventory

Suggested labels: `enhancement`, `migration`

After a reinstall, I want to know which apps I missed and whether versions changed. Reuse the [import preview](01-move-to-a-new-pc.md).

## Acceptance criteria

- [ ] Group by missing, extra, changed, unchanged and unresolved using source plus ID. Keep an unknown version distinct from a mismatch.
- [ ] Filter and export a plain report with no local paths. Show the snapshot date and active provider status.
- [ ] Offer a reviewed installation for missing items only. Comparing inventories must never trigger an uninstall or downgrade.

## Verification

Use identical display names from two sources, a partial refresh and a file with no pinned versions. Confirm no changes occur when opening or closing the comparison.
