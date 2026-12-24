# DEC-20261219-3c0fa9 Watch together: a code to join and a card that folds

**Kind** Rule

**Status** active

**Who** The maintainer, on the stream-sync and sync-live-buttons branches.

**When** 2026-12-08

**What** Sync shows the host's code and guests. Join takes a code, through a letter keypad on TV, and Cancel stops a pending join. The sync card over every screen opens when something needs the viewer and folds into a pill once following or hosting is steady.

**Why** 025e483 introduced the code, the guest list, the guest's state (in sync, out of sync, out of reach) and Quit. 0ea0cae folds the card into a pill; its comment says it opens when something needs the viewer and folds after a moment otherwise.

**Where** `windows/src/lib/SyncCard.svelte` `windows/src/lib/JoinDialog.svelte`

**Tests** No automated check covers the card or dialog. `windows/src/tv/joinPad.test.ts` covers the TV keypad and `windows/src/lib/sync.test.ts` the channel matching they display.

**Evidence** 025e483 (2026-12-08) Sync (Y) shows the code and guests, Join (J) with a code. 4e94afb (2026-12-08) Cancel stops a guest's wait. 0ea0cae (2026-12-09) the card folds into a pill. d8d1e5b (2026-12-11) watch a view through the host.

**Revisit** If sessions gain invitations without codes.
