# Spec Delta

## MODIFIED Requirements

### Requirement: 租户隔离执行流程
`Tenant` 策略请求 MUST 按以下顺序执行：验证 Access Token 合法且未过期、提取令牌中的 `user_id` 与 `tenant_id`、校验全局 User 为 `active`、校验目标 Tenant 为 `active`、校验存在唯一 `active` 成员、构造可信 `TenantContext`、执行既有主体限流、调用授权钩子，最后进入 Handler。其他受保护策略 MUST 在 Token 验证后校验全局 User，再按自身策略建立主体且不构造 `TenantContext`。任一前置门禁失败 MUST 停止后续阶段且不执行 Handler 或业务 SQL；授权钩子 MUST 在可信域上执行 allow-only 权限决定，缺显式授权即拒绝，资源归属 MUST 在业务效果前从可信数据库校验且不得被角色权限放宽。

#### Scenario: 完整隔离链路
- **WHEN** 持有携带租户作用域的有效 Access Token 的 active 用户，其目标租户为 active 且成员关系有效，并通过授权
- **THEN** 服务端按顺序构造包含可信 `user_id`、`tenant_id` 与 `member_id` 的 `TenantContext`，仅在授权通过后执行 Handler 和以该 `tenant_id` 限定的业务 SQL

#### Scenario: User 状态校验先于租户解析
- **WHEN** Access Token 签名与用途有效，但对应全局用户不存在或为 disabled
- **THEN** 在 `Tenant` 策略下于租户与成员查询前返回 403 `TENANT.ACCESS_DENIED`，不查询 Tenant/Member 关系，不构造 `TenantContext`，也不执行 Handler 或业务 SQL

#### Scenario: 租户选择与 Tenant/Member 门禁
- **WHEN** 令牌缺少可解析的租户作用域，或其携带的租户作用域指向不存在或 disabled 租户，或该用户在该租户下的成员为 disabled/removed/不存在
- **THEN** 缺少作用域时返回 401 `AUTH.AUTHENTICATION_REQUIRED`；其余门禁失败返回 403 `TENANT.ACCESS_DENIED`，均不构造 `TenantContext`

#### Scenario: 授权先于业务 SQL
- **WHEN** 可信 `TenantContext` 已构造但路由权限或后续归属校验拒绝
- **THEN** Handler 与业务 SQL 均不执行；授权通过后租户内 SQL 仍只能使用 `TenantContext.tenant_id`，不能被请求输入覆盖

#### Scenario: 非租户策略不解析选择 Header
- **WHEN** `Platform`、`Authenticated` 或 `Internal` 策略请求携带租户标识 Header
- **THEN** 该 Header 被忽略，路由继续按自身策略校验且不构造 `TenantContext`；`Platform` 仍使用路径中的显式租户目标

### Requirement: Access Token 接入认证中间件
生产认证后端 MUST 在现有 Authentication 阶段验证 Bearer Access Token；验证失败时 MUST 不构造主体、不执行 User 状态校验、租户与成员校验、主体限流、Authorization 或 Handler。Token 验证成功后 MUST 从令牌提取用户标识与租户作用域，再先从数据库确认全局 User 存在且为 `active`；User 校验通过前 MUST 不查询 Tenant/Member 关系。`Tenant` 策略随后校验令牌携带租户与 Member 关系，再执行主体限流、授权与 Handler；客户端自定义身份 Header、客户端提供的租户标识或 Refresh Token 均不得替代有效 Access Token、active User 或有效成员关系。

#### Scenario: 伪造令牌无副作用
- **WHEN** 客户端以伪造 Access Token、有效 Refresh Token、过期 Access Token 或自定义身份 Header 访问受保护路由
- **THEN** Handler 不执行、数据库无业务写入，响应为带可信 request_id 的 401 和 `WWW-Authenticate: Bearer`

#### Scenario: 已验证主体仍受后续检查
- **WHEN** 客户端使用有效 Access Token 访问受保护路由
- **THEN** Token 验签成功后仍先提取作用域，再校验全局 User 状态，然后按路由策略执行租户与成员校验、主体限流、归属与策略检查以及路由权限授权，令牌本身不跳过任何检查

#### Scenario: 成员状态实时影响租户上下文
- **WHEN** 用户的成员关系或租户随后变为 disabled/removed，用户再使用尚未过期的 Access Token 发起租户请求
- **THEN** 成员解析在 Handler 前拒绝且不构造 TenantContext，客户端输入不能绕过；正在执行的其他请求不声称被即时撤销

#### Scenario: User 禁用先于租户格式校验
- **WHEN** 持有有效 Access Token 的用户已被 disabled
- **THEN** 在租户与成员查询前返回 403 `TENANT.ACCESS_DENIED`，不执行 Tenant/Member 查询、授权或 Handler；客户端提供的租户输入被忽略，不产生格式错误响应

## ADDED Requirements

### Requirement: 移除客户端租户选择语义
系统 MUST NOT 使用请求 Header、查询参数或请求体中的租户标识确定请求作用域。`X-Tenant-ID` Header MUST 被忽略且 MUST NOT 影响路由校验结果，也 MUST NOT 因格式非法返回 400 `COMMON.BAD_REQUEST`。CORS 允许的 Header 列表 MUST 移除 `X-Tenant-ID`。

#### Scenario: 非法租户 Header 不再产生错误
- **WHEN** 客户端向任意策略路由发送格式非法的 `X-Tenant-ID` Header
- **THEN** 请求不因该 Header 返回 400，路由按自身策略正常校验，租户作用域仍只来自令牌

#### Scenario: 租户 Header 不影响平台目标
- **WHEN** 平台主体向作用于单个租户的路径发起请求并同时携带 `X-Tenant-ID`
- **THEN** 目标租户只来自路径中的 `tenant_id`，该 Header 不扩大或替换目标范围

### Requirement: 令牌作用域缺失时的策略行为
不含租户作用域的 Access Token MUST 仍可用于 `Platform`、`Authenticated` 与 `Internal` 策略路由的校验流程，MUST NOT 构造 `TenantContext`。`Platform` 策略 MUST 继续以 active 平台资格与平台域显式权限为准，令牌是否携带租户作用域 MUST NOT 改变该判定。`Tenant` 策略 MUST 要求令牌携带租户作用域，缺失时拒绝且不执行 Tenant/Member 查询。

#### Scenario: 无作用域令牌访问非租户路由
- **WHEN** 客户端使用不含租户作用域但签名有效的 Access Token 访问 `Authenticated` 策略路由
- **THEN** 请求按该策略正常校验并可在授权通过后进入 Handler，且不构造 `TenantContext`

#### Scenario: 无作用域令牌访问平台路由
- **WHEN** 具有 active 平台资格的客户端使用不含租户作用域但签名有效的 Access Token 访问 `Platform` 策略路由
- **THEN** 请求按令牌验证、全局用户 active、平台资格与平台域显式权限依次校验，授权通过后进入 Handler，不查询租户或成员关系，也不构造 `TenantContext`

#### Scenario: 无作用域令牌访问租户路由
- **WHEN** 客户端使用不含租户作用域但签名有效的 Access Token 访问 `Tenant` 策略路由
- **THEN** 请求被拒绝，不查询 Tenant/Member 关系，不构造 `TenantContext`，不执行 Handler 或业务 SQL
