# RustNX Workspace

This workspace is managed by the RustNX CLI.

## Layout

- `apps/` - executable applications and API hosts.
- `crates/` - reusable libraries.
- `rustnx.toml` - workspace layout and dependency boundary rules.

## Agent Context

Read `.agents/skills/rustnx/SKILL.md` before changing the workspace.

## Common Commands

```bash
rustnx new webapi server --path apps/server
rustnx new library domain --path crates/domain
rustnx ref add domain --project server
rustnx graph
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Project Conventions

- Architecture, configuration and the open-core boundary: `docs/architecture.md`.
- English only in code, identifiers, seed data and docs; Indonesian only as source vocabulary in
  `crates/ingest/mappings/` and fixtures.
- One concern per file; `lib.rs`/`main.rs` only declare modules and re-export.
- Dependencies come from the DI container (`FromServices<T>`, scoped repositories); never pass
  pools or contexts through parameters, never hardcode connection strings.
- Data access uses the rustnx-data fluent API (`DbContext::set::<E>()`); raw SQL only for PostGIS,
  `DISTINCT ON`/subqueries and natural-key `ON CONFLICT`, with the reason in a doc comment.
- Business endpoints use `api_*` registration under `/api/v1` so they appear in OpenAPI.
