# DEC-20270101-a93d5e The connection report tells how each video connection ended

**Kind** Rule

**Status** active

**Who** The viewer approved adding the time and reason of each end of a video connection to the report. The agent chose the words, the limits and the extra column.

**When** 2027-01-01

**What** On Android, each connection Media3 opens for a file or an endless stream leaves a line in the report once it is over: when it was asked for, when it ended, how long it lasted, its size and why. `complete` means the server sent all that was asked. `cut` means it broke off, `timed out` that it went silent, `closed` that the player let go, and `failed` that it never opened. A number is the status it was refused with, the attempt the app repeats by itself included. The report has an `ended` column for every line. The totals of a server leave these lines out, as their video is counted already. Segments of a playlist are left out, as they would push everything else off the last 3,000 lines. The address goes from the player to Rust only, never to the page, the log or the report.

**Why** A player goes on for most of a minute on what it loaded, so a connection that ended long before the first refusal left no trace. Without it nobody can tell a provider that cuts a film from one that still counts a connection the player closed.

**Where** `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/Connections.kt#Course` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/Connections.kt#ending` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/PlayerPlugin.kt` `windows/src-tauri/src/mobile.rs#plugin` `windows/core/src/http.rs#video_connection` `windows/core/src/journal.rs#CONNECTION`

**Tests** `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/ConnectionsTest.kt` `windows/core/src/journal.rs`

**Evidence** On a television refused with a 458, the amount of data received showed that the film had stopped arriving about 30 seconds before the refusal. Nothing kept by the app could say why. No real device was tried with this change.

**Revisit** If the same is needed on computers or iOS, whose players do not tell the app about each connection.
