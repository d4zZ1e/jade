# Tasks

## 1. 租户总览接口

- [x] 1.1 新增 `api/src/overview/` 模块（domain、dto、error、handler、repository、router、service），实现 `OverviewService::get_for_tenant(&TenantContext)`，以单条 SQL 聚合 19 个字段，并在 `api/src/lib.rs`、`api/src/state.rs`、`api/src/router.rs` 接入 `GET /api/v1/tenant/overview`（`Tenant` 策略 + `iam:overview:read`）；通过编译与集成测试验证。
- [x] 1.2 编写 `api/tests/overview.rs`，覆盖租户隔离、运行时长、成员/角色/权限/关系统计以及 401/403/404 与平台无租户作用域门禁。

## 2. 权限目录与迁移

- [x] 2.1 在 `api/src/resource/catalog.rs` 新增 `iam:overview` 资源与 `iam:overview:read` 权限，在 `api/src/role/system.rs` 的 `tenant_admin` 模板加入该权限，并同步 `api/src/application/role.rs`、`api/src/resource/service.rs` 的目录/模板计数断言。
- [x] 2.2 新增 up-only 迁移 `migrations/202701010001_tenant_overview_permission.sql` 并在 `crates/database/src/lib.rs` 注册：写入冻结 ID 的目录与审计，为所有既有 `tenant_admin` 系统角色补授 `iam:overview:read` 与 system 审计；在 `crates/database/tests/initialization.rs` 增加多租户补授权与审计测试，并更新既有迁移/seed 测试计数。

## 3. 契约、文档与验证

- [x] 3.1 更新 `api/openapi.yaml` 的路径、`TenantOverview` 与 `TenantOverviewSuccess`，更新 `api/tests/openapi.rs`、`api/tests/auth.rs`、`api/tests/authorization_http.rs`、`crates/database/tests/postgres.rs`、`crates/cli/tests/seed.rs` 与 `scripts/verify-initial-restore.py` 的路由、目录与审计基线。
- [x] 3.2 更新 `README.md`、`docs/tenants.md` 及相关架构、授权、审计、数据库、恢复与 HTTP 安全文档，并同步 OpenSpec 主规格。
- [x] 3.3 执行 `cargo fmt --all`、`SQLX_OFFLINE=true cargo check --workspace --all-targets --offline`、`SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`、全量 `cargo test --workspace --offline`、`openspec validate --specs --strict`、OpenAPI 校验、`sqlx prepare --workspace --check` 与 `git diff --check`，全部通过。
