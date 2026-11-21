I want a simple android app to track my habits in the fashion of Elastic habits.

# Business Logic

## Habit definition

1. I want one screen to define habits
   - title
   - why: I do it
   - what: I will do
   - if not: what happens if do not do it
   - cadence [daily, weekly, monthly]
   - optional: tracked (name + unit + optional target)
   - how: to do it
2. In the "how" section each habit needs to have at least one mini version (but can have more than one), one plus version (but can have more) and one elite version, some of these can use the tracked value (track: weight) and the optional target value (e.g. sleep > 8h)

## Habit tracking

1. I want a screen per cadence with a 15 time-frame view rolling window 7 time-frames past, 7 (time-frames) future - one column per time-frame, one row per habit, and an overall "showed up"
2. Habits should be tracked according to the cadence, one row per habit with a streak indicator, which resets on 2 consecutive time-frames missed - a mini habit done is tracked as a triangle (open), a plus habit upgrades the icon to a filled triangle, an elite habit done that time-frame upgrades to a filled diamond shape - a missed time-frame is a red X - habits can be backfilled for the current rolling window only, and the steak counter updates accordingly

## Overview

1. I want the ability to export the data as json with the following schema:

   ```ts
   { habit: {title: string, target: {name: string, value: number, unit: string},
     tracked: {date: string, level: "mini"| "plus"|"elite"|null (missed)}
   }}
   ```

   With date format `"[YYYY]-[MM]-[DD]"` for days, `"W[ww]"` for weeks, `"[YYYY]-[MM]"` for months

2. I want a screen with a line chart one line per habit indicating my progress (missed time-frames are indicated as breaks in the graph, (mini = 5, plus = 8, elite = 13)
3. for each habit tracking values I want a line chart

# Implementation details

- data stored in a local DB on the device
- implement everything using TDD
- use rust/dioxus with android platform
- use github:epsilonhalbe/skeletor as a template project
- create a new private repo, need to come up with a good name
