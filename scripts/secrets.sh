#!/usr/bin/env bash
# Manage the sops+age encrypted release secrets (.secrets.yaml).
#   secrets.sh age-key   create the age key if missing, put its public key in .sops.yaml
#   secrets.sh init      create the encrypted .secrets.yaml from .secrets.example
#   secrets.sh edit      edit .secrets.yaml in $EDITOR (sops decrypts and re-encrypts)
#
# Overrides (used to test the plumbing without touching the real key):
#   SOPS_AGE_KEY_FILE  private key, default ~/.config/mise/age.txt
#   SECRETS_FILE       default <repo>/.secrets.yaml
#   SOPS_CONFIG        default <repo>/.sops.yaml
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
export SOPS_AGE_KEY_FILE="${SOPS_AGE_KEY_FILE:-$HOME/.config/mise/age.txt}"
secrets="${SECRETS_FILE:-$root/.secrets.yaml}"
config="${SOPS_CONFIG:-$root/.sops.yaml}"
example="$root/.secrets.example"

case "${1:-}" in
  age-key)
    if [ -e "$SOPS_AGE_KEY_FILE" ]; then
      echo "age key exists: $SOPS_AGE_KEY_FILE (kept)"
    else
      mkdir -p "$(dirname "$SOPS_AGE_KEY_FILE")"
      (umask 077 && age-keygen -o "$SOPS_AGE_KEY_FILE") 2>&1
    fi
    pub="$(age-keygen -y "$SOPS_AGE_KEY_FILE")"
    # Rewrite the recipient on the `age:` line, whatever it was before.
    sed -i.bak -E "s|^( *age: )[^ #]+|\1$pub|" "$config"
    rm -f "$config.bak"
    echo "recipient in $config: $pub"
    echo "Back up $SOPS_AGE_KEY_FILE (password manager). Without it .secrets.yaml is unreadable."
    ;;
  init)
    if [ -e "$secrets" ]; then
      echo "$secrets already exists; use 'mise run secrets:edit'" >&2
      exit 1
    fi
    if grep -q REPLACE_WITH_AGE_PUBLIC_KEY "$config"; then
      echo "no age recipient in $config; run 'mise run secrets:age-key' first" >&2
      exit 1
    fi
    trap 'rm -f "$secrets.tmp"' EXIT
    sops --config "$config" encrypt --filename-override "$secrets" "$example" >"$secrets.tmp"
    mv "$secrets.tmp" "$secrets"
    echo "created $secrets (encrypted); now run 'mise run secrets:edit' and fill it in"
    ;;
  edit)
    [ -e "$secrets" ] || { echo "$secrets missing; run 'mise run secrets:init'" >&2; exit 1; }
    sops --config "$config" edit "$secrets"
    ;;
  *)
    echo "usage: $0 age-key|init|edit" >&2
    exit 2
    ;;
esac
