# gummiband v1: product requirements

A private Android habit tracker in the fashion of *Elastic Habits*. Every habit has a mini, a plus and an elite version, so a bad day still counts as showing up.

This PRD consolidates the decisions made on the wayfinder map [gummiband v1: build-ready spec](https://github.com/epsilonhalbe/gummiband/issues/1) and the build that followed, and describes v1 as it is on `main`. It stands on its own, but the closed tickets listed in the [decision index](#decision-index) stay the authority for detail: **if this document and a closed ticket disagree, the ticket wins and this document is fixed.** Vocabulary is defined in [`GLOSSARY.md`](../GLOSSARY.md); the original idea is [`doc/idea.md`](idea.md).

## 1. Overview

**Who and what.** One user, one device. A small Android app to define habits, check in against them per day, week or month, see streaks, and look at progress charts. All data stays on the device in a local database; the only way data leaves is a JSON export.

**Platform.** Android only, written in Rust with Dioxus. Built test-first. Started from the files of `epsilonhalbe/skeletor` in the private repo `epsilonhalbe/gummiband`.

**State of this document.** v1 is built: the 13 slices, the spikes in [section 9](#9-build-spikes-and-risks) and the follow-ups in [#61](https://github.com/epsilonhalbe/gummiband/issues/61). Where the build changed a decision, this document says so. Work still open is tracked in tickets: device QA ([#53](https://github.com/epsilonhalbe/gummiband/issues/53)), test hardening ([#54](https://github.com/epsilonhalbe/gummiband/issues/54)), an AAB and other ABIs ([#58](https://github.com/epsilonhalbe/gummiband/issues/58)), and a fasting timer ([#73](https://github.com/epsilonhalbe/gummiband/issues/73)). The database is encrypted at rest since [#79](https://github.com/epsilonhalbe/gummiband/issues/79) (section 6, Storage).

### Goals
- Define habits with a why, a what, an if-not, a cadence, at least one version per level, and an optional tracked value with targets.
- Check in quickly, one tap per period, and backfill inside a rolling window.
- Show streaks that tolerate a single miss.
- Show progress per habit, missed periods included, and tracked values over time against their targets.
- Export everything as JSON.

### Non-goals (out of scope for this effort)
- Reminders and notifications.
- Merging an import into existing data (import fills an empty app only, section 5).
- Sync, multi-device or cloud.
- A home-screen widget.
- Zoom or pan on charts, and automated UI tests.
- Publishing to the Play Store (releases are signed APKs on GitHub, see section 6).

## 2. User stories

**Habit definition**
- As a user I create a habit with a title, a why, a what and an if-not.
- I choose a cadence of daily, weekly or monthly once; it cannot change later.
- I define at least one mini, one plus and one elite version, and can add more of each.
- I optionally attach a tracked value with a name and unit, and give it a target such as "at least 8 h".
- I can change a target over time, e.g. 100 kg, then 90, then 80 kg, without rewriting history.
- I can delete a version that no longer fits; my history still shows it.
- I can mark a habit achieved or abandon it, and reactivate it later.

**Tracking**
- I see my habits for one cadence at a time, each with the 15 periods around today.
- I tap a period to record the level I reached, which version I did, and the value if the habit tracks one.
- I can fix or clear a past period inside the window, but not periods before the habit existed or in the future.
- I see my streak per habit, a warning when one more miss would reset it, and that it broke when two misses in a row did.

**Overview**
- I see a progress chart for each active habit, with every missed period visible.
- I see a line chart of each tracked value against its target.
- I can look at 30 days, 90 days or all of my history, and tap any point for its details.

**Export**
- I export all my data, including ended habits and deleted versions, as JSON through the Android share sheet.

## 3. Domain model and rules

### Terms
The glossary is the source. In short: a **habit** has a **cadence**, **versions** (each in one of three **levels**: mini, plus, elite), and an optional **tracker** with **targets**. A **check-in** records the level, one or more versions of that level and the value for one habit in one **period**.

### Periods
- **Daily** periods are calendar days (`YYYY-MM-DD`), **weekly** periods are ISO weeks starting on Monday, keyed with the ISO week-year (`YYYY-Www`, so 2026-12-31 is `2026-W53`), **monthly** periods are calendar months (`YYYY-MM`).
- "Today" is the device's local calendar date at the moment of the check-in. The app stores period keys, never timestamps. There is no custom day start.
- The **rolling window** is 7 past periods, the current one and 7 future periods.

### Period states
| State | Meaning |
|---|---|
| **Done** | The period has a check-in. |
| **Missed** | A past, active period without a check-in. |
| **Pending** | The current period without a check-in. It is neither done nor missed. |
| **Future** | Later than the current period. Visible but read-only. |
| **Gap** | The habit was not active: before the period it was created in, or after it was achieved or abandoned until reactivated. Neither done nor missed. |

### Check-ins
- One check-in per habit per period. Logging again replaces it; clearing it turns the period back into missed (or pending, if current).
- A check-in has a level and **one or more versions of that level** (#97; the level alone decides what counts, so one mini or thirty are both a mini, and streaks, the Overview and the charts do not change). A selection never mixes levels, a repeated version counts once, and versions are stored in the order of the habit's. If the habit has a tracker it may also have a value. **A value can only be recorded as part of a check-in.** A check-in that includes the **log-value version** must have a value (see Tracker and targets). A value is recorded **only** with the log-value version (ticket [#71](https://github.com/epsilonhalbe/gummiband/issues/71)): the facade refuses a value without the log-value version among the versions (`ValueOnlyWithLogValue`), the value field lives in the log-value row of the check-in, and unticking the log-value version drops the value. The log-value version may be ticked together with the user's own minis.
- New check-ins and backfill can pick only active versions; a stored check-in keeps an archived version it already has.
- **Backfill** (set, change or clear) works on any done, missed or pending period inside the window. Future periods and gaps are rejected.

### Streaks
- The streak is the number of done periods since the last reset, over the habit's whole active history (not only the visible window).
- A single missed period is tolerated; **two consecutive missed periods reset the streak to zero**.
- Gaps are skipped, so a miss before a pause and a miss after reactivation count as consecutive.
- A pending current period does not count either way.
- After one tolerated miss the streak is **at risk** until the next done period.
- When two consecutive misses reset a running streak (one with at least one done period) the streak is **broken** until the next done period; further misses and gaps keep it broken. A habit that has missed every period since it started never had a streak and is not broken.

### Habit lifecycle
- A habit starts in the period it is created in. Earlier periods are gaps and cannot be backfilled.
- The status is active, achieved or abandoned. Achieved and abandoned habits leave the tracking view and the overview but stay in history and in the export. Both can be reactivated.
- A status change takes effect **immediately**, from the current period on (PR [#46](https://github.com/epsilonhalbe/gummiband/pull/46)). Once a habit is achieved or abandoned, the current period no longer accepts check-ins (nor clears): the facade refuses with a distinct `Ended` error and the card is hidden. The period the habit was ended in, and every one after it, is a gap, and the streak skips gaps. A check-in already stored for the ending period is kept in storage and the export but no longer counts. (Superseded the earlier rule "takes effect next period; the current period still accepts check-ins", ticket #6.)
- **Reactivation** also takes effect immediately: the habit is checkable in the current period, and the periods between the end and the reactivation stay gaps. Ending and reactivating within the same period cancel out and leave no gap. In the status history `{status, from}`, `from` is the first period the status applies to.
- **There is no hard delete in v1.**
- The cadence is locked after creation. Once any value has been recorded, the tracker's unit is locked (`UnitLocked`) and the tracker cannot be removed (`HasValues`); clearing those check-ins unlocks both. Title, why, what, if-not, the tracker's name, versions and targets stay editable within the rules below.

### Versions
- Every level needs at least one active version, always. For a tracked habit the log-value version alone fills the mini level.
- "Delete" in the UI **archives** a version. Past check-ins keep pointing at it, and history shows it greyed out. It can no longer be chosen. **Archiving the last active version of a level is blocked.**
- A version keeps its identity when its text is edited, and history shows the current text. A real change means archiving the version and adding a new one.
- Version text is free text; it may mention the tracked value ("sleep ≥ 8 h") but nothing is parsed from it.
- The **log-value version** is the one exception to free versions (ticket [#65](https://github.com/epsilonhalbe/gummiband/issues/65)); see Tracker and targets.

### Tracker and targets
- A tracker has a name, a unit and optionally **targets**.
- **Log-value version.** While a habit has a tracker, its mini level always contains the version "Log <tracker name>" (e.g. "Log Weight"), so the smallest way of showing up is recording the measurement. It is a real version row with a marker (`logValue` in the export), not derived at read time, so check-ins and the export point at it like any other version.
  - It is added when a habit is created with a tracker or a tracker is added later, and is **listed first** among the versions. Removing the tracker (allowed only while it has no values) archives it; adding a tracker again restores the same version (same id) with the new name.
  - It is **protected**: its text follows the tracker name, and it cannot be edited or archived while the tracker exists. The user's other mini versions stay free, so the last of them may be archived while the log-value version remains; removing the tracker then needs another active mini.
  - Picking it in a check-in **requires a value**: the value stepper is the check-in.
- Targets form a **ladder of dated steps**, each with a direction (`atLeast` or `atMost`), a value and the first period it applies from. A value is judged against the target **in effect for its period**; before the first step no target applies and there is no hit marker.
- A target marks whether a value hit it; **it never decides the level.**
- A new target starts in the **current period** and never applies to earlier ones, so past hit markers never change. At most one step starts in any period: setting a new target when the latest step already starts this period replaces it.
- A value already logged this period is judged against the new target.
- **Only the latest step can be changed or removed.** Earlier steps are locked once a later one exists. Removing the last step leaves the tracker without a target. **The latest step can be removed only while it starts in the current period** (PR [#46](https://github.com/epsilonhalbe/gummiband/pull/46)): removing an older one would change how past values are judged, so past hit markers never change. The facade refuses it with `StepLocked`; the wizard hides Remove for an older step and says why.
- Direction is per step (e.g. "at least 85 kg" while bulking, then "at most 80 kg" while cutting).
- A habit created with a target gets its first step in its creation period; a tracker may also gain its first target later.

## 4. Screens and behaviour

The app has two screens behind a bottom navigation: **Habits** and **Overview**. The look was settled with HTML prototypes (`prototype/ux`, `prototype/charts` and `prototype/habit-card-redesign` branches); the behaviour below is what the app does, the prototype markup and styling are not production code.

**Palette.** One hue, cerulean (50 `#e8f4f9`, 100 `#d0e8f2`, 200 `#a3cfe3`, 400 `#4a9cc0`, 600 `#1f6f94`, 700 `#185873`, 900 `#0c2e3d`), as a custom daisyUI theme with primary at cerulean 600, ink `#13222a` on a `#f5f9fb` ground. Wherever a level is drawn it is shaded the same way: mini cerulean 400, plus 600, elite 900. **Missed is the one deliberate exception**, an off-palette red-orange `#e0592a` so it sticks out: the strip ✕ and its tinted box, the chart's missed lane, the value chart's baseline crosses and the "N missed" count. The ✓ and ✕ action icons are inline SVG like the cell symbols.

### 4.1 Habits screen
- **Tabs** switch between daily, weekly and monthly. A floating **+** creates a habit.
- One **card per active habit** of the selected cadence: title, streak badge and an Edit button. Habits are rows.
- **The card shows the streak's health.** At risk: the card is amber (`#ffe6a8`, border `#efc66b`) and the badge reads "🔥 N at risk" in amber. Broken: the card is red-orange (`#f9d3c3`, border `#f0b49c`) and the badge is a solid `#e0592a` "🔥 0" in white. Otherwise the card is white with a cerulean badge. The strip and the check-in panel are white boxes on the card whose border takes the tint, so their content stays readable.
- **Achieved and Abandon** sit in a quiet row at the foot of each card: white buttons, "✓ Achieved" and "✕ Abandon" (only that ✕ in `#e0592a`). Each opens a centred modal over a dimmed page, "Mark <title> achieved?" or "Abandon <title>?", saying "Today no longer accepts check-ins. You can reactivate it later from Ended habits.", with Cancel and a filled Achieved (primary) or Abandon (`#e0592a`). The backdrop, Esc and Android Back cancel.
- Each card has a **horizontally scrollable strip of the 15 periods**, centred on the current one, with the period's day letter and number (or week or month label) above each cell.
- **Cell symbols:** △ mini, ▲ plus, ◆ elite, ✕ missed, ○ pending, · future, – gap. They are drawn as inline SVG from one shape table (`app/src/marker.rs`), not as font glyphs (#47), so the strip, the check-in chips and the Overview charts show the same shape at the same size and baseline; each carries its name (mini, plus, elite, missed, pending, future, gap) as accessible label.
- **Ended habits** (achieved or abandoned) sit in a collapsible "Ended habits" list per cadence with a Reactivate action, kept out of the tracking view.
- There is **no overall "showed up" row**; the per-habit strips make it redundant.

**Check-in (tap a cell).** The check-in expands inline under the card and **saves on every tap**:
1. Level chips in one row: mini, plus, elite, each with its symbol, and a narrow fourth cell, a ✕ that clears the check-in (disabled while no level is picked). **The chips toggle:** tapping the saved level again clears the check-in, like the ✕; tapping a level that is only open (such as the log-value version waiting for its value) closes it.
2. The picked level's versions as one bordered list, one row each (active versions; an archived version stays visible, disabled, only if it is already selected). Rows are a multi-select (#97): tapping a row ticks or unticks it and saves straight away, and the ticked rows are cerulean 50 with a ✓. Unticking the last ticked row clears the check-in, like the ✕, and leaves the level open. For a tracked habit the mini list starts with "Log <tracker name>", tagged "tracker". Ticking it without a value saves nothing yet (the other ticked rows are saved without it): it is ticked and its row shows the value stepper and "Enter your <tracker name> to check in.", and the first value saves the check-in. Tapping a level chip only opens the level, with **no version ticked**: nothing is saved until the user ticks a version, and tapping an open chip with nothing saved closes it again.
3. The value stepper (− and + in steps of 0.5, plus a text field with the unit that takes a decimal point or comma, "82,6"; − and + are disabled while the field is empty, so a tap never records a made-up value; an emptied or unreadable field keeps the stored value and says why) lives **only inside the log-value row**, while it is picked. Below the list, a tracked habit shows the **target in effect for the period being edited** and a "target hit" marker. Backfilling an old week shows the old target.
4. Done, once a level is picked. With none picked, tapping the day again closes the panel.

**While the panel is open the card holds still.** Its tint, its badge and the strip's day boxes keep the state from when the panel opened, and catch up when it closes (Done, or tapping the day again), so the card does not flicker through each pick. A clear is the exception: the strip, the badge and the tint go straight back to the unchecked state (amber, say). The streak rule itself does not change.

Tapping a future period or a gap rejects with a short message. Backfill is the same flow on any past period in the window.

### 4.2 Habit form (3-step wizard)
1. **Basics:** title, why, what, if not.
2. **Cadence and tracker:** cadence (locked on existing habits), an optional tracker with name, unit (locked once values exist) and targets.
3. **Versions:** mini, plus and elite lists with add and Delete (which archives). While the tracker is switched on, the mini list starts with a read-only "Log <tracker name>" row (following the name typed in step 2, no Delete), which on its own satisfies the mini level. Marking a habit achieved or abandoning it is no longer here but on the habit card (section 4.1).

**Targets in step 2.** A new tracker offers a first target (direction and value). For a tracker that already has targets the step shows the target in effect (e.g. "≤ 80 kg since W40"), a **Set a new target…** button that opens direction and value fields, a **Remove** for the latest step only, and a **History (n)** row that expands the earlier steps read-only, marked locked.

**Validation on save.** Title is required; every level needs at least one active version (for mini, the log-value version counts while there is a tracker) and every active version needs text; a tracker needs a name and a unit; a target needs a number. A failed save **jumps to the earliest step that has an error** and lists all errors at the top.

### 4.3 Overview screen
- A **floating header** stays pinned while scrolling: the 30 days (default) / 90 days / All chips, a single shared **date axis**, and the **tap readout**. The date axis is the only place dates appear.
- Below it: **one card per active habit**, with a small gap between cards and no headline, then a **value chart** per tracked habit, then an **Export JSON** button. The footer shows the app version and a **Licenses** link that unfolds the third-party notices (#79).
- **Only active habits** are drawn. Ended habits and archived versions stay in history and export.

**Progress chart (per habit).** A **point plot with no connecting lines**:
- A done period is a marker at its level: △ mini (5), ▲ plus (8), ◆ elite (13). The y-axis labels are those symbols.
- **Points are coloured by level, not by habit**: the level shades on the dots and the y-axis symbols, the habit title in ink. (Superseded one Okabe-Ito colour per habit.)
- A **missed period is the red-orange ✕** in its own lane below mini, so missed days are always visible. The card header shows the streak and "N missed" for the visible range.
- Weekly and monthly points sit at the **start of their period** on the shared daily axis.

**Scale.** A fixed **10 px per day**: 30 days fits the screen, 90 days and All scroll horizontally. The y-axis stays pinned, every chart and the date axis scroll together, and the view opens on today.

**Tracked-value chart.** A **line chart** per tracked habit in cerulean 600, broken at missed periods (a red-orange ✕ on the baseline), with points drawn as plain cerulean 600 dots (the level is already on the progress chart above): filled when the value hit the target in effect for its period (or there is no target), hollow when it fell short. The target is drawn as a dashed cerulean 900 **stepped line** that follows the ladder. The **y-axis** is the tightest round range that holds every value and target in the visible range: ticks on a step of 1, 2 or 5 × 10ⁿ, 3 to 5 intervals and no padding (a weight series from 78 to 91 gets 75 to 95); a single level gets a band of 1% around it (#60).

**Readout.** Tapping a point or a ✕ shows its date, level, version, value and the target in effect. There is no zoom or pan.

### 4.4 Language

The UI speaks **English, German and Brazilian Portuguese** and follows the device language, read once at start: `de-*` gets German, any `pt-*` Brazilian Portuguese (the only Portuguese shipped), anything else English. English is also the fallback for a message a language lacks. There is no language setting in the app; changing Android's language applies at the next start.

- **Dates** follow the language: "16 Nov" / "16. Nov." / "16 de nov.", ISO weeks "W47" / "KW 47" / "Sem. 47" in the strip and "Week 47" / "KW 47" / "Semana 47" in headings, weekday letters M T W T F S S / M D M D F S S / S T Q Q S S D (Monday first).
- **Numbers**: German and Portuguese show values, targets and the value chart's axis with a decimal comma ("82,6 kg"); input accepts either separator in every language. No thousands grouping.
- **What the user typed stays as typed**: habit titles, versions, tracker names and units. The log-value version is the exception: its stored text is "Log <name>" (English, also in the export) and the app shows it from the tracker name ("Gewicht eintragen", "Registrar Peso").
- **The export is language-free**: the JSON keys, levels, statuses and numbers never change with the language. Only the share sheet's title is translated.
- The debug-only QA tools (#52) stay English.

## 5. Export

A single JSON document handed to the Android share sheet as plain text. It includes **every habit, achieved and abandoned ones too, with archived versions**.

- Top level: `{schemaVersion, exportedAt, appVersion, habits}`. `schemaVersion` is an integer starting at 1, bumped only for breaking changes (an added optional field does not bump it). `exportedAt` is the local date.
- Encoding: camelCase, optional fields **omitted** rather than null; `level: null` (a missed period) is the only null. Habits are ordered by creation, `tracked` entries ascending by period.
- Habit and version `id`s are random UUIDs (v4), the same ids the app uses everywhere; a check-in's `version` is the version's id (#62).
- `statusHistory` lists `{status, from}` where `from` is the first period the status applies to; the first entry marks the creation period.
- `tracked` has one entry per finished active period: done periods carry `level`, `version` (the version id) or, when the check-in has several versions, `versions` (a list of ids, in the order of the habit's versions; #97), and optionally `value`; missed periods are `level: null`. The current period appears only once done; gaps are left out. `level` always matches the version's level.
- `tracker.targets` are ascending by `from`, at most one step per `from`; a tracker without a target omits `targets`.
- `versions` list the log-value version first; it alone carries `"logValue": true` (omitted on every other version, so it is an optional field and `schemaVersion` stays 1). It stays in the export, archived, after its tracker is removed.

```json
{
  "schemaVersion": 1,
  "exportedAt": "2026-11-21",
  "appVersion": "0.1.0",
  "habits": [{
    "id": "3f2a0c1e-6d7b-4c58-9a2e-1b4f5d6c7e8f",
    "title": "Weigh in",
    "why": "Stay honest",
    "what": "Track my weight",
    "ifNot": "I drift",
    "cadence": "weekly",
    "tracker": {
      "name": "weight", "unit": "kg",
      "targets": [
        {"from": "2026-W22", "direction": "atMost", "value": 100},
        {"from": "2026-W31", "direction": "atMost", "value": 90},
        {"from": "2026-W40", "direction": "atMost", "value": 80}
      ]
    },
    "versions": [
      {"id": "5e0b7c3a-9d2f-4a61-b8e4-3c1d2f6a7b90", "level": "mini", "text": "Log weight", "archived": false, "logValue": true},
      {"id": "9c1e5a40-2b7d-4e1a-8f3c-7d6e5f4a3b21", "level": "mini", "text": "Step on the scale", "archived": false},
      {"id": "b7a4d2f0-1c3e-4a5b-9d8e-0f1a2b3c4d5e", "level": "plus", "text": "Log it", "archived": false},
      {"id": "c1d2e3f4-a5b6-4c7d-8e9f-0a1b2c3d4e5f", "level": "elite", "text": "Log it and adjust the plan", "archived": true}
    ],
    "statusHistory": [{"status": "active", "from": "2026-W20"}],
    "tracked": [
      {"period": "2026-W45", "level": "plus", "version": "b7a4d2f0-1c3e-4a5b-9d8e-0f1a2b3c4d5e"},
      {"period": "2026-W46", "level": null},
      {"period": "2026-W47", "level": "mini", "version": "5e0b7c3a-9d2f-4a61-b8e4-3c1d2f6a7b90", "value": 82.6}
    ]
  }]
}
```

### Import (#95)

**Overview > Import JSON** restores an export (`schemaVersion: 1`) into an **empty** app; with habits already there it refuses and changes nothing (merging is out of scope for v1). The file is chosen through the WebView's own file chooser (a file input; no JNI), and its text goes to `Habits::import`.

- **All or nothing.** `gummiband_core::parse_export` (pure, the counterpart of `export_json`) parses and validates; the adapter writes everything in one transaction (`Persistence::import`), keeping the ids from the file. The round trip export → import → export gives the same document; this is a contract test on both adapters and on `core/golden/weigh_in.json`.
- **What comes back:** habits (achieved and abandoned too), versions (archived ones, the `logValue` marker), target ladders, the status history and every `tracked` entry that has a `level`. `level: null` entries are derived misses and are not stored. The export leaves out a check-in stored for the period a habit was ended in (a gap, so it never counts), which is why a restore shows the same cards, streaks, overview and charts.
- **Refusals list every problem**, not just the first, one per line, each with its JSON path, what was found and what was expected (`habits[0].tracked[3].level: level is plus but the version is a mini version`). The lead-in is translated; the lines are English technical text, so they can be pasted back to an assistant that wrote the file. At most 20 lines are shown. The checks: valid JSON, `schemaVersion` 1, types and allowed words, UUID ids that are not repeated, periods in the habit's cadence spelled canonically, targets ascending with one step per `from`, a status history that starts active and goes strictly forward, texts (title, tracker name and unit, version text) that are not blank, target steps and tracked periods not before the habit's first period, tracked periods not repeated and not inside an achieved or abandoned stretch, a tracked `version` or `versions` (not both) that names the habit's versions, each once, each with the entry's `level`, a `value` only with the log-value version of a habit with a tracker (and always with it), a log-value version (mini, not archived) exactly when there is a tracker, and an active version at every level. Periods in the future are not checked (the parser has no clock). The emptiness check runs inside the write transaction.
- **Writing a file by hand or with an assistant.** `exportedAt` and `appVersion` are ignored; `why`, `what`, `ifNot`, `archived` and `tracked` may be left out (empty, `false`, none). Required: `schemaVersion`, per habit `id` (a UUID you make up), `title`, `cadence`, `versions` (each with `id`, `level`, `text`), and `statusHistory` (first entry `active`, `from` = the habit's first period). A tracker needs `name`, `unit` and a version with `"logValue": true` at level mini.
- **Size:** files over 5 MB are refused before parsing.

## 6. Architecture

### Workspace
A Cargo workspace with two crates:
- **`gummiband-core`** (folder `core/`, imported as `gummiband_core`): pure domain with no IO and no Dioxus. Periods, streaks, check-in and habit rules, target ladders, the export JSON and its import (parsing and validation), and the chart-point and gap-splitting logic. Uses `chrono` for dates. (The crate is not named `core`, which would shadow Rust's own.)
- **`gummiband`** (folder `app/`): the Dioxus UI, the sqlx adapter, and the Android glue (`db_path()`, the Keystore-wrapped database key and the JNI-based `Exporter`).

### Persistence seam
`gummiband-core` defines an async **`Persistence`** trait and ships an in-memory fake behind a `test-support` feature. `gummiband` holds the **sqlx** adapter. One shared **contract test suite** runs against both: the fake in `cargo test -p gummiband-core` and sqlx against `sqlite::memory:` in `cargo test -p gummiband`.

### The `Habits` facade
One deep module, `Habits<P: Persistence>`, is the only thing the UI calls. `today` is always passed in. It enforces every rule in section 3 (window limit, creation start, last-version guard, locked cadence and unit, target-ladder rules). Its operations:
- `save_habit` creates a habit; `update_habit` edits one, including the target ladder (`TargetChange::Keep`, `Set` or `Remove`, so there are no separate target operations); `archive_version` and `set_status`.
- `check_in`, `check_in_valued` (with a value) and `clear`.
- `window(cadence, today)` gives each active habit of a cadence its 15 cells and its streak (`HabitWindow.streak`), in one pass; `ended(cadence)` lists the ended habits; `history(today)` feeds the Overview; `export(today, app_version)` the JSON. `streak` and `unit_locked` answer for one habit.
- A refresh costs the same number of store calls whatever the number of habits: 3 for the Habits screen, 4 for the Overview (#50).

Refusals are enums (`CheckInError`, `ArchiveError`, `TrackerError`, `TargetError`, and `FormError`s for a failed save), so the UI can translate them.

### Storage
**sqlx with bundled SQLCipher** (the user chose sqlx over the researched `rusqlite` + `rusqlite_migration`; SQLCipher since #79). The database file `gummiband-enc.db` lives in the app-private files directory (`getFilesDir()`), reached through a small `db_path()` function so tests use `:memory:` or a temp directory. The schema is one migration, `app/migrations/0001_init.sql`: the build-time chain 0001-0008 was squashed before the first release, so there is nothing to upgrade (#64). `app/build.rs` reruns the build when a migration is added (#51). Habits and versions are addressed by a UUID column; the integer row ids stay inside `app/src/db.rs` for foreign keys and order (#62). `SqlitePersistence::load` reads any number of habits in 4 statements in one read transaction (#50).

**Encryption at rest (#79).** The engine is SQLCipher 4.20 (BSD 3-Clause, on SQLite 3.54.1) with OpenSSL's libcrypto built from source: `app/Cargo.toml` depends on sqlx's own `libsqlite3-sys` 0.40.0 with the feature `bundled-sqlcipher-vendored-openssl`, and Cargo's feature unification makes sqlx link it; no fork or patch. Research: `doc/research/79-db-encryption.md`.
- **Key:** 32 random bytes (`getrandom`), created on first start and used as a raw SQLCipher key (`PRAGMA key = "x'…'"`, no PBKDF2). It is stored only wrapped: AES-256-GCM under a non-exportable `AndroidKeyStore` key (alias `gummiband-db-wrap`, encrypt/decrypt, GCM, no padding, no user authentication), in `gummiband-enc.key` next to the database (`MAGIC | 12-byte nonce | ciphertext+tag`). JNI in `app/src/db_key/android.rs`, the file format and flow in `app/src/db_key.rs`.
- **Every connection is keyed:** `db::open` sets the `key` pragma, which sqlx sends first on each new pool connection, before migrations or any query. sqlx's statement logging is off, because it would log that pragma at debug level. `DbKey`'s `Debug` hides the bytes and it is zeroed on drop.
- **No silent new key:** if the database exists but its key file does not, or the Keystore key is gone, the app shows a database error instead of starting a new database over the old one.
- **Recovery:** losing the Keystore key (uninstall, factory reset, rarely an OS update) makes the database unreadable for good. The JSON export is the recovery path, restored with Import JSON (section 5).
- **No migration, fresh start (owner decision):** the encrypted build starts with an empty database under a new file name; SQLCipher cannot open v1.0.0's plain `gummiband.db` with a key anyway. That old file is never read, migrated or deleted; it stays on disk unencrypted until the app is uninstalled.
- **License notices:** the verbatim SQLCipher 4.20.0 (BSD 3-Clause) and OpenSSL 3.6.3 (Apache-2.0) texts are in `app/licenses/` and show under Overview > Licenses, below the version (`app/src/licenses.rs`; label translated, texts in English), and every other crate compiled into the Android build is listed in `app/licenses/third-party.txt` (#85), generated from `Cargo.lock` by cargo-about (`about.toml`, `about.hbs`; `mise run licenses:generate`), with each license text once followed by the crates it applies to, shown lazily under Overview > Licenses > Open-source crates. `mise run check` fails when the file is stale (it records the `Cargo.lock` hash) and `cargo deny check licenses` (`deny.toml`: GPL-3-compatible allow-list, Android targets, `android` feature, no dev-dependencies; `sqlcipher-src` excepted for `blessing` and `WTFPL`) fails on any other license. The file is about 390 KB (38 KB gzipped).
- **Host and tests:** a fixed test key (`db_key::HOST_KEY`); the same SQLCipher build runs the contract suite, the export round-trip and file tests that check the file holds no plaintext and needs the key.
- **Debug and QA builds** use the same Keystore flow as release; the QA build has its own `gummiband-qa-enc.db` and `gummiband-qa-enc.key`.
- The rollback journal is encrypted with the same key; temp files stay in memory (`SQLITE_TEMP_STORE=3` on Android). The JSON export stays plaintext (out of scope).

**Spike #13 outcome: sqlx kept, no fallback needed.** sqlx 0.9.1 (`runtime-tokio`, `sqlite`, `migrate`, `macros`; `migrate!` needs `macros`) with bundled SQLite 3.54.1 builds with `dx` 0.7.10 and NDK r30 for `aarch64` and `x86_64` Android, and runs on the arm64 emulator: the migration applies and a row is written and read back. Async runtime: no runtime of our own; Dioxus' `use_resource`/`spawn` already runs inside the tokio runtime of dioxus-desktop, so sqlx `runtime-tokio` works from components (host tests use `#[tokio::test]`). `db_path()` uses `robius-directories` `ProjectDirs::data_dir()`, which on Android is `getFilesDir()` (`/data/user/0/<app id>/files`); the pure `db_path_in(dir)` is host-tested. See `app/src/db.rs`, evidence in `doc/evidence/13-emulator.png`.

### Platform and tooling
- **Dioxus and `dx` pinned to 0.7.10**, not the 0.8 alphas. The `android:*` tasks call the mise-installed `dx` by path, because an old `dx` in `~/.cargo/bin` can shadow it.
- **mise** provisions Rust with the Android targets (`aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android`, `x86_64-linux-android`), `dx` (`cargo:dioxus-cli`), JDK 17, Node, aube, sops and age. The SDK comes from the Android CLI (`mise run android:setup`), the NDK r30 from Homebrew; README.Agents.md has the steps. The SQLCipher build compiles OpenSSL from source, which needs `perl` and `make` on the build machine (#79). `minSdk` is 28, set as `[android] min_sdk` in `app/Dioxus.toml` (the CLI's defaults disagree, and `[application] android_min_sdk_version` is ignored).
- **CSS:** skeletor's Tailwind v4 and daisyUI v5, built by the npm (aube) pipeline (`mise run css:build`), not by `dx` (#12). The generated `app/assets/app.css` is not committed.
- **Android manifest:** the app ships its own `app/android/AndroidManifest.xml` (`[application] android_manifest`), because dx 0.7.10 cannot set `<application>` attributes. It differs from dx's template only in `allowBackup="false"`, the icon and the label. `scripts/check-manifest.sh` (`mise run android:manifest-check`, part of `mise run check`) renders the pinned dx's template and fails on any other difference, so a dx upgrade cannot drift silently (#56).
- **Name and icon:** the launcher label is `Gummiband`, a literal in the custom manifest; the adaptive icon `ic_gummiband` is drawn in `app/android/icon/*.svg`, rendered into `app/android/res/` (`mise run android:icons`) and copied into dx's generated project before every build, because dx always writes its own `ic_launcher` (#57).
- **Back button:** Back on the root screen moves the app to the background instead of finishing the activity, which aborted the process (`app/src/back.rs`, #48). With a confirm open, Back cancels it.
- **Release:** `mise run release:build` builds the signed APK (section 9); `mise run release:publish` tags `vX.Y.Z` and creates a GitHub release with it, run locally so the signing secrets stay in sops. The version is `version` in `[workspace.package]` of the root `Cargo.toml`; `versionCode` is `MAJOR*10000 + MINOR*100 + PATCH`, patched into dx's Gradle file because dx hard-codes 1 (#75). arm64 APK only, no AAB ([#58](https://github.com/epsilonhalbe/gummiband/issues/58)).
- **Charts:** hand-rolled SVG in `rsx!`. A pure, unit-tested function splits a habit's points into runs of consecutive periods; with the point-plot progress chart it serves only the value-chart lines.
- **Export:** the share sheet through `manganis::android::with_activity` and the `jni` crate (no Kotlin), behind an **`Exporter`** trait with a JNI implementation on Android and a fake in tests, next to a host-testable `export_json` function. A JSON over 150 KB (`MAX_SHARE_BYTES`) goes to a file in Downloads instead, through `MediaStore.Downloads` (`Exporter::save_file`; Android 10+, framework only, no FileProvider); on Android 9 the export fails with a message (section 9, [#59](https://github.com/epsilonhalbe/gummiband/issues/59)).

### Translations (#70)
- **Messages** live in `app/locales/<tag>.ftl` ([Fluent](https://projectfluent.org)), one file per language, bundled with `include_str!`. Keys are English and grouped by screen; Fluent handles plurals ("1 perdido", "3 perdidos") and word order. Code names a message with `t!(lang, "key", name = value)` (`app/src/i18n.rs`), a small helper over `fluent-bundle`; a key picked at run time is written `k!("key")`.
- **Why not `dioxus-i18n`**: its 0.5 and 0.6 releases do support dioxus 0.7, but they keep the bundles in Signals, so every lookup needs a running Dioxus app. The helper takes the language as a plain argument instead, so dates, numbers and error texts are unit-tested on the host.
- **The language** is an enum `Lang`, read once in `App` from `Locale.getDefault().toLanguageTag()` over JNI (`app/src/i18n/android.rs`, the same `with_activity` route as the share sheet) and provided as a Dioxus context (`use_lang()`). The mapping from the device tag is pure and tested.
- **Core stays language-free.** Its refusals (`CheckInError`, `TrackerError`, `TargetError`, `ArchiveError`), form errors (`FormRule`, with the level from the field), cadences, levels and chart ranges are enums; `app/src/messages.rs` maps every variant to a key. Their English `Display` stays for logs and tests, and the English messages read the same. The one free-text refusal, `Error::Invalid`, cannot be reached from the screens and shows a general "not saved" message.
- **Dates and numbers**: month and weekday names are tables per language in `app/src/labels.rs` (not chrono's `unstable-locales`, which pulls in every CLDR locale); the word order is a pattern in the `.ftl` files. `Lang::number` sets the decimal separator; numbers reach Fluent pre-formatted as text, counts as numbers for the plural rules.
- **Adding a language**: copy `app/locales/en.ftl` to `app/locales/<tag>.ftl` and translate every message; add a `Lang` variant with its tag, `.ftl` file, decimal separator and device-tag mapping (`app/src/i18n.rs`); add its weekday letters, short weekdays and month names in `app/src/labels.rs`, with a test for its date patterns; exclude the file from `typos` in `.typos.toml`. The tests fail until every key and variable is there.

## 7. Testing

- **TDD through the facade**, using the in-memory fake `Persistence`.
- **Contract tests** run the same suite against the fake and against sqlx (on SQLCipher, with the fixed host key; #79).
- **`proptest`** for period and streak math, especially ISO week-year edges.
- Chart point and segment logic, and the value chart's y-scale, are pure and unit-tested.
- **Query cost:** `CountingPersistence` (`test_support::counting`) counts store calls; a scenario checks a refresh costs the same for 5 and 50 habits, on the fake and on sqlx (#50).
- **Translations:** a test checks that every language has the same keys with the same variables, that every key the code names exists and that every message is used; date and number formatting is tested per language. Tests outside the translation modules run in English.
- **No automated UI tests in v1**; components stay thin over the facade and are checked by hand on a device or emulator. A device QA pass over the paths so far only unit- or contract-tested is [#53](https://github.com/epsilonhalbe/gummiband/issues/53); mutation testing is [#54](https://github.com/epsilonhalbe/gummiband/issues/54).
- **QA build** (#52): the debug-only cargo feature `qa` adds a QA bar with a clock offset (in `today()`, the only place the app reads the clock, so every screen moves together) and a seed of about 18 months of sample data written through the facade. It uses its own encrypted `gummiband-qa-enc.db` (#79; `gummiband-qa.db` before). A `compile_error!` keeps it out of release builds, and `release:build` checks the signed APK for it. See README.Agents.md.
- `mise run check` runs the manifest check, `cargo fmt --check`, clippy with `-D warnings` (also with `qa`) and every test.

## 8. Defaults the build can rely on

- A new habit defaults its cadence to the selected tab.
- Value steppers move in steps of 0.5.
- The overview opens on 30 days; the strips and charts open centred or scrolled on today.
- Reactivation shows the periods between the end and the reactivation as gaps (–) in the strip. The prototype only flipped the status; this follows the glossary.

## 9. Build spikes and risks

Each item was verified early in the build. All are resolved; the table keeps the outcome, and what is left is tracked in the tickets named.

| Item | Outcome |
|---|---|
| `dx bundle` command, output path and signing config (`jks_file` etc.) | **Spike #15, verified with a throwaway key.** `dx bundle --android --release --package-types apk` ends with a debug APK unless `[android.signing]` (`jks_file`, `jks_password`, `key_alias`, `key_password`) is set; with it, dx writes the passwords in plain text into the generated `build.gradle.kts` and resolves `jks_file` relative to the target dir (broken under mbx symlinked targets). So we do not use it: `mise run release:build` runs dx for the Gradle project, `gradlew :app:assembleRelease` for the unsigned APK (`target/dx/gummiband/release/android/app/app/build/outputs/apk/release/`), then zipalign and `apksigner` with secrets from a sops+age `.secrets.yaml`. `apksigner verify` passes; the minified (R8) release APK installs and runs on the arm64 emulator (sqlite, share sheet; `doc/evidence/15-release-emulator.png`). The signed release with the real key is installed on the owner's phone. `release:build` also patches `versionCode` (#75) and refuses an APK with the QA tools (#52). arm64 only (dx default); AAB and other ABIs are [#58](https://github.com/epsilonhalbe/gummiband/issues/58). |
| `dx` 0.7.10 with NDK r30 | **Verified (#12)**, though the guide shows only r25: NDK r30 (Homebrew `android-ndk`) compiles, links and packages the app, which runs on an API 34 arm64 emulator. Tested on macOS arm64 only. |
| `getFilesDir()` from a `dx` app (JNI via `ndk-context`, then `robius-directories`) | **Verified (#13):** `robius-directories` returns `getFilesDir()` inside a `dx` app on the emulator; no hand-written JNI needed. |
| sqlx with bundled SQLite on `aarch64` and `x86_64` Android | **Verified (#13), sqlx kept.** Builds for both ABIs; runs on the arm64 emulator with tokio from dioxus. The `rusqlite` fallback was not needed. It runs on the owner's phone (arm64) with the release build; x86_64 is only compiled. |
| SQLCipher through sqlx on Android, and the Keystore over JNI | **Spike #79: verified, no fallback needed.** The `bundled-sqlcipher-vendored-openssl` feature builds SQLCipher 4.20 and OpenSSL 3.6 with `dx` 0.7.10 and NDK r30 for `aarch64` and `x86_64` (`android:build`, `qa:build`, `release:build`); the debug and QA builds run on the arm64 emulator, key created and wrapped on first start. A pulled copy of the database fails in `sqlite3` ("file is not a database") and `strings` finds no habit names. Signed release APK 13.67 → 16.19 MB (+2.5 MB). Debug build on the emulator: key, open and migration 6.7 → 17.8 ms (median; 41 ms on the first start), launch `TotalTime` 435 → 456 ms; release startup not measured on the device (the shared emulator holds a debug install with data). Details: `doc/research/79-db-encryption.md`. |
| Intent size limit for the text export | **Spike #14 (emulator, API 34): verified up to 100 KB; 500 KB fails.** The text is parceled about 3 bytes per character (a 500,000-char payload made a 1,500,824-byte parcel), so the 1 MB binder limit puts the ceiling near 330 KB (extrapolated, not measured; 340 KB was not run because the shared emulator was taken over by another spike). The failure is a clean `TransactionTooLargeException` surfaced as a JNI error, not a crash. The prototype data (76 KB for 1,334 entries) fits; roughly 5,000 entries would not. The text route stays. A JSON over **150 KB** (`MAX_SHARE_BYTES`, between the verified 100 KB and the extrapolated ceiling) skips the share sheet and is saved as `gummiband-export-<date>.json` in Downloads through `MediaStore.Downloads` ([#59](https://github.com/epsilonhalbe/gummiband/issues/59); a `FileProvider` needs androidx, which the dx build does not ship). The app says where the file is; any JNI error shows as "export failed". The ceiling of the text route is still not measured, and the file route is not yet tried on a device (#53). Screenshot: `doc/spike-14-share-sheet.png`. |
| `extern "Kotlin"` and `with_activity` in 0.7.10, and which thread may call `startActivity` | **Spike #14: both exist in 0.7.10** (`manganis::android::with_activity`, `manganis::ffi` with `extern "Kotlin"` in `manganis-macro` 0.7.10; only `with_activity` was exercised). It needs `manganis = "=0.7.10"` and `jni = "0.21"` as Android-only dependencies of `gummiband`. **Thread rule:** `with_activity` attaches the calling thread to the JVM, and `startActivity` is a binder call, so any thread that went through `with_activity` may call it; no hop to the UI thread is needed. Observed: the click handler ran on a WebView background thread (`RustWebViewClient.handleRequest`), not the main thread, and the share sheet opened. Always clear a pending Java exception after a failed JNI call. Not tested: an explicit `std::thread::spawn` worker (button exists in the spike). Also seen: pressing Back on the root activity aborted the process with a destroyed-mutex FORTIFY error (Rust threads outlive the activity). **Fixed (#48):** Back on the root screen now moves the task to the background (`app/src/back.rs`). |
| Tailwind and daisyUI build path | **Decided (#12): the npm (aube) pipeline**, versions pinned in `package.json` and `aube-lock.yaml`. dx's built-in Tailwind hides the CLI version and does not resolve the daisyUI plugin from `node_modules`. |
| skeletor fix-ups | **Done (#12, #15).** The README (now README.Agents.md) describes the tasks mise defines (`css:build`, `secrets:*` among them), mise installs the Android targets, and the pre-push hook's `cargo test` runs on the host. |
| Auto Backup | **Decided (#15): off.** The JSON export is the backup. `android:allowBackup="false"`, so the database file, its journal and (since #79) its wrapped key file are never half-restored; verified: the installed package has no `ALLOW_BACKUP` flag. dx 0.7.10's manifest template cannot set `<application>` attributes (`[android.raw] application_attrs` is in its schema but not rendered), so the app ships its own `app/android/AndroidManifest.xml` via `[application] android_manifest`. `mise run android:manifest-check` keeps it in step with dx's template on dx upgrades (#56). |
| Application id and app name | **Decided (#15):** application id `me.diceand.gummiband` (`[bundle] identifier`; `aapt2 dump badging` confirms). Display name **decided (#57): `Gummiband`**, set as a literal `android:label` in the custom manifest, because `[application] name` / `[bundle] name` do not change dx's derived `@string/app_name`; launcher icon `ic_gummiband` (section 6). Also: min SDK is `[android] min_sdk`; `[application] android_min_sdk_version` is ignored by dx 0.7.10 (the APK had minSdk 24 until fixed). |

## 10. Deviations from `doc/idea.md`

- **No overall "showed up" row** on the tracking screens.
- **Progress is a point plot, not a line chart**, with missed periods drawn as ✕. Tracked values stay line charts. Weekly and monthly habits sit on one shared daily axis.
- **Single progress chart per habit** instead of one chart with a line per habit.
- **Targets change over time** (a dated ladder) rather than being one value.
- **Habit end states** (achieved, abandoned, reactivatable) and **archived versions** that stay in history and export.
- **The export** is a versioned array with full habit definitions, UUID ids, status history and archived versions, in place of the idea doc's minimal shape; weeks use the ISO week-year (`YYYY-Www`) instead of `W[ww]`.
- **Cadence is locked** after creation, and the unit once values exist.
- The streak counts done periods (a tolerated miss adds nothing), where the idea doc only said it resets after two consecutive misses.

## Decision index

| Ticket | Decision |
|---|---|
| [#2 Dioxus on Android](https://github.com/epsilonhalbe/gummiband/issues/2) | Dioxus and `dx` 0.7.10; mise toolchain; Dioxus-free core crate. Research: branch `research/dioxus-android` (`d03389d`). |
| [#3 SQLite from Rust on Android](https://github.com/epsilonhalbe/gummiband/issues/3) | sqlx with bundled SQLite (the user's choice over the researched rusqlite); private files directory behind `db_path()`. Research: `research/sqlite-android` (`4a72d2d`). |
| [#4 Charting in Dioxus](https://github.com/epsilonhalbe/gummiband/issues/4) | Hand-rolled SVG with a pure gap-splitting function; uPlot as fallback. Research: `research/dioxus-charts` (`f15cea9`). |
| [#5 Exporting a file](https://github.com/epsilonhalbe/gummiband/issues/5) | Share sheet with plain-text JSON via JNI, behind an `Exporter` trait. Research: `research/android-file-export` (`7ff278e`). |
| [#6 Domain rules](https://github.com/epsilonhalbe/gummiband/issues/6) | Periods, gaps, streaks, lifecycle, versions, tracker rules. Its "single target" rule is superseded by #11. |
| [#7 Check-in and habit-definition UX](https://github.com/epsilonhalbe/gummiband/issues/7) | Variant B: cards with a strip, inline auto-saving check-in, 3-step wizard. Its "single target" statement is superseded by #10 and #11. Prototype: branch `prototype/ux` (`fb546b3`; three variants at `24e1e92`). |
| [#8 Export schema](https://github.com/epsilonhalbe/gummiband/issues/8) | The schema, with the amendment replacing `tracker.target` by `tracker.targets`. |
| [#9 Architecture](https://github.com/epsilonhalbe/gummiband/issues/9) | Two crates, `Persistence` trait with fake and sqlx adapters, `Habits` facade, proptest, keep Tailwind and daisyUI. |
| [#10 Chart look and interaction](https://github.com/epsilonhalbe/gummiband/issues/10) | Overview with a floating header, point plot with ✕ for missed, 10 px per day with scrolling, stepped target on value charts. Prototype: branch `prototype/charts` (`83a0dd3`; three variants at `dbf93a7`). |
| [#11 Habit form: setting a target over time](https://github.com/epsilonhalbe/gummiband/issues/11) | Dated target ladder, rules for creating, editing and showing steps. |
| [#12](https://github.com/epsilonhalbe/gummiband/issues/12), [#13](https://github.com/epsilonhalbe/gummiband/issues/13), [#14](https://github.com/epsilonhalbe/gummiband/issues/14), [#15](https://github.com/epsilonhalbe/gummiband/issues/15) Build spikes | Toolchain and NDK r30, sqlx on Android (SQLite; SQLCipher since #79), share sheet via JNI, release signing, app id and Auto Backup off; outcomes in section 9. |
| [PR #46 Review fixes](https://github.com/epsilonhalbe/gummiband/pull/46) | Ending and reactivating take effect immediately (amends #6, see its comment); the latest target step can be removed only in the period it starts in; the value field takes a decimal comma. |
| [#48 Back on the root activity](https://github.com/epsilonhalbe/gummiband/issues/48) | Back on the root screen moves the app to the background. |
| [#50 Query cost](https://github.com/epsilonhalbe/gummiband/issues/50) | Constant store calls per refresh; `HabitWindow.streak`; `load` in 4 statements. |
| [#52 QA build](https://github.com/epsilonhalbe/gummiband/issues/52) | Debug-only `qa` feature: clock offset, seed data, its own database file. |
| [#56 Manifest drift](https://github.com/epsilonhalbe/gummiband/issues/56) | `scripts/check-manifest.sh` diffs the custom manifest against the pinned dx's template, in `mise run check`. |
| [#57 App name and icon](https://github.com/epsilonhalbe/gummiband/issues/57) | Label `Gummiband`, launcher icon `ic_gummiband`. |
| [#60 Value chart y-scale](https://github.com/epsilonhalbe/gummiband/issues/60) | The tightest round axis with 3 to 5 intervals and no padding. Prototype: branch `prototype/60-y-scale`. |
| [#62 UUID ids](https://github.com/epsilonhalbe/gummiband/issues/62), [#64 squashed migrations](https://github.com/epsilonhalbe/gummiband/pull/64) | Habit and version ids are UUIDs everywhere; one initial schema (makes #49 obsolete). |
| [#65 Tracked habits: one mini version is always "log the value"](https://github.com/epsilonhalbe/gummiband/issues/65) | The protected log-value mini version: a real, marked version row (`version.log_value`, export `logValue`), listed first, required value in a check-in. |
| [#70 Translations](https://github.com/epsilonhalbe/gummiband/issues/70) | English, German and Brazilian Portuguese in Fluent files, a `t!` helper over `fluent-bundle`, the device language over JNI as a Dioxus context; core stays language-free; dates and numbers per language, the export unchanged. |
| [#71 Habit-card redesign](https://github.com/epsilonhalbe/gummiband/issues/71) | One cerulean hue with a red-orange missed; levels shaded alike everywhere; Overview coloured by level; cards tinted at risk and broken, held still while a check-in is open; toggling level chips, versions as one list with the value in the log-value row; Achieved and Abandon on the card with a modal confirm. Prototype: branch `prototype/habit-card-redesign` (`c53f5ff`). |
| [#75 GitHub releases](https://github.com/epsilonhalbe/gummiband/issues/75) | `mise run release:publish`, run locally; version from the workspace `Cargo.toml`, `versionCode = MAJOR*10000 + MINOR*100 + PATCH`, tags `vX.Y.Z`. |
| [#79 Encrypt the database at rest](https://github.com/epsilonhalbe/gummiband/issues/79) | SQLCipher (Community Edition, BSD 3-Clause) under sqlx via `libsqlite3-sys`'s `bundled-sqlcipher-vendored-openssl`; a random 256-bit raw key wrapped by a non-exportable AES-GCM Android Keystore key, no user authentication; same flow in debug and QA builds, a fixed key on the host; new file names `gummiband-enc.db` / `gummiband-qa-enc.db` and a fresh start (no migration; the old plain `gummiband.db` is left alone); the JSON export is the recovery path; SQLCipher and OpenSSL license texts under Overview > Licenses. Research: `doc/research/79-db-encryption.md`. |

The prototype and research branches are throwaway primary sources and are never merged.
