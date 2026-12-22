// Dependency boundaries between workspace crates, checked by `pnpm boundaries`
// (scripts/boundaries.mjs). Cargo already limits a crate to what its Cargo.toml lists; these
// rules stop the wrong entries from being added there.
//
// `from` is a crate name; `to` lists crates it must not depend on directly (normal or build
// dependencies; dev-dependencies are only compiled for tests and are not checked).

/** @type {{ forbidden: { name: string, severity: "error" | "warn", comment: string, from: string, to: string[], optional?: boolean }[] }} */
export default {
  forbidden: [
    {
      name: "core-no-infrastructure",
      severity: "error",
      comment:
        "packages/core must not depend on database, apps, or HTTP/database/logging implementations",
      from: "rolodex-core",
      to: [
        "rolodex-api",
        "rolodex-database",
        "rolodex-logger",
        "rolodex-middleware",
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
  ],
};
