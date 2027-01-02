# Glossary

**Habit**: Something the user commits to repeating on a cadence. Has a title, a why, a what, an if-not, one or more versions and optionally a tracker.

**Cadence**: How often a habit recurs: daily, weekly or monthly. Fixed once the habit is created.

**Period**: One occurrence of a cadence: a day, an ISO week (Monday start) or a calendar month.

**Rolling window**: The 15 periods shown for a cadence: 7 past, the current one, 7 future.

**Version**: A concrete way of doing a habit, belonging to exactly one level. A habit has at least one version per level. A version can be archived, after which it stays in history and can no longer be chosen. The last active version of a level cannot be archived.

**Log-value version**: The mini version "Log <tracker name>" that a habit has while it has a tracker, listed first among its versions. Its text follows the tracker name; it cannot be edited or archived while the tracker exists, and removing the tracker archives it. On its own it fills the mini level. A check-in that includes it always has a value, and it is the only version the app records a value with; it can be ticked together with the user's own minis.

**Level**: How far the user went in a period: mini, plus or elite. Each has a progress weight (5, 8, 13).

**Mini / Plus / Elite**: The three levels, from the smallest acceptable effort to the most ambitious.

**Check-in**: The record of one habit in one period: the level reached, one or more versions of that level that were done (one mini or thirty both count as a mini) and, if the habit has a tracker, the tracked value (required with the log-value version and recorded only with it). Logging again in the same period replaces it.

**Done**: A period with a check-in. **Missed**: a past, active period without one. **Pending**: the current period with no check-in yet.

**Tracker**: An optional measurement attached to a habit: a name, a unit and optionally targets. A tracked habit has a log-value version. Once a value is recorded, the unit is locked and the tracker cannot be removed.

**Target**: The value a tracker is compared against, with a direction: at least or at most, e.g. sleep at least 8 hours. Targets can change over time, e.g. first 100 kg, then 90, finally 80: each target applies from a given period until the next one starts, and a value is judged against the target in effect for its period. A new target never applies to earlier periods, at most one starts in any period, and only the latest one can be changed or removed (removed only in the period it starts in). A target marks whether a value hit it and never decides the level.

**Streak**: The number of done periods since the last reset. A single missed period is tolerated; two consecutive missed periods reset it to zero. Inactive gaps are skipped, so misses either side of a gap count as consecutive.

**At risk**: A streak that has absorbed one tolerated miss, so one more miss resets it. It clears at the next done period.

**Broken**: A streak that two consecutive misses reset while it was running. It stays broken through further misses and clears at the next done period. A habit that never had a done period has no streak to break.

**Active / Achieved / Abandoned**: The status of a habit. Achieved and abandoned habits leave the tracking view but stay in history and export. Both can be reactivated. A change of status takes effect immediately, from the current period on: an ended habit takes no check-ins in the current period, and a reactivated one takes them again at once. A habit is never deleted.

**Inactive gap**: A period during which a habit was not active: before the period it was created in, or from the period it was achieved or abandoned in up to, not including, the period it was reactivated in. It counts as neither done nor missed.

**Backfill**: Setting, changing or clearing a check-in for a past period inside the rolling window.

## In the translated UI

The terms above are the code's and the docs' language. The German and Brazilian Portuguese UI
(`app/locales/`) uses these words for them:

| Term | German | Brazilian Portuguese |
|---|---|---|
| Habit | Gewohnheit | hábito |
| Cadence | Rhythmus | frequência |
| Daily / Weekly / Monthly | täglich / wöchentlich / monatlich | diário / semanal / mensal |
| Version | Version | versão |
| Log-value version | „<Name> eintragen“ | "Registrar <nome>" |
| Level; Mini / Plus / Elite | Stufe; Mini / Plus / Elite | nível; Mini / Plus / Elite |
| Check-in (to check in) | Eintrag (abhaken) | registro (marcar) |
| Tracker | Wert | valor |
| Target | Ziel | meta |
| Streak | Serie | sequência |
| At risk / Broken | in Gefahr / gerissen | em risco / quebrada |
| Missed | verpasst | perdido |
| Achieved / Abandoned | erreicht / aufgegeben | alcançado / abandonado |
| Ended habits | Beendete Gewohnheiten | Hábitos encerrados |
| Period | Zeitraum | período |
