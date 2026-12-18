# Tycoon3 local post office — deterministic device verification (V5 TEST)

Exact supported package only. Automatically enabled by the native session, no host sockets, no changes to imported game files. This is a deliberately non-balanced verification build, not the final release.

## Device workflow

Back up the original game save and private mailbox together before updating. Ensure at least 10 free cow slots, enough money for 12 breeding attempts and any native eligibility requirements. Use the original post office without opening the cheat menu. Do not restart during the 12 attempts: the cursor is session-local and starts at 1 on a new native session. Select any of the supported local partners. The first 12 valid breeding results are ordered as follows:

| Attempt | Expected |
|---|---|
| 1 | Super cow (6) |
| 2–5 | Golden power suit, stamina gloves, agility shoes, ocarina (one each; inspect equipment list) |
| 6–11 | Ordinary cow codes 0 through 5 in order |
| 12 | Native failure (7) |

The selected outcome is deterministic, but the native game still controls cost, eligibility, cow capacity and save. A failed or already-owned gold candidate returns the native failure branch in TEST mode, not an ordinary cow. The local handler advances the cursor on delivery of the result byte, not on a cancelled connection. After step 12, prior provisional probability rules resume until restart. Gold notifications are not reconstructed; inspect the actual gear list. Check quantities and cost before/after each action, note mismatches and export diagnostics even if a step fails.

After breeding, open the mailbox, claim any existing parcel, then leave/reopen the mailbox. The first empty mailbox lookup generates one unsolicited test parcel containing 1 fruit and 1 super cow, with no outgoing gift required. If an older parcel remains, it must be successfully claimed before the new one can appear. Leave the test parcel unclaimed, save in game, exit normally, restart and check that it remains. Claim, check both rewards, reopen and verify it cannot be claimed twice; save normally and restart to verify inventory persistence. Test equipment strengthening using the fruit and a resident reward only if native conditions allow. Full-capacity test is optional and must use a backup. Export all logs before and after restart (the native engine may save separate per-session logs).

## Implementation and limits

- Existing registration, search, protocol and outgoing gifts retained. The exact package identity gates all behavior. No real phone numbers or external connections. Existing sender field is the reserved offline dummy ID.
- The original handle flag is a reference count; any nonzero count is valid, not only 1. The resolver checks expected roots, handle bounds, native size table, adjacent indirect allocation header, readable data, and expected array lengths before acting. Removed the arbitrary <=100 test on all unrelated equipment bytes; still only change a verified unowned gold field from 0 to 1. Real device root/size validation has not yet been confirmed. Detailed reasons are logged if verification fails.
- Golden gear remains a narrowly scoped compatibility extension: the native cow response path does not grant it itself. Award only on result delivery, readback and rollback checks retained. For deterministic test failures no alternate cow is substituted. The exact original server's reward table is unknown.
- The inbox is still stored in private/tycoon3_offline_mail_v1.bin, a 12-byte record. T3M1 is read without losing pending gifts. T3M2 uses the same counts and means the one-time test parcel has been generated, even when empty. Final release must accept T3M2 or migrate it without losing mail. Older V4 engines do not accept T3M2; restore backed-up mailbox if rolling back. The test parcel is an invented test behavior, not original server semantics.
- Claim is staged and mailbox clear is deferred until the result byte is delivered; capacity is rechecked. Failed store or capacity leaves mail intact and returns failure. This reduces loss on connection cancellation, but game save and mailbox writes are not atomic. Do not force quit or restore only one file. Outgoing gift behavior is unchanged. Resident event still requires native eligibility.
- Diagnostics V5 TEST include each allocation failure reason, sequence cursor, pending mail and award statuses. Logs stay private. Rust regression tests included; they were not run here. Final build must remove/disable forced sequencing and test gift generation; retain migration compatibility and remove confirmed diagnostics after user verification.
