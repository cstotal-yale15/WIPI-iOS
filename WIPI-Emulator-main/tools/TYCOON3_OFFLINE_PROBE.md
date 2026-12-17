# Tycoon3 local post office — integrated offline restoration candidate (V3)

Exact supported package only; automatically enabled in the native session. No host sockets, no changes to the imported game, no direct reward or money writes. The guest handles its own UI, charges, rewards and saving. Other games keep the existing paths.

## Test workflow

Back up the game save and its private mailbox together before testing. Use the in-game post office, not the cheat menu.

- Verify registration and random partner search still work. Select a partner and breed several times, with room in the reward inventory. Failure without a reward is an expected outcome. Check the actual result, charge, reward inventory and persistence after an in-game save and restart.
- For a local gift, enter the reserved dummy recipient `00000000000` (ten zeroes also accepted if the original input limits the length). Send one seed first, inspect the inbox, save and restart before claiming, then claim and check that one fruit was received. Check the inbox again. With spare inventory capacity, repeat using one super cow. Do not enter actual phone numbers. If the game rejects the dummy number before sending, record the exact screen message.
- Test a resident event if available naturally. Do not manipulate the native event state. Export automatic network logs via the existing all-logs ZIP button; no separate reservation required. Share the ZIP privately, not in a repository.

## Local rules and limitations

- Existing registration, search, connection, callbacks and empty-inbox response are retained. The local breeding partner rates are 55, 65 and 75. The provisional chance of a reward is the product of the two rates divided by 100 (percent), capped at 85%; a successful draw returns code 6 with 60% conditional probability, or one of codes 2–5 with 10% each. Code 8 follows a native no-reward branch. This is independently chosen balancing, not recovered server odds. The exact item identity for codes 2–5 needs gameplay verification.
- The send, inbox and claim response formats follow the guest's native serializers/decoders. A local reciprocal parcel maps sent seeds to fruits and sent cows to cows. One pending parcel, maximum 20 each, no real friend lookup. No unsolicited gift generation. The guest performs actual item debits and credits. A read-only capacity check refuses receipt when the supported heap layout cannot be validated or there is insufficient room; the parcel stays pending. Resident reward accepts the native event request only; the original game determines whether to issue it. The original external eligibility policy is unavailable.
- The mailbox lives in `private/tycoon3_offline_mail_v1.bin` inside the individual game data directory. Changes use temporary-file write, sync and rename; invalid/unreadable storage disables gifts. A successful receipt clears the pending entry before acknowledging. There is no cross-file transaction with the native save: abrupt termination, restoring only one file, or abandoning an unsaved game after a send/claim can desynchronize the inventory and mailbox. Use a normal save and exit. Mailbox is not included in the source/IPA and must not be published.
- One state-changing command per socket connection. The existing reconnect behavior is preserved; no external requests. A repeated claim of a cleared parcel is denied. Original protocol lacks a transaction ID, so arbitrary cross-connection replay or crash atomicity is not guaranteed.
- Automatic diagnostics record traffic and mailbox counts; retain until the user confirms functionality. Rust tests added, but compilation and execution are not asserted by this document.
