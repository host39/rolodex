#!/usr/bin/env bash
# Only skip checks for positively identified paths. Include both sides of renames.
set -eu

classify() (
  case "$1" in
    push|pull_request) ;;
    *) return 1 ;;
  esac
  [[ "$2" =~ ^[0-9a-f]{40}([0-9a-f]{24})?$ ]] || return 1
  # Only accept a full commit ID in this checkout's object format.
  [[ "$(git rev-parse --verify "$2^{commit}" 2>/dev/null)" == "$2" ]] || return 1
  git merge-base --is-ancestor "$2" HEAD 2>/dev/null || return 1

  paths=$(mktemp) || return 1
  trap 'rm -f -- "$paths"' EXIT
  git diff --no-renames --name-only -z "$2" HEAD -- > "$paths" || return 1
  [[ -s "$paths" ]] || return 1
  rust=false web=false markdown=false image=false
  while IFS= read -r -d '' path; do
    case "$path" in
      *.md) markdown=true ;;
      apps/api/Dockerfile|.dockerignore|apps/api/src/bin/*|packages/database/migrations/*|packages/database/build.rs|\
      Cargo.lock|Cargo.toml|rust-toolchain.toml|apps/api/Cargo.toml|packages/*/Cargo.toml)
        rust=true image=true ;;
      # The desktop and Android apps have their own workflows (native.yml, android.yml).
      apps/dap/*|apps/apk/*|scripts/android-emulator.sh) ;;
      # The client's web service is what the browser tests stand in for.
      apps/client/rolodex/web.py) rust=true web=true ;;
      apps/web/*) web=true ;;
      apps/api/*|apps/client/*|packages/core/*|packages/database/*|packages/logger/*|packages/middleware/*|\
      scripts/test_*.py|deploy/*|docker-compose.yml)
        rust=true ;;
      rustfmt.toml) rust=true ;;
      *) return 1 ;;
    esac
  done < "$paths"
  printf 'rust=%s\nweb=%s\nmarkdown=%s\nimage=%s\n' "$rust" "$web" "$markdown" "$image"
)

classify "${1-}" "${2-}" || printf 'rust=true\nweb=true\nmarkdown=true\nimage=true\n'
