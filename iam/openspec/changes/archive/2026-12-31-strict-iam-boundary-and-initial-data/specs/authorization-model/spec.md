# Spec Delta

## MODIFIED Requirements

### Requirement: 平台与租户授权域隔离
平台管理员身份 MUST NOT 自动产生任何租户域角色、成员资格或管理权限。可信初始 SQL MAY 显式将初始 `platform.admin` 加入 `default` 租户并分配 `tenant_admin`；该关系是独立初始化事实，MUST NOT 由平台角色推导，也 MUST NOT 扩展为其他租户的成员资格或跨租户 HTTP 管理能力。租户域请求 MUST 仅使用可信 `TenantContext` 对应的域；该租户标识 MUST 来自 Access Token 声明并通过租户与成员门禁。平台域请求 MUST 仅访问平台域资源（全局用户与凭据、租户生命周期、平台角色与平台用户角色分配、资源/权限目录），MUST NOT 通过任何 HTTP 路由管理租户内部成员或租户角色，也不存在平台显式跨租户的 `/api/v1/platform/tenants/{tenant_id}/...` 端点。

#### Scenario: 平台管理员访问租户路由
- **WHEN** 仅有平台角色和平台权限的用户访问 `/api/v1/tenant/*`，但目标租户不存在其 active 成员关系
- **THEN** 因租户成员门禁拒绝，不能以平台身份、令牌租户作用域或平台权限构造 `TenantContext`

#### Scenario: 初始租户成员关系不来自平台角色
- **WHEN** 初始 `platform.admin` 以 `default` 租户作用域访问租户路由
- **THEN** 授权只来自可信初始 SQL 显式建立的 active 成员关系与 `tenant_admin`；禁用或移除该成员后即被成员门禁拒绝，平台角色不会补足租户资格

#### Scenario: 平台不提供租户内部管理入口
- **WHEN** 平台主体携带平台权限访问 `/api/v1/platform/tenants/{tenant_id}/...` 或 `/api/v1/tenants/{tenant_id}/members...`
- **THEN** 路由不存在并返回 404，不读写租户内部成员、租户角色或成员角色关系；平台权限仅能作用于平台域资源

#### Scenario: 新租户管理员来自本地可信初始化
- **WHEN** 新租户需要首个 active 成员与 `tenant_admin`
- **THEN** 只能由本地可信 `seed --tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 以 system 审计建立；授予平台角色、持有平台权限或构造平台 HTTP 请求均不能完成该初始化
