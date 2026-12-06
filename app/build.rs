//! Bakes the git commit into the binary as `GIT_SHA`, so an installed build can be
//! matched to a commit. Falls back to "unknown" outside a git checkout.
//!
//! Also reruns when `migrations/` changes: `sqlx::migrate!` embeds the migration
//! files at compile time but cannot tell cargo to watch the directory on stable
//! Rust, so without this a newly added migration is missing from the build.

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn main() {
    let sha = git(&["rev-parse", "--short=9", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let dirty =
        git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
    let label = if dirty { format!("{sha}-dirty") } else { sha };
    println!("cargo:rustc-env=GIT_SHA={label}");
    // Re-run when HEAD moves or the index changes. Ask git for the paths, so a
    // linked worktree (where `.git` is a file) watches its own HEAD and index
    // instead of a missing path, which would rerun on every build.
    for file in ["HEAD", "index"] {
        if let Some(path) = git(&["rev-parse", "--git-path", file]) {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    // Re-run (and so recompile `sqlx::migrate!`) when a migration is added,
    // removed or edited. Cargo scans the directory recursively for changes.
    println!("cargo:rerun-if-changed=migrations");
}
