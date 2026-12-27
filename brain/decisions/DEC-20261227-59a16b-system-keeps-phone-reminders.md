# DEC-20261227-59a16b A phone's reminders are left with the system

**Kind** Rule

**Status** active

**Who** The user asked for every screen to work on every device. An iPhone simulator pass found that reminders never came while the app was in the background. An Android emulator then showed that the notification plugin could not withdraw one. The design is an agent choice.

**When** 2026-12-27

**What** On a phone, each coming reminder is scheduled with iOS or Android one minute before the program, and the list is handed over again whenever it changes and when the app starts. Setting a reminder asks for the notification permission. Starting the app never does. Coming back to the app hands the list over again, since the permission may have come from Settings. While the page is hidden it takes in no reminder, because that would withdraw the notification. In view, the page shows its banner and the system stays quiet. Computers and TVs keep notifying from the page. One command, `hold_reminders`, hands the whole list to `Reminders.swift` on iOS and `Reminders.kt` on Android. The iOS side takes over the notification delegate and passes on what is not a reminder. The Android side keeps the list, and schedules it again after a restart or an update of the app. Where Android refuses exact alarms, which is the default from Android 12, the notification comes within the ten minutes that end one minute before the program. The app does not ask for the special access that would make it exact.

**Why** Phones suspend the page behind other apps, so its timer never runs. Version 2.8.0 of `tauri-plugin-notification` fails on both. On iOS it reads the time of a scheduled notification in the local time zone although it is written in UTC, and it crashes when a notification scheduled before a relaunch is shown or tapped. On Android it does not store what it schedules, so a cancelled reminder still came and a restart lost them all. An inexact alarm can be late by three quarters of the wait, up to an hour, and a reminder after the start is of little use.

**Where** `windows/src/lib/reminderAlerts.ts` `windows/src/lib/ReminderBanner.svelte` `windows/src-tauri/ios/Sources/Reminders.swift` `windows/src-tauri/gen/android/app/src/main/java/dev/marcdown/nightglass/Reminders.kt` `windows/src-tauri/gen/android/app/src/main/AndroidManifest.xml` `windows/src-tauri/gen/android/app/src/main/res/drawable/ic_reminder.xml` `windows/src-tauri/src/mobile.rs#hold_reminders`

**Tests** `windows/src/lib/reminderAlerts.test.ts` covers what is scheduled, withdrawn and asked for on each platform. `windows/src-tauri/gen/android/app/src/test/java/dev/marcdown/nightglass/RemindersTest.kt` covers when an Android reminder is due, that it is told once and what a new list keeps. On an Android 16 emulator a reminder came with the app closed since a restart, opened the app when tapped and stayed quiet with the app in view. A cancelled one did not come. A permission refused and then allowed in Settings took effect on return. On an iPhone simulator reminders came with the app in the background and closed, opened it when tapped, and a cancelled one did not come.

**Evidence** The iPhone simulator pass of 2026-12-27 on 16da250, and the sources of `tauri-plugin-notification` 2.8.0.

**Revisit** When the plugin handles both cases, or if viewers find reminders on Android too early.
