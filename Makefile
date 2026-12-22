.PHONY: help install update update-latest test audit check build native-check clean

.DEFAULT_GOAL := help

VENV := .venv
PYTHON := $(VENV)/bin/python

help:
	@echo "Targets:"
	@echo "  install        Install pnpm, Cargo, and Python client dependencies"
	@echo "  update         Update dependencies within semver ranges"
	@echo "  update-latest  Update pnpm dependencies to latest stable (Cargo: see README)"
	@echo "  test           Rust, Python client, and browser tests (needs a Playwright browser)"
	@echo "  audit          Dependency advisories, licenses, and sources (needs cargo-deny and the network)"
	@echo "  check          Format, lint, and test"
	@echo "  build          Release API binary + production web bundle"
	@echo "  native-check   rustfmt, clippy, and tests of the Tauri app (needs WebKitGTK)"
	@echo "  clean          Wipe build output and dependencies"

install:
	pnpm install
	cargo fetch
	python3 -m venv $(VENV)
	$(PYTHON) -m pip install -e './apps/client[mcp]'

update:
	pnpm update
	cargo update

update-latest:
	pnpm update-latest
	cargo update

test:
	cargo test --workspace
	$(PYTHON) -m unittest discover -s apps/client/tests
	pnpm type-check
	pnpm --filter @rolodex/web build
	pnpm test

check:
	cargo fmt --all
	pnpm check:fix:all
	pnpm check:markdown:fix
	cargo clippy --workspace --all-targets --all-features -- -D warnings
	bash scripts/lint-rust-imports.sh
	$(MAKE) --no-print-directory test

# The Security workflow runs the same checks; `deny.toml` holds the rules.
audit:
	@command -v cargo-deny >/dev/null || (echo "Install cargo-deny first: cargo install --locked cargo-deny" && false)
	cargo deny --all-features check
	cargo deny --all-features --manifest-path apps/dap/Cargo.toml check
	pnpm audit --prod

build:
	cargo build --release -p rolodex-api
	pnpm --filter @rolodex/web build

# The Tauri app is its own Cargo workspace (`apps/dap/README.md`).
native-check:
	cargo fmt --all --check --manifest-path apps/dap/Cargo.toml
	cargo clippy --locked --all-targets --manifest-path apps/dap/Cargo.toml -- -D warnings
	cargo test --locked --manifest-path apps/dap/Cargo.toml

# The database volume holds the vault, so `clean` leaves it alone.
clean:
	cargo clean
	cargo clean --manifest-path apps/dap/Cargo.toml
	find . -name node_modules -type d -prune -exec rm -rf {} +
	find . \( -name dist -o -name test-results -o -name playwright-report \) -type d -prune -exec rm -rf {} +
