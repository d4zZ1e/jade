# Tasks

## 1. 请求契约与路由

- [x] 1.1 将 `GrantPermissionRequest` 改为必填 `permission_codes` 数组并保留 `deny_unknown_fields`，更新租户与平台角色授予 Handler 返回 `PermissionArraySuccess` 权限数组。
- [x] 1.2 同步 `api/openapi.yaml` 的请求体与响应 Schema，移除单权限授予的 `Location` 语义，并更新授权文档中的请求示例与错误说明。

## 2. 批量事务服务与仓储

- [x] 2.1 在 `resource/repository.rs` 新增按权限码批量读取 active 权限的查询，并通过 `resource/tx.rs` 在事务中暴露。
- [x] 2.2 在 `application/role.rs` 新增平台／租户批量授予方法与共享 `grant_permissions_scoped`：按首次出现顺序去重、空列表返回 `ROLE.VALIDATION_FAILED`、单事务锁定角色、批量查询并逐项校验权限、写入缺失关系、仅为新增关系写审计并在任一失败时整批回滚；保留单权限兼容方法。

## 3. 测试与验证

- [x] 3.1 补充 DTO 仅接受 `permission_codes`、批量授予去重／幂等／原子回滚／跨作用域拒绝及平台与租户路由的 HTTP／应用测试，并更新 OpenAPI 合约测试。
- [x] 3.2 执行 `cargo fmt --all`、`SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features -- -D warnings`、连接本机 PostgreSQL 的 `cargo test --workspace` 与 `git diff --check`，全部通过。
- [x] 3.3 同步 `openspec/specs/api-contracts/spec.md` 与 `openspec/specs/authorization-administration/spec.md` 主规格，并通过 `openspec validate --specs` 校验。
