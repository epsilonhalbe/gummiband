# gummiband

Dev-setup template for Rust projects: [mise](https://mise.jdx.dev) for tools and tasks,
[hk](https://hk.jdx.dev) (configured in pkl) for git hooks, sops + age for secrets, and
Node + [aube](https://github.com/endevco/aube) for a build-time Tailwind v4 + daisyUI v5 pipeline.

## Use in a new project

Copy `.config/`, `.typos.toml`, `.sops.yaml`, `.secrets.example`, `package.json`, `aube-lock.yaml`, `input.css`, `assets/` and the `.gitignore` entries into the project (drop what you don't need), then:

```sh
mise trust && mise install
mise run hooks:install   # once per clone
mise run secrets:age-key # once per machine; sets the recipient in .sops.yaml
mise run secrets:init    # creates encrypted .secrets.yaml from .secrets.example
cargo init               # if there is no crate yet
```

## Tasks

- `mise run test`: `cargo test`
- `mise run check`: fmt + clippy (`-D warnings`) + tests
- `mise run hooks:install`: install the hk git hooks
- `mise run css:build` / `css:watch`: compile `input.css` into `assets/app.css` (Tailwind scans `src/`; list the daisyUI components you use in `input.css`)
- `mise run secrets:age-key` / `secrets:init` / `secrets:edit`: age key, encrypted `.secrets.yaml`, edit it in `$EDITOR`

## Build cache (mbx)

[mr boxington](https://mr-boxington.jdx.dev) (`mbx`) caches Cargo build outputs across checkouts
and worktrees, so a fresh worktree reuses work instead of recompiling. It is pinned in
`.config/mise.toml` and enabled by the `mr_boxington` option on the `rust` tool. Plain `cargo`
keeps working; no daemon, no account. Check it with `mbx stats` and `mbx doctor`. Remote caching
for CI is not configured.

## Secrets

`.secrets.yaml` is sops-encrypted (age) and safe to commit; mise decrypts it into the environment
(redacted in output). The age private key lives in `~/.config/mise/age.txt`, never in the repo.
A plain `.env` is also loaded but gitignored.

## Hooks

- `pre-commit`: `cargo fmt` (auto-fixes and re-stages) + gitleaks on staged changes
- `pre-push`: typos, gitleaks (committed history only), `cargo fmt --check`, tests
- manually: `hk check --all` / `hk run pre-push`

## Adapting

- Tool versions live in `.config/mise.toml`; add targets/components to the `rust` entry as needed (e.g. `targets = "wasm32-unknown-unknown"`).
- Add project-specific tasks and hk steps next to the existing ones; `cargo test` flags (features, `--manifest-path`) are in `.config/hk.pkl`.
- Silence typos in vendored paths via `extend-exclude` in `.typos.toml`.
