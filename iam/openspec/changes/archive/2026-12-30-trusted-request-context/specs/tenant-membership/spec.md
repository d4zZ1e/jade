# Spec Delta

## MODIFIED Requirements

### Requirement: 平台与租户双入口
平台 MUST 提供 `/api/v1/tenants/{tenant_id}/members` 及其 `/{member_id}`、`/{member_id}/restore` 端点，并声明 `Platform` 策略及 `platform:member:read`/`platform:member:write`。租户 MUST 提供 `/api/v1/tenant/members` 及其 `/{member_id}`、`/{member_id}/restore` 端点，并声明 `Tenant` 策略及 `iam:member:read`/`iam:member:write`；租户入口 MUST 只从可信 `TenantContext` 获取 `tenant_id`，该 `tenant_id` MUST 来自 Access Token 声明并通过租户与成员门禁，具名权限缺失显式 allow 即拒绝。

#### Scenario: 租户入口忽略客户端租户输入
- **WHEN** 已验证租户主体访问 `/api/v1/tenant/members` 并在查询、请求体或 Header 中提供另一租户 ID
- **THEN** 服务仍只使用 `TenantContext.tenant_id`，未知字段或越界目标不改变作用域

#### Scenario: 平台入口独立授权
- **WHEN** 平台主体访问带显式 `tenant_id` 的成员端点
- **THEN** 必须同时通过 `Platform` 策略和对应权限检查，普通租户主体或缺少权限的请求在 Handler 前返回 403

#### Scenario: 令牌租户作用域决定租户入口目标
- **WHEN** 主体携带租户 A 作用域的令牌访问租户入口
- **THEN** 服务只针对租户 A 解析成员关系并限定作用域，不因平台身份或客户端输入转向其他租户

