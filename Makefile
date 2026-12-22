.PHONY: help install update update-latest setup dev dev-api dev-web run-api migrate migrations test audit check build clean

.DEFAULT_GOAL := help

API_ENV := apps/api/.env.local
WITH_API_ENV := bash scripts/with-env.sh $(API_ENV)
VENV := .venv
PYTHON := $(VENV)/bin/python

help:
	@echo "Targets:"
	@echo "  install        Install pnpm, Cargo, and Python client dependencies"
	@echo "  update         Update dependencies within semver ranges"
	@echo "  update-latest  Update pnpm dependencies to latest stable (Cargo: see README)"
	@echo "  setup          Install, copy env, start Postgres, migrate"
	@echo "  dev            Start Postgres, then run API (:3000) + web (:4000)"
	@echo "  dev-api        Start Postgres, then run the API only"
	@echo "  dev-web        Run the web dev server only"
	@echo "  migrate        Apply migrations"
	@echo "  migrations     Scaffold a migration pair (name=<name>)"
	@echo "  test           Rust, Python client, and browser tests (needs a Playwright browser)"
	@echo "  audit          Dependency advisories, licenses, and sources (needs cargo-deny and the network)"
	@echo "  check          Format, lint, type-check, test, and check dependency boundaries"
	@echo "  build          Release API binary + production web bundle"
	@echo "  native-check   rustfmt, clippy, and tests of the Tauri app (needs WebKitGTK)"
	@echo "  android        Lint and build the Android app (needs the Android SDK and Java 21)"
	@echo "  clean          Wipe build output, dependencies, and the development database volume"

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

setup: install
	cp -n apps/api/.env.sample apps/api/.env.local 2>/dev/null || true
	pnpm db:start
	$(MAKE) --no-print-directory migrate

dev:
	pnpm db:start
	$(MAKE) --no-print-directory -j 2 run-api dev-web

dev-api:
	pnpm db:start
	$(MAKE) --no-print-directory run-api

dev-web:
	pnpm --filter @rolodex/web dev

run-api:
	bash scripts/dev-api.sh

migrate:
	$(WITH_API_ENV) cargo run -q -p rolodex-database --bin migrate

migrations:
	bash packages/database/scripts/generate-migration.sh $(name)

test:
	cargo test --workspace
	$(PYTHON) -m unittest discover -s apps/client/tests
	pnpm --filter @rolodex/web build
	pnpm test

check:
	cargo fmt --all
	pnpm check:fix:all
	pnpm check:markdown:fix
	cargo clippy --workspace --all-targets --all-features -- -D warnings
	bash scripts/lint-rust-imports.sh
	pnpm type-check
	$(MAKE) --no-print-directory test
	pnpm boundaries

# The Security workflow runs the same checks; `deny.toml` holds the rules.
audit:
	@command -v cargo-deny >/dev/null || (echo "Install cargo-deny first: cargo install --locked cargo-deny" && false)
	cargo deny --all-features check
	cargo deny --all-features --manifest-path apps/dap/Cargo.toml check
	pnpm audit --prod

build:
	cargo build --release -p rolodex-api -p rolodex-database
	pnpm --filter @rolodex/web build

clean:
	docker compose down -v
	cargo clean
	cargo clean --manifest-path apps/dap/Cargo.toml
	rm -rf apps/apk/.gradle apps/apk/build apps/apk/app/build
	find . -name node_modules -type d -prune -exec rm -rf {} +
	find . \( -name dist -o -name test-results -o -name playwright-report \) -type d -prune -exec rm -rf {} +

# Desktop and Android apps.
include native.mk
