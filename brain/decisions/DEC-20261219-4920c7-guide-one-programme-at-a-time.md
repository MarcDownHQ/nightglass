# DEC-20261219-4920c7 The guide shows one programme at a time per channel

**Kind** Rule

**Status** active

**Who** Guillaume Marchand. The maintainer moved programme actions into shared modules and added the programme menu.

**When** 2026-11-08

**What** Programmes are sorted and one that starts before the previous kept one ends is dropped, with a minute of tolerance. The grid starts half an hour before now, on the half hour. A past programme offers replay only inside the channel's catch-up window, a coming one toggles a reminder, and ReminderBanner announces reminders as they start.

**Why** 61fa229: overlapping programmes (two guides for one channel, or a feed with overlapping times) were drawn on top of each other. The epg.ts comment: guides round their times, hence the minute.

**Where** `windows/src/lib/epg.ts#withoutOverlaps` `windows/src/lib/GuideView.svelte` `windows/src/lib/guideActions.ts#programmeState` `windows/src/lib/guideActions.ts#toggleReminder` `windows/src/lib/programmeMenu.ts#programmeMenu` `windows/src/lib/ReminderBanner.svelte`

**Tests** `windows/src/lib/epg.test.ts` covers ordering, repeats and the tolerance. `windows/src/lib/catalogRefresh.test.ts` excludes ended programmes without replay.

**Evidence** 464da74 (2026-11-07) replay and reminders with a notification and banner. 61fa229 (2026-11-08) "Refonte, lot 4": guide grid without overlapping programmes, tested. 4b494a4 (2026-12-13) shared programme actions. 3c80c3f (2026-12-14) programme menu.

**Revisit** If a provider's guide legitimately overlaps, such as parallel events on one channel.
