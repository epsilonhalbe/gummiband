# Charting in Dioxus on Android (issue #4)

Question: hand-rolled SVG, a Rust crate, or a JS library in the webview? Needs: one progress chart with a line per habit (values 5/8/13, breaks for missed periods) on a daily x-axis, plus one line chart per tracked value. Researched 2026-11-21.

## Verdict

Hand-roll the SVG in Dioxus `rsx!`. The one Dioxus-native chart crate cannot do gaps or a date axis; the two JS options can, but add a bundle, JS interop and a harder test story to a Rust/TDD app. The chart is simple enough (polyline segments, a few ticks) that the geometry can be a pure, unit-tested function.

## Context facts

- Dioxus stable is 0.7 (docs at dioxuslabs.com/learn/0.7). Mobile guide: "Mobile apps are rendered with either the platform's WebView or experimentally with WGPU." (https://dioxuslabs.com/learn/0.7/guides/platforms/mobile). So inline SVG works, and a JS library is possible in the WebView.
- DioxusLabs/components (the official component set) shows no chart component in its README (https://github.com/DioxusLabs/components); the gallery was not checked.

## Option A: `dioxus-charts` (Rust crate)

- Crates.io: v0.4.0, updated 2026-01-06, ~28.8k total downloads; repo dioxus-community/dioxus-charts, Apache-2.0, last commit 2026-04-05, not archived, ~100 stars. Depends on `dioxus` 0.7. (https://crates.io/api/v1/crates/dioxus-charts, repo Cargo.toml)
- Components: PieChart, BarChart, LineChart (README).
- Reading `src/charts/line.rs` (https://github.com/dioxus-community/dioxus-charts/blob/master/src/charts/line.rs):
  - `series: Vec<Vec<f32>>`, one inner vec per line, so one line per habit works.
  - Gaps: no. Every value becomes one `M`/`L` command in a single path; there is no NaN/Option handling. A missed day cannot break the line. An empty series renders an error string.
  - X-axis: categorical only. A point's x is its index (`grid.world_to_view(index as f32, ...)`), and `labels: Vec<String>` is shared by all series. No date scale, so series with different missed days cannot share a true daily axis (you would have to pad).
  - Line colour is derived from a fixed `rgb(N, 40, 40)` formula (reds), overridable only via CSS classes (`class_line-{i}`).
  - `label_interpolation` formats y-labels; `series_labels` labels line ends.
- Verdict: maintained and light, but fails the gaps and daily-axis requirements. Not suitable for the progress chart.

## Option B: `plotters` (Rust crate, SVG backend)

- v0.3.7 on crates.io, last published 2024-09-08, repo pushed 2026-04-13, MIT, `SVGBackend` default, `datetime` feature (chrono) for date axes (https://github.com/plotters-rs/plotters, crates.io API).
- No Dioxus integration. You would render an SVG string and inject it with `dangerous_inner_html`. Not verified here, inferred from the backend list.
- Gaps would be done by drawing one series segment per run of days. Not verified in docs; inferred.
- Heavier (chrono, font handling for text) for a small app, and the output is a string you cannot easily style with the app's CSS/Tailwind. Release cadence is slow.
- Verdict: capable, but heavy and awkward in Dioxus. Not recommended.

## Option C: JS library in the WebView

Dioxus can ship JS assets and call them, but this needs interop (`document::eval`) and cannot be unit tested in plain Rust.

- Chart.js 4.6.1 (2026-10-22), repo pushed 2026-11-17, ~68k stars.
  - Gaps: `spanGaps: false` "points with `null` data will create a break in the line" (https://www.chartjs.org/docs/latest/charts/line.html).
  - One line per habit: each entry in `data.datasets` is a line (same page).
  - Daily axis: needs the time scale, which requires a date adapter plus a date library (https://www.chartjs.org/docs/latest/getting-started/integration.html). Tree-shakeable; the `auto` build includes everything.
  - Verdict: handles all three requirements, but extra deps (adapter + date lib) and bundle.
- uPlot 1.6.32 (2025-03-14 release, repo pushed 2026-11-21), MIT, ~10.7k stars (https://github.com/leeoniya/uPlot).
  - README lists: "Support for missing data", "Temporal or numeric x-axis", multiple series. Size about 50 KB min. Gap configuration details are not on the README page.
  - Verdict: light and meets the requirements, but its API is tuned to time series of numbers; styling and Android-WebView behaviour were not checked.

## Option D: hand-rolled SVG in `rsx!`

- A design assessment, not a source-backed claim: `svg { path { d: ... } }` is exactly what dioxus-charts does internally (see line.rs above), so the technique is proven in Dioxus.
- Gaps: split each habit's points into runs of consecutive days and emit one `M...L...` subpath per run (lone dots for single-day runs).
- Daily axis: map day number to x with a linear scale; ticks every N days.
- One line per habit and one chart per tracked value: loop over series; same component reused.
- TDD fit: put scale, segmentation of missed days and path-string building in a pure function with ordinary unit tests; the component only renders its output.
- Cost: you write axes and tick labels yourself (roughly 100-150 lines, an estimate); no tooltips/animation unless added.

## Comparison

| Option | Line break for gaps | Daily x-axis | Line per habit | Maintained | Light |
|---|---|---|---|---|---|
| dioxus-charts 0.4 | No | No (index labels) | Yes | Yes (2026) | Yes |
| plotters 0.3.7 | By hand (inferred) | Yes (chrono) | Yes | Slow | No |
| Chart.js 4.6 | Yes (`spanGaps`) | Yes (+ adapter) | Yes | Yes | Medium |
| uPlot 1.6 | Yes (per README) | Yes | Yes | Yes | Yes (~50 KB) |
| Hand-rolled SVG | Yes (by design) | Yes | Yes | n/a | Lightest |

## Open points

- Not verified: Chart.js/uPlot behaviour inside the Android WebView, plotters gap handling, Dioxus asset/eval specifics for JS.
- Decide whether tooltips/touch interaction are needed; if so, uPlot becomes more attractive.
