# Spec Delta

## MODIFIED Requirements

### Requirement: 平台与租户授权域隔离
平台管理员身份 MUST NOT 自动产生任何租户域角色、成员资格或管理权限。租户域请求 MUST 仅使用可信 `TenantContext` 对应的域；该租户标识 MUST 来自 Access Token 声明并通过租户与成员门禁。平台域请求 MUST 仅使用平台权限和显式目标，且 MUST NOT 通过普通租户路由绕过成员检查。

#### Scenario: 平台管理员访问租户路由
- **WHEN** 仅有平台角色和平台权限的用户访问 `/api/v1/tenant/*`，但目标租户不存在其 active 成员关系
- **THEN** 因租户成员门禁拒绝，不能以平台身份、令牌租户作用域或平台权限构造 `TenantContext`

#### Scenario: 平台操作显式指向租户
- **WHEN** 平台主体执行作用于某租户资源的操作
- **THEN** 请求 MUST 同时具备独立平台权限和经校验的显式目标 `tenant_id`；目标 MUST NOT 由 Access Token 租户作用域、自由查询参数或请求属性扩大或替换

## ADDED Requirements

### Requirement: 授权域由令牌作用域确定
租户授权域的标识 MUST 来自 Access Token 声明的租户作用域，MUST NOT 由客户端提供的租户输入决定。令牌携带租户作用域 MUST NOT 授予平台域权限，平台资格 MUST NOT 替代租户域的成员门禁。平台域授权 MUST 仅由 active 平台资格与平台域显式权限决定，MUST NOT 要求或受令牌租户作用域影响。

#### Scenario: 令牌作用域不产生平台授权
- **WHEN** 主体携带租户作用域的令牌访问平台权限路由
- **THEN** 缺少独立平台授权依据时返回 403 `AUTH.PERMISSION_DENIED`，令牌租户作用域不改变该结果

#### Scenario: 平台管理员无租户作用域仍按平台域授权
- **WHEN** 具有 active 平台资格的主体使用不含租户作用域的令牌访问平台权限路由
- **THEN** 按平台域显式权限求值，具备权限时放行，缺少权限时返回 403 `AUTH.PERMISSION_DENIED`

#### Scenario: 客户端租户输入不参与授权域选择
- **WHEN** 主体携带租户 A 作用域的令牌，并在请求中提供租户 B 标识
- **THEN** 授权域仍为租户 A，请求不因该输入被拒绝，也不在租户 B 域求值
