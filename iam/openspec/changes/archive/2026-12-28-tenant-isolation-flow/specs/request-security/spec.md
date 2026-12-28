# Spec Delta

## ADDED Requirements

### Requirement: 租户隔离执行流程
`Tenant` 策略请求 MUST 按以下顺序执行：验证 Access Token、校验全局 User 为 `active`、解析 `X-Tenant-ID` 候选租户、校验 Tenant 为 `active` 且存在唯一 `active` 成员、构造可信 `TenantContext`、执行既有主体限流、调用授权钩子，最后进入 Handler。其他受保护策略 MUST 在 Token 验证后校验全局 User，再按自身策略建立主体且不构造 `TenantContext`。任一前置门禁失败 MUST 停止后续阶段且不执行 Handler 或业务 SQL；管理权限及归属校验是后续实现，当前授权钩子仍默认拒绝具名权限。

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

## MODIFIED Requirements

### Requirement: Access Token 接入认证中间件
生产认证后端 MUST 在现有 Authentication 阶段验证 Bearer Access Token；验证失败时 MUST 不构造主体、不执行 User 状态校验、租户解析、主体限流、Authorization 或 Handler。Token 验证成功后 MUST 先从数据库确认全局 User 存在且为 `active`；User 校验通过前 MUST 不解析 `X-Tenant-ID`。`Tenant` 策略随后解析租户选择并校验 Tenant/Member 关系，再执行主体限流、授权与 Handler；客户端自定义身份 Header、`X-Tenant-ID` 或 Refresh Token 均不得替代有效 Access Token、active User 或有效成员关系。

#### Scenario: 伪造令牌无副作用
- **WHEN** 客户端以伪造 Access Token、有效 Refresh Token、过期 Access Token 或自定义身份 Header 访问受保护路由
- **THEN** Handler 不执行、数据库无业务写入，响应为带可信 request_id 的 401 和 `WWW-Authenticate: Bearer`

#### Scenario: 已验证主体仍受后续检查
- **WHEN** 客户端使用有效 Access Token 访问受保护路由
- **THEN** Token 验签成功后仍先校验全局 User 状态，再按路由策略执行租户选择、Tenant/Member 解析、主体限流、归属与策略检查以及路由权限授权，令牌本身不跳过任何检查

#### Scenario: 成员状态实时影响租户上下文
- **WHEN** 用户的成员关系或租户随后变为 disabled/removed，用户再使用尚未过期的 Access Token 发起租户请求
- **THEN** 成员解析在 Handler 前拒绝且不构造 TenantContext，客户端 Header 不能绕过；正在执行的其他请求不声称被即时撤销

#### Scenario: User 禁用先于租户格式校验
- **WHEN** 持有有效 Access Token 的用户已被 disabled，并携带格式非法的 `X-Tenant-ID` 发起 `Tenant` 策略请求
- **THEN** 在解析该 Header 前返回 403 `TENANT.ACCESS_DENIED`，不执行 Tenant/Member 查询、授权或 Handler，也不返回 Header 格式错误 400
