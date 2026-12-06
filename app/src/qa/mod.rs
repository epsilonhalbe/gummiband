//! Debug-only QA tools behind the `qa` cargo feature: a clock offset and a
//! seed data set. Never part of a release build (see the `compile_error!` in
//! `main.rs` and `scripts/check-no-qa.sh`). The tests always build it.

pub mod clock;
pub mod seed;
