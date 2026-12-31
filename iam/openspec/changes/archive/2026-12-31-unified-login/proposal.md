# Proposal

## Why

登录仍要求调用方通过 `tenant_id` 选择租户，账号入口与租户选择耦合，前端也无法在登录后知道用户可切换哪些租户或是否具备平台管理员标识。需要将登录收敛为统一账号入口，并由服务端返回认证上下文、提供受保护的租户切换能力。

## What Changes

- `POST /api/v1/auth/login` 只接受 `username` 与 password 并拒绝未知字段，不再接受 `tenant_id`；签发的 Access Token 与 Refresh Token 均不带租户作用域。
- 登录响应在既有 Token 信息外返回 `auth_context`，包含用户资料、`is_platform_admin`、`current_tenant_id` 与全部 active 可切换租户。
- 新增 `POST /api/v1/auth/switch-tenant`；已认证用户选择目标租户后，服务端重新确认 active 用户、active 租户和唯一 active 成员关系，换发带目标租户作用域的新 Token 对并返回最新上下文。
- Refresh Token 刷新时继续沿用其携带的租户作用域，不接受客户端重新指定租户；`X-Tenant-ID` 继续被忽略。
- 同步 OpenAPI、认证与安全文档、实现测试和 OpenSpec 主规范；前端同步接入认证上下文、平台管理员标识与租户切换。

## Capabilities

### New Capabilities

无新增 capability。

### Modified Capabilities

- `api-contracts`：登录只接受账号凭据，响应增加认证上下文，并声明租户切换端点。
- `identity-authentication`：统一登录签发无租户作用域令牌，返回可切换租户与平台管理员标识，并以受保护端点完成租户切换。
- `request-security`：租户切换必须重新校验 active 用户、租户与成员关系，作用域仍只来自服务端签发的令牌。
- `trusted-request-context`：统一登录令牌可用于无租户策略及切换端点，不能直接访问要求租户作用域的路由。

## Impact

影响认证 DTO、领域结果、Handler、路由、认证应用服务、OpenAPI、认证与 HTTP 安全文档及相关测试。平台管理员标识保持信息语义，不自动授予任何租户成员资格或租户域权限；不新增数据库迁移、外部依赖或令牌撤销机制。
