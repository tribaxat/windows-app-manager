# Snooze an update until a date or the next release

Suggested labels: `enhancement`, `updates`

I need to postpone one problematic update while continuing to receive other reminders.

## Acceptance criteria

- [ ] Offer tomorrow, one week, a custom date or skip this version. Show the reason and expiry in app details.
- [ ] Keep the app visible and out of bulk updates by default while snoozed. Let me end a snooze or explicitly update now.
- [ ] Re-enable reminders at expiry or on a different release as appropriate. Preserve existing package-manager pins and notification preferences.

## Verification

Check restart persistence, a daylight-saving change, a version change and an active manager pin. Verify that no Windows toast appears.
