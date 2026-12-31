# Tasks

## 1. 统一登录与认证上下文

- [x] 1.1 将登录 DTO 收敛为 `username` 与 password 并拒绝未知字段，移除 `tenant_id` 输入与相关分支。
- [x] 1.2 登录成功签发无租户作用域 Token 对，查询全部 active 可切换租户与 active 平台角色，返回包含 `user_id`、用户名、显示名称、`is_platform_admin`、`current_tenant_id` 与有序 `tenants` 的 `auth_context`。
- [x] 1.3 新增领域结果与响应映射，保持 `Cache-Control: no-store`，响应与日志不泄露认证材料。

## 2. 租户切换与刷新

- [x] 2.1 注册 `Authenticated` 路由 `POST /api/v1/auth/switch-tenant`，只接受 Snowflake `tenant_id` 并拒绝未知字段。
- [x] 2.2 在服务端重新确认 active 用户、active 目标租户与唯一 active 成员关系；成功换发带目标租户作用域的新 Token 对与最新上下文，不可用目标统一返回 403 `TENANT.ACCESS_DENIED`。
- [x] 2.3 保持 Refresh 仅接受 `refresh_token`，并沿用原 Refresh Token 的租户作用域；补充 `AUTH.AUTHENTICATION_REQUIRED` 与 `TENANT.ACCESS_DENIED` 错误契约。
- [x] 2.4 保持 `X-Tenant-ID` 被忽略，平台管理员不自动获得租户成员资格，无租户作用域 Token 不能直接访问 `Tenant` 策略路由。

## 3. 契约、文档与验证

- [x] 3.1 更新 `api/openapi.yaml` 的登录请求与响应 Schema、认证上下文 Schema、切换租户路由和响应说明。
- [x] 3.2 同步 README、认证、架构、HTTP 安全文档及 `api-contracts`、`identity-authentication`、`request-security`、`trusted-request-context` 主规范。
- [x] 3.3 更新认证、HTTP、隔离、成员、OpenAPI 与 seed 测试，并通过 `cargo fmt --all -- --check`、`git diff --check` 和隔离 PostgreSQL 下的完整 `cargo test --workspace`。
