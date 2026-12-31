# Explain why a package manager stopped working

Suggested labels: `enhancement`, `diagnostics`

When search is empty or a provider is stale, I want to distinguish an unavailable source from a genuine no-results response.

## Acceptance criteria

- [ ] Separate missing tools, stale caches, unreachable sources, timeouts, pending agreements and valid empty results where the provider distinguishes them.
- [ ] Offer a read-only retry for one source and show the last successful check. Keep successful inventories visible.
- [ ] Provide a preview of a redacted diagnostic report. Do not send it automatically, reset sources or accept agreements in the background.

## Verification

Disconnect the network, simulate a missing CLI and run a valid empty query. Inspect the exported report for usernames, tokens, local paths and installed package names.
