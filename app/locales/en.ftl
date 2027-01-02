# English: the default, and the fallback for a key another language lacks.
# Keys are English and grouped by screen. Every language has the same keys
# and the same variables (the tests check). Numbers arrive pre-formatted;
# $count is a number, for plural forms.

## Navigation

nav-habits = Habits
nav-overview = Overview

## Core words

cadence-daily = Daily
cadence-weekly = Weekly
cadence-monthly = Monthly
level-mini = Mini
level-plus = Plus
level-elite = Elite
range-30-days = 30 days
range-90-days = 90 days
range-all = All

## Dates. $day and $year are numbers, $month and $weekday come from the
## name tables in app/src/labels.rs, $week is an ISO week number.

# "16 Nov": the strip, the chart axis, a target's start.
date-day-month = { $day } { $month }
# "Mon 16 Nov"
date-weekday-day = { $weekday } { $date }
# "W47": a week where space is short.
date-week-short = W{ $week }
# "Week 47, from Mon 16 Nov"
date-week-from = Week { $week }, from { $date }
# "November 2026"
date-month-year = { $month } { $year }
# "Nov 2026"
date-month-year-short = { $month } { $year }

## Symbols, as a screen reader says them

marker-mini = mini
marker-plus = plus
marker-elite = elite
marker-missed = missed
marker-pending = pending
marker-future = future
marker-gap = gap

## Habits screen

habits-empty = No { $cadence ->
        [daily] daily
        [weekly] weekly
       *[monthly] monthly
    } habits yet. Tap + to create one.
habits-ended = Ended habits ({ $count })
habits-create = Create habit
habits-reactivate = Reactivate
habits-reactivate-label = Reactivate { $title }
habits-edit = Edit
habits-edit-label = Edit habit
status-achieved = Achieved
status-abandoned = Abandoned

## Streak badge

streak-at-risk = { $count } at risk
streak-label = Streak { $count }
streak-label-at-risk = Streak { $count } at risk
streak-label-broken = Streak broken

## Ending a habit

end-achieved = Achieved
end-abandon = Abandon
end-achieved-question = Mark { $title } achieved?
end-abandon-question = Abandon { $title }?
end-consequence = Today no longer accepts check-ins. You can reactivate it later from Ended habits.
end-cancel = Cancel

## Check-in panel

check-in-close = Close
check-in-clear = Clear check-in
check-in-less = Less
check-in-more = More
check-in-done = Done
check-in-enter-value = Enter your { $tracker } to check in.
check-in-not-a-number = Enter a number, such as { $example }.
check-in-target = Target { $target } { $since }
version-log-value = Log { $tracker }
version-tracker-badge = tracker
target-hit = target hit
target-not-hit = not hit
target-since = since { $start }

## Wizard

wizard-new-title = New habit
wizard-edit-title = Edit habit
wizard-step-basics = Basics
wizard-step-cadence = Cadence
wizard-step-versions = Versions
wizard-title = Title
wizard-why = Why: what is this habit for?
wizard-what = What: what will you do?
wizard-if-not = If not: the worst thing that could happen if you don't do this habit
wizard-cadence-fixed = The cadence is chosen once, when the habit is created.
wizard-track-value = Track a value (weight, pages, ...)
wizard-tracker-name = Name, e.g. Weight
wizard-tracker-unit = Unit, e.g. kg
wizard-tracker-name-placeholder = <tracker name>
wizard-unit-locked = The unit is locked because values are recorded. Clear those check-ins to change it. The name stays editable.
wizard-log-value-hint = Logging the value counts as a mini. It follows the tracker name and goes when the tracker does.
wizard-version-placeholder = { $level ->
        [mini] Mini
        [plus] Plus
       *[elite] Elite
    } version
wizard-add-version = Add { $level ->
        [mini] Mini
        [plus] Plus
       *[elite] Elite
    } version
