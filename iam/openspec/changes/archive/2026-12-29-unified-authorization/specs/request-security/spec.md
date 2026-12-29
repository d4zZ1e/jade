# Spec Delta

## MODIFIED Requirements

### Requirement: 路由显式安全声明
每条路由 MUST 声明 Public、Authenticated、Platform、Tenant 或 Internal 策略；未声明路由不得开放，未注册权限、未知权限码或未配置可信授权后端 MUST 默认拒绝。Internal 不得仅凭路径或私网地址免认证。具名权限 MUST 使用权限目录中已注册的 `namespace:resource:action` 编码，缺失显式 allow 即拒绝。健康检查 MUST 显式为 Public，未匹配路由仍返回统一 404。

#### Scenario: 默认拒绝与无副作用
- **WHEN** 测试装配受保护或未声明策略的路由，并提供伪造 Bearer 与 X-Tenant-ID
- **THEN** 受保护路由拒绝且 Handler 不执行，未声明路由构建失败或不可访问，不产生业务副作用

### Requirement: 租户隔离执行流程
`Tenant` 策略请求 MUST 按以下顺序执行：验证 Access Token、校验全局 User 为 `active`、解析 `X-Tenant-ID` 候选租户、校验 Tenant 为 `active` 且存在唯一 `active` 成员、构造可信 `TenantContext`、执行既有主体限流、调用授权钩子，最后进入 Handler。其他受保护策略 MUST 在 Token 验证后校验全局 User，再按自身策略建立主体且不构造 `TenantContext`。任一前置门禁失败 MUST 停止后续阶段且不执行 Handler 或业务 SQL；授权钩子 MUST 在可信域上执行 allow-only 权限决定，缺显式授权即拒绝，资源归属 MUST 在业务效果前从可信数据库校验且不得被角色权限放宽。

#### Scenario: 完整隔离链路
- **WHEN** 持有有效 Access Token 的 active 用户选择自己唯一的 active 成员关系且目标租户为 active，并通过授权
- **THEN** 服务端按顺序构造包含可信 `user_id`、`tenant_id` 与 `member_id` 的 `TenantContext`，仅在授权通过后执行 Handler 和以该 `tenant_id` 限定的业务 SQL

#### Scenario: User 状态校验先于租户解析
- **WHEN** Access Token 签名与用途有效，但对应全局用户不存在或为 disabled，且请求携带非法或缺失的 `X-Tenant-ID`
- **THEN** 在 `Tenant` 策略下于租户 Header 解析前返回 403 `TENANT.ACCESS_DENIED`，不查询 Tenant/Member 关系，不构造 `TenantContext`，也不执行 Handler 或业务 SQL

#### Scenario: 租户选择与 Tenant/Member 门禁
- **WHEN** active 用户提交的 `X-Tenant-ID` 格式非法，或缺失、指向不存在/disabled 租户，或对应成员为 disabled/removed/不存在
- **THEN** 格式非法且已通过 User 校验时返回 400 `COMMON.BAD_REQUEST`；其余选择或状态失败返回 403 `TENANT.ACCESS_DENIED` 且不构造 `TenantContext`

#### Scenario: 授权先于业务 SQL
- **WHEN** 可信 `TenantContext` 已构造但路由权限或后续归属校验拒绝
- **THEN** Handler 与业务 SQL 均不执行；授权通过后租户内 SQL 仍只能使用 `TenantContext.tenant_id`，不能被请求输入覆盖

#### Scenario: 非租户策略不解析选择 Header
- **WHEN** `Platform`、`Authenticated` 或 `Internal` 策略请求携带格式非法的 `X-Tenant-ID`
- **THEN** 该 Header 被忽略，路由继续按自身策略校验且不构造 `TenantContext`；`Platform` 仍使用路径中的显式租户目标

## ADDED Requirements

### Requirement: 平台与租户路由授权入口隔离
`Platform` 路由 MUST 只在 active 全局用户具有可信平台资格并取得平台域显式权限时放行，绝不构造 `TenantContext`；`Tenant` 路由 MUST 独立执行成员解析和租户域授权。平台资格、平台权限、普通登录 Token 或 `X-Tenant-ID` MUST NOT 替代租户成员检查，平台主体也不得通过普通租户路由获得租户域角色。

#### Scenario: 平台主体调用租户端点
- **WHEN** 仅有平台角色和平台权限的用户在无 active 成员关系时携带 `X-Tenant-ID` 调用 `/api/v1/tenant/*`
- **THEN** 在成员解析阶段拒绝，不构造 `TenantContext`，不进入 Handler，也不因存在平台权限而授予租户域权限

#### Scenario: 平台目标租户由路径确定
- **WHEN** 平台主体调用作用于单个租户的 `/api/v1/platform/*` 或 `/api/v1/tenants/{tenant_id}/...` 操作
- **THEN** 目标只来自经验证的路径 `tenant_id`，并同时要求对应平台权限；`X-Tenant-ID` 和请求体不得替换或合并目标范围
