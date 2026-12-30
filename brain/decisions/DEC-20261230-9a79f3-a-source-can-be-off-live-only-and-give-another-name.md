# DEC-20261230-9a79f3 A source can be off, live only, and give another name

**Kind** Rule

**Status** active

**Who** The user asked for a source that can be disabled without deleting it, an optional live-TV-only list, a user agent per source for lists, guides, pictures and videos, a sign that one account is saved twice, and the time of the last refresh, on desktop, phone and TV. The agent chose where they are, what is kept and what counts as the same account.

**When** 2026-12-30

**What** A source that is off stays in the list of sources and in backups with its settings. Nothing is asked of it, what is on its way is dropped, and what it brought leaves the screens. Its kept list, guide, favorites and progress stay, so turning it on shows them again and asks only for what is out of date. A refusal it had still holds. Live TV only exists for Xtream, whose films and series are separate requests. A source's own user agent replaces `Nightglass` in everything asked of its server and its guide's, pictures of its server included, and in its videos. Headers of a channel, a provider or a Stalker portal still win. It is printable ASCII, 512 characters at most; anything else in a settings file is ignored, as a line break would add headers. Both options sit behind **More options**, in the forms of the three built-in kinds, and are kept in the source's configuration under keys no provider field uses. Changing them refreshes the source without dropping its cache; until a list with the new choice of films has come, the kept one counts as out of date. With every source off, the screens lead to Sources instead of offering to add one. Two sources are one account when they are of the same kind and have the same username and password, the same MAC address, or the same playlist address when it names no account. The app says so and leaves the choice to the viewer.

**Why** Several domains of one account ask the provider several times and share its bans, and deleting the spare ones loses what they held. A list without films is three requests instead of seven. A provider can ask for the name of a player it knows. Hiding the options keeps the usual form short.

**Where** `windows/src/lib/sourceOptions.ts` `windows/src/lib/SourceOptions.svelte` `windows/src/lib/store.svelte.ts#turnOff` `windows/src/lib/store.svelte.ts#turnOn` `windows/src/lib/store.svelte.ts#twin` `windows/src/lib/store.svelte.ts#updated` `windows/src/lib/sourceStatus.ts` `windows/src/lib/noSource.ts` `windows/src/lib/DesktopShell.svelte` `windows/src/lib/LiveView.svelte` `windows/src/lib/Plugins.svelte` `windows/src/phone/PhoneShell.svelte` `windows/src/phone/PhoneWatch.svelte` `windows/src/tv/TvLive.svelte` `windows/src/lib/settings.ts` `windows/src/lib/reminders.svelte.ts` `windows/src/lib/models.ts` `windows/src/lib/fr.ts` `windows/src/lib/SourcesView.svelte` `windows/src/lib/AddSource.svelte` `windows/src/lib/EditSource.svelte` `windows/src/phone/PhoneSources.svelte` `windows/src/phone/PhoneAddSource.svelte` `windows/src/tv/TvShell.svelte` `windows/core/src/models.rs#Source` `windows/core/src/http.rs#named` `windows/core/src/provider.rs#AGENT` `windows/core/src/provider.rs#agent` `windows/core/src/builtin.rs` `windows/core/src/xtream.rs#live_only` `windows/core/src/lib.rs` `windows/src-tauri/src/lib.rs#dress` `windows/src-tauri/src/lib.rs#source_rest` `windows/src-tauri/src/cache.rs#stop` `windows/src-tauri/src/cast.rs#resolve`

**Tests** `windows/src/lib/sourceControls.test.ts` `windows/core/src/builtin.rs#a_source_gives_the_name_it_was_told_to_and_can_leave_films_out` `windows/core/src/models.rs#a_source_turned_off_says_so_and_the_others_nothing` `windows/src-tauri/src/lib.rs#a_stream_keeps_its_own_name_before_the_one_its_source_gives` `windows/scripts/check-source-controls.py`

**Evidence** A friend's report of a ban with several old domains of one account saved, simulated servers, and the screens of the three interfaces in a browser with mocked providers. No provider was tried with another name.

**Revisit** If a plugin needs a name of its own from the viewer, or if a provider's playlist mixes films with channels and viewers want them left out too.
