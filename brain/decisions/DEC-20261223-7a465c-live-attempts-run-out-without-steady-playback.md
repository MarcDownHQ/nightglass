# DEC-20261223-7a465c A live stream that keeps freezing runs out of attempts

**Kind** Rule

**Status** active

**Who** A viewer reported a live channel that showed its first pictures and froze. The cause on that channel is not confirmed. DEC-20261223-98224b and DEC-20261223-0decf6 cover pictures that freeze while the sound goes on. The thresholds are implementation defaults.

**When** 2026-12-23

**What** The series of attempts in DEC-20261219-e902a9 starts over only after 10 seconds of playback without buffering. Each new attempt is watched for 20 seconds from the moment it opens. When a stream has used every attempt, whether it stalled or ended, the next feed of the channel is tried before showing an error. On Android, a player that says it plays while its position stands still for 3 seconds counts as buffering. The TV player says when it is buffering, after 900 ms.

**Why** Showing one picture gave a stream all its attempts back, so a feed that freezes after a few seconds was reopened forever and the next feed was never tried. Media3 sends no new state when it opens a stream while already buffering, so a second attempt that hung was not watched. TV showed a frozen picture with no explanation during those 20 seconds.

**Where** `windows/src/lib/player.svelte.ts#dropped` `windows/src/lib/player.svelte.ts#watchSteady` `windows/src/lib/player.svelte.ts#watchStall` `windows/src/tv/TvPlayer.svelte` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/Standstill.kt#Standstill`

**Tests** `windows/src/lib/playerRecovery.test.ts` covers repeated freezes, steady playback and hung attempts. `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/StandstillTest.kt` covers the standing clock.

**Evidence** Android TV 14 emulator with a local test server, one feed per channel. A stream that always stops after four seconds of video was reopened with the attempt count climbing from 1 to 8 over five and a half minutes, then showed an error. A stream that stops once showed the buffering message and played on after 21 seconds. Two healthy streams played for 20 seconds each without a false alarm. The standing clock was not reproduced on a device.

**Revisit** If the freeze comes back on a feed that plays in another app, or providers cut healthy streams more often than every 10 seconds.
