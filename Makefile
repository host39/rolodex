.PHONY: help install tools wasm update update-latest setup dev dev-api dev-web run-api migrate migrations test test-server test-web audit native-check check apk deb build clean

.DEFAULT_GOAL := help

API_ENV := apps/api/.env.local
WITH_API_ENV := bash scripts/with-env.sh $(API_ENV)
# The server for the database tests. Each test makes a database of its own on it.
TEST_DATABASE ?= postgres://postgres:postgres@localhost:5432/postgres
WASM_BINDGEN = $(shell sed -n 's/^wasm-bindgen = "=\(.*\)"/\1/p' Cargo.toml)

help:
	@echo "Targets:"
	@echo "  install        Install pnpm and Cargo dependencies"
	@echo "  tools          Install the wasm32 target and the wasm-bindgen command once"
	@echo "  wasm           Build the encryption and contact rules for the web app"
	@echo "  update         Update dependencies within semver ranges"
	@echo "  update-latest  Update pnpm dependencies to latest stable (Cargo: see README)"
	@echo "  setup          Install, create the env file with secrets, start Postgres, migrate"
	@echo "  dev            Start Postgres, then run API (:3000) + web (:4000)"
	@echo "  dev-api        Start Postgres, then run the API only"
	@echo "  dev-web        Run the web dev server only (after \`make wasm\`)"
	@echo "  migrate        Apply migrations"
	@echo "  migrations     Scaffold a migration pair (name=<name>)"
	@echo "  test           Rust tests without a database"
	@echo "  test-server    Rust tests that need Postgres"
	@echo "  test-web       Browser tests against a real server (needs Postgres, psql and a Playwright browser)"
	@echo "  native-check   Format, lint and test the installed apps (their own workspace, packages/native)"
	@echo "  apk            Build the Android app (needs the Android SDK and NDK, apps/apk/README.md)"
	@echo "  deb            Build the Linux app (needs WebKitGTK, apps/dca/README.md)"
	@echo "  audit          Dependency advisories, licenses, and sources (needs cargo-deny and the network)"
	@echo "  check          Format, lint, type-check, build the web app, run tests without a database, and check boundaries"
	@echo "  build          Release server + production web bundle"
	@echo "  clean          Wipe build output, dependencies, and the development database volume"

install:
	pnpm install
	cargo fetch

tools:
	rustup target add wasm32-unknown-unknown
	cargo install wasm-bindgen-cli --version $(WASM_BINDGEN) --locked

wasm:
	sh scripts/build-wasm.sh

update:
	pnpm update
	cargo update

update-latest:
	pnpm update-latest
	cargo update

setup: install
	test -f $(API_ENV) || { cp apps/api/.env.sample $(API_ENV) && cargo run -q -p rolodex-api -- secrets >> $(API_ENV); }
	pnpm db:start
	$(MAKE) --no-print-directory migrate

dev: wasm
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

test-server:
	DATABASE_URL=$(TEST_DATABASE) $(WITH_API_ENV) cargo test --workspace -- --ignored

test-web: wasm
	pnpm --filter @rolodex/web build
	$(WITH_API_ENV) pnpm test

NATIVE := --manifest-path packages/native/Cargo.toml

native-check:
	mkdir -p apps/web/dist
	cargo fmt $(NATIVE) --all --check
	cargo clippy $(NATIVE) --workspace --all-targets -- -D warnings
	cargo test $(NATIVE) --workspace

apk: wasm
	pnpm --filter @rolodex/web build
	pnpm --filter @rolodex/apk tauri android build --apk --target aarch64

deb: wasm
	pnpm --filter @rolodex/web build
	pnpm --filter @rolodex/dca tauri build --bundles deb

check: wasm
	cargo fmt --all
	pnpm check:fix:all
	pnpm check:markdown:fix
	cargo clippy --workspace --all-targets --all-features -- -D warnings
	bash scripts/lint-rust-imports.sh
	pnpm type-check
	pnpm --filter @rolodex/web build
	$(MAKE) --no-print-directory test
	pnpm boundaries

# The Security workflow runs the same checks; `deny.toml` holds the rules.
audit:
	@command -v cargo-deny >/dev/null || (echo "Install cargo-deny first: cargo install --locked cargo-deny" && false)
	cargo deny --all-features check
	cd packages/native && cargo deny --all-features check
	pnpm audit --prod

build: wasm
	cargo build --release -p rolodex-api -p rolodex-database
	pnpm --filter @rolodex/web build

clean:
	docker compose down -v
	cargo clean
	find . -name node_modules -type d -prune -exec rm -rf {} +
	find . \( -name dist -o -name test-results -o -name playwright-report \) -type d -prune -exec rm -rf {} +
	rm -rf apps/web/wasm
