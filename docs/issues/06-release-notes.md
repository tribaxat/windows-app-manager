# Show publisher release notes before updating

Suggested labels: `enhancement`, `updates`

I want to check for breaking changes before approving a batch update.

## Acceptance criteria

- [ ] Show release notes or a source link for the proposed version when the provider supplies them. Identify the provider and target version.
- [ ] Display remote content as untrusted text. Open validated HTTPS links only on user action and never execute embedded content.
- [ ] Cache by source, package and version. A missing or offline release page must leave the update review usable.

## Verification

Test missing links, long text, HTML, redirects, an offline provider and a version change while the review is open.