wizard-delete = Delete
wizard-cancel = Cancel
wizard-back = Back
wizard-next = Next
wizard-save = Save

## Targets in the wizard

target-set = Set a target
target-set-new = Set a new target…
target-at-least = ≥ at least
target-at-most = ≤ at most
target-value = Target value
target-current = Target:
target-undo = Undo
target-remove = Remove
target-locked-hint = This target started in an earlier period, so it can't be removed. Set a new one to change it from now on.
target-new-hint = Starts this period and never changes earlier ones. Replaces the current target if that started this period.
target-history = History ({ $count })
target-locked-badge = locked

## Overview

progress-empty = No active habits yet.
progress-missed = { $count } missed
progress-lane = { $lane } lane
progress-point = { $title } { $lane } on day { $day }
value-chart-target = target { $target }
value-chart-empty = No values in this range.
value-chart-point = { $value } on day { $day }
value-chart-missed = missed on day { $day }
readout-archived-version = { $version } (archived version)
readout-target = target { $target }
readout-hit = hit
readout-not-hit = not hit
export-button = Export JSON
export-shared = Shared { $bytes } bytes of JSON. It starts:
export-saved = The export is too big for the share sheet, so it was saved as { $name } in your Downloads folder ({ $bytes } bytes). It starts:
export-failed = Export failed: { $detail }
export-share-title = Gummiband export
import-button = Import JSON
import-done = Habits restored: { $count }
import-not-empty = Import only works in an empty app, so nothing was changed. Use it on a fresh install.
import-refused = This file can't be imported, so nothing was changed. Problems:
    { $detail }
import-too-large = The file is too large to import ({ $size } KB, limit { $limit } KB). Nothing was changed.
import-unreadable = The file could not be read. Nothing was changed.

## Licenses, in the Overview footer. The license texts stay in English.

licenses-link = Licenses
licenses-own = Gummiband is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License, version 3 or (at your option) any later version. It comes with no warranty. The source code is at { $url }.
licenses-intro = Gummiband contains this third-party software. Below are the upstream license texts.
licenses-other = Gummiband also contains open-source Rust crates under permissive licenses. Below, each license text is listed once, followed by the crates it applies to.
licenses-crates = Open-source crates

## Refusals from core. The English matches core's Display.

error-unknown-habit = That habit no longer exists.
error-check-in-future = You can't check in for the future.
error-check-in-gap = This habit wasn't active then.
error-check-in-ended = This habit has ended: reactivate it to check in.
error-check-in-outside-window = That day is too far back to change.
error-unknown-version = That version doesn't belong to this habit.
error-version-level-mismatch = That version belongs to another level.
error-version-archived = That version is archived.
error-no-tracker = This habit has no tracker to record a value in.
error-invalid-value = The value must be a number.
error-value-required = Enter the value: logging it is the check-in.
error-value-only-with-log-value = Only the log-value version records a value.
error-unit-locked = The unit can't change once a value is recorded.
error-tracker-has-values = A tracker with recorded values can't be removed.
error-no-target-to-remove = There is no target to remove.
error-target-locked = This target started in an earlier period and can't be removed; set a new one instead.
# $level is "mini", "plus" or "elite".
error-last-active-version = A { $level } version is needed: add another before deleting this one.
error-log-value-version-stays = This version logs the tracked value and stays while the habit has a tracker.
error-not-saved = That change couldn't be saved.
error-database = Database error: { $detail }

## Wizard form errors. $level is "mini", "plus" or "elite".

form-title-missing = A habit needs a title.
form-cadence-fixed = The cadence of an existing habit cannot be changed.
form-tracker-name-missing = A tracker needs a name.
form-tracker-unit-missing = A tracker needs a unit.
form-target-needs-tracker = A target needs a tracker.
form-target-needs-number = A target needs a number.
form-version-needs-text = A { $level } version needs text.
form-version-missing = Add at least one { $level } version.
