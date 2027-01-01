# Tasks

## 1. 权限码查询与会话响应

- [x] 1.1 在 `api/src/permission/mod.rs` 与 `api/src/permission/service.rs` 导出并实现 `platform_permission_codes` 与 `tenant_permission_codes`，按与 Casbin 授权一致的 active 与 scope 口径查询并按 `p.code` 排序去重；通过编译与集成测试验证。
- [x] 1.2 在 `api/src/auth/domain.rs`、`api/src/auth/dto.rs` 与 `api/src/application/authentication.rs` 为 `LoginSession`／`LoginResponse` 增加 `permissions`，登录加载平台权限码、`switch-tenant` 加载目标租户权限码，查询失败记录脱敏日志并返回 `AuthError::Unavailable`；通过 `api/tests/auth.rs` 中 `auth_responses_carry_active_workspace_permission_codes` 等测试验证。

## 2. 契约、文档与验证

- [x] 2.1 同步 `api/openapi.yaml` 的 `LoginResponse.required`／`permissions` schema 与登录、切换租户接口描述，更新 `docs/authentication.md`、`docs/authorization.md`、`README.md` 与 `openspec/specs/identity-authentication/spec.md`，并在 `api/tests/openapi.rs` 更新契约断言。
- [x] 2.2 执行 `cargo fmt --all --check`、`SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`SQLX_OFFLINE=true DATABASE_URL=... cargo test --workspace --locked`（含 `auth` 11 项与 `openapi` 10 项）、`openspec validate --specs --strict`（20 项）与 `git diff --check`；记录本机未安装 `sqlx` CLI 与 `openapi_spec_validator` 导致这两项未执行。
