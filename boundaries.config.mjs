// Dependency boundaries between workspace crates, checked by `pnpm boundaries`
// (scripts/boundaries.mjs). Cargo already limits a crate to what its Cargo.toml lists; these
// rules stop the wrong entries from being added there.
//
// `from` is a crate name; `to` lists crates it must not depend on directly (normal or build
// dependencies; dev-dependencies are only compiled for tests and are not checked).
// `only` lists everything a crate may depend on, so a new dependency fails until it is approved.

/** @type {{ forbidden: { name: string, severity: "error" | "warn", comment: string, from: string, to?: string[], only?: string[], optional?: boolean }[] }} */
export default {
  forbidden: [
    {
      name: "core-approved-only",
      severity: "error",
      comment:
        "packages/core may depend on these crates only. Put IO, frameworks and SDKs behind a port in an adapter crate; only the owner approves a new one (DotMCP domain-driven-design skill)",
      from: "rolodex-core",
      only: ["async-trait", "serde_json", "thiserror", "uuid"],
    },
    {
      name: "domain-approved-only",
      severity: "error",
      comment:
        "packages/domain may depend on these crates only. Put IO, frameworks and SDKs behind a port in an adapter crate; only the owner approves a new one (DotMCP domain-driven-design skill)",
      from: "rolodex-domain",
      only: [
        "base64",
        "caseless",
        "csv",
        "indexmap",
        "jiff",
        "serde",
        "serde_json",
        "thiserror",
        "url",
        "uuid",
      ],
    },
    {
      name: "core-no-infrastructure",
      severity: "error",
      comment:
        "packages/core must not depend on database, apps, or HTTP/database/logging implementations",
      from: "rolodex-core",
      to: [
        "rolodex-api",
        "rolodex-client",
        "rolodex-contracts",
        "rolodex-database",
        "rolodex-domain",
        "rolodex-logger",
        "rolodex-middleware",
        "rsauth",
        "axum",
        "hyper",
        "sqlx",
        "tower",
        "tracing-subscriber",
      ],
    },
    {
      name: "database-no-apps",
      severity: "error",
      comment: "packages/database must not depend on apps or HTTP crates",
      from: "rolodex-database",
      to: ["rolodex-api", "rolodex-middleware", "axum"],
    },
    {
      name: "middleware-no-database",
      severity: "error",
      comment: "packages/middleware must not depend on packages/database",
      from: "rolodex-middleware",
      to: ["rolodex-database", "sqlx"],
    },
    {
      name: "logger-no-database",
      severity: "error",
      comment: "packages/logger must not depend on packages/database",
      from: "rolodex-logger",
      to: ["rolodex-database", "sqlx"],
    },
    {
      name: "server-no-contacts",
      severity: "error",
      comment: "the server cannot read contacts, so it needs neither their rules nor the client",
      from: "rolodex-api",
      to: ["rolodex-client", "rolodex-domain", "rolodex-wasm"],
    },
    {
      name: "domain-no-io",
      severity: "error",
      comment: "packages/domain only holds rules: no network, storage, encryption or clock",
      from: "rolodex-domain",
      to: [
        "rolodex-client",
        "rolodex-contracts",
        "rolodex-core",
        "rsauth",
        "getrandom",
        "tokio",
        "wasm-bindgen",
      ],
    },
    {
      name: "client-any-device",
      severity: "error",
      comment:
        "packages/client runs in a browser and in apps, so the device brings network and storage",
      from: "rolodex-client",
      to: [
        "rolodex-api",
        "rolodex-core",
        "rolodex-database",
        "rolodex-middleware",
        "axum",
        "sqlx",
        "tokio",
        "wasm-bindgen",
      ],
    },
    {
      name: "native-no-contacts",
      severity: "error",
      comment: "packages/native only passes on what the page encrypted, and never reads it",
      from: "rolodex-native",
      to: ["rolodex-client", "rolodex-contracts", "rolodex-domain", "rsauth"],
    },
    {
      name: "linux-only-asks",
      severity: "error",
      comment: "apps/dca passes an assistant's questions to the page, which has the rules",
      from: "rolodex-dca",
      to: ["rolodex-client", "rolodex-contracts", "rolodex-domain", "rsauth"],
    },
    {
      name: "contracts-only-shapes",
      severity: "error",
      comment: "packages/contracts only says what is exchanged",
      from: "rolodex-contracts",
      to: ["rolodex-client", "rolodex-core", "rolodex-domain", "rsauth", "axum", "sqlx"],
    },
  ],
};
