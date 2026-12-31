# request-security Specification

## Purpose

为所有 HTTP 请求提供默认拒绝且可验证的身份、租户与授权边界，避免客户端 Header 被当作可信身份。统一请求保护机制及错误路径，使未实现业务鉴权的工程底座仍具备明确的安全行为。

## Requirements

### Requirement: 路由显式安全声明
每条路由 MUST 声明 Public、Authenticated、Platform、Tenant 或 Internal 策略；未声明路由不得开放，未注册权限、未知权限码或未配置可信授权后端 MUST 默认拒绝。Internal 不得仅凭路径或私网地址免认证。具名权限 MUST 使用权限目录中已注册的 `namespace:resource:action` 编码，缺失显式 allow 即拒绝。健康检查 MUST 显式为 Public，未匹配路由仍返回统一 404。

#### Scenario: 默认拒绝与无副作用
- **WHEN** 测试装配受保护或未声明策略的路由，并提供伪造 Bearer 与 X-Tenant-ID
- **THEN** 受保护路由拒绝且 Handler 不执行，未声明路由构建失败或不可访问，不产生业务副作用

### Requirement: 可信请求上下文
系统 MUST 在服务端完成身份校验后才能构造可信主体和租户上下文。上下文 MUST 仅存在于请求内，含 request_id、可选 trace_id、主体、租户、成员、会话、scope、client_ip、started_at；平台与租户主体必须可区分。`Tenant` 策略 MUST 仅在全局用户、租户和成员均为 `active` 时构造租户上下文，成员 ID MUST 来自唯一成员关系；租户作用域 MUST 只来自服务端签发的 Access Token，客户端请求 Header、查询参数或业务请求体不得直接提供或覆盖作用域，登录后只能通过 `POST /api/v1/auth/switch-tenant` 由服务端按 active 成员关系换发带目标作用域的令牌。普通业务不得直接构造可信主体或 TenantContext。

#### Scenario: 租户选择不等于授权
- **WHEN** 已验证用户选择不属于自己的租户，或全局用户、租户、成员任一为 disabled/removed，或未认证请求携带租户/主体 Header
- **THEN** 不生成可信 TenantContext，租户解析按拒绝处理、未认证按 401 处理，后续仓储与 Handler 均不执行

#### Scenario: 有效成员建立租户上下文
- **WHEN** 已认证的 active 全局用户选择自己唯一的 active 成员关系且租户为 active，并通过后续授权
- **THEN** 只在该请求内生成包含该 tenant_id、member_id 与用户身份的 TenantContext，响应和日志不得接受客户端伪造值

### Requirement: 中间件顺序及错误装饰
入站逻辑顺序 MUST 为 Request ID、Access Log、Panic Recovery、Trusted Proxy、Security Headers、CORS、Body Limit、Timeout、IP 限流、Authentication、Tenant Context、主体限流、Authorization、Handler。Access Log MUST 包裹 Recovery；全部正常及错误响应（含健康探针）MUST 含服务端生成的 UUID v7 Request ID、统一响应信封与必要安全 Header，回显输入不得覆盖可信 ID；健康探针不经过依赖型限流、认证或租户解析。

#### Scenario: 异常路径及实际顺序
- **WHEN** 测试正常、404、405、Panic、超时和过大 body 请求
- **THEN** 观测到声明的顺序，每个响应携带一致 UUID v7 Request ID、安全 Header 及统一成功/错误信封，Panic 响应不包含堆栈或敏感 payload

#### Scenario: 健康探针同样携带可信请求 ID
- **WHEN** 请求 `/health/live` 或 `/health/ready`
- **THEN** 响应生成独立 UUID v7 request_id 并写入统一信封与 x-request-id Header，不执行认证、租户解析或依赖型限流

### Requirement: 超时与请求体限制
普通请求默认 MUST 限时 30 秒，JSON body 最大 2 MiB；超时返回 504，超限返回 413。HTTP 取消不得被当作数据库副作用已回滚的保证。

#### Scenario: 已知与流式 body 超限
- **WHEN** Content-Length 声明超限或 chunked body 实际超过上限
- **THEN** 都返回 413 且不调用业务服务，不因仅检查声明长度而绕过限制

### Requirement: CORS 与可信代理
CORS MUST 默认不允许跨域，仅允许显式配置的来源、方法和 Header；有效预检 MUST 在业务鉴权前处理。client_ip MUST 默认取连接对端，只在明确可信代理链规则下解析转发头。生产 MUST 使用 HTTPS 与 HSTS；启用 Cookie 认证时 MUST 提供 CSRF 防护。

#### Scenario: 预检和代理伪造
- **WHEN** 允许来源发送预检，或不可信对端伪造 X-Forwarded-For
- **THEN** 预检按配置响应且不要求业务身份，伪造头不改变实际 client_ip，未允许来源不获得跨域许可

### Requirement: 有界限流
系统 MUST 在认证前按可信 client_ip 限流、认证后按主体限流，普通 API 默认每主体每秒 100 次；限流返回 429 和适当 Retry-After。内存实现 MUST 限制状态数量并清理过期项；多实例部署 MUST 明示其非全局保证。后续登录路由 MUST 增加账号与 IP 双维度限流。

#### Scenario: 限流隔离与恢复
- **WHEN** 某主体或 IP 耗尽额度，另一个主体或 IP 发起请求，随后窗口恢复
- **THEN** 超额者收到统一 429，其余请求不错误共享主体额度，窗口恢复后可继续访问且状态内存有界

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

### Requirement: 统一登录与租户切换门禁
统一登录 MUST 仅签发无租户作用域 Token，并返回 user、workspaces 与 defaultWorkspaceId 组成的 Workspace 模型；platform（PLATFORM）仅来自 active 平台角色，tenant:<id>（TENANT）仅来自 active 租户成员关系。`POST /api/v1/auth/switch-tenant` MUST 使用 `Authenticated` 策略，重新确认 active User、active 目标租户与唯一 active 成员后签发带目标租户作用域的新 Token 对；任一目标条件不满足 MUST 返回 403 `TENANT.ACCESS_DENIED`。

#### Scenario: 统一登录成功
- **WHEN** active 用户通过统一登录凭据校验
- **THEN** 返回无租户作用域 Token 与基于当前 active 关系的 Workspace 模型，不自动绑定租户

#### Scenario: 租户切换成功
- **WHEN** 已认证 active 用户选择具有唯一 active 成员关系的 active 目标租户
- **THEN** 签发携带目标租户作用域的新 Access Token 与 Refresh Token，并返回最新 Workspace 模型

#### Scenario: 租户切换被拒绝
- **WHEN** 目标租户不存在、非 active，或用户没有唯一 active 成员关系
- **THEN** 不签发目标作用域 Token，返回 403 `TENANT.ACCESS_DENIED`，不泄露具体失败原因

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

### Requirement: 登录限流使用可信网络身份
登录专用限流 MUST 使用现有 Trusted Proxy 解析后的 `RequestContext.client_ip`，不得直接信任 `X-Forwarded-For`。账号维度 MUST 使用与用户表一致的规范化 username；限流状态 MUST 有容量上限、清理过期项，并明确仅提供单实例内存保证。

#### Scenario: 不可信转发头不能切换额度
- **WHEN** 非可信对端伪造不同的 `X-Forwarded-For` 并重复登录
- **THEN** 请求仍归入同一可信 client_ip 额度，达到阈值后返回 429

#### Scenario: 状态有界与多实例边界
- **WHEN** 唯一 username 或 IP 键持续增加并超过配置容量，或同一 Refresh/登录凭证被发送到两个实例
- **THEN** 实例不无限增长内存并在容量耗尽时保持限流拒绝，文档明确额度不跨实例共享

### Requirement: 平台与租户路由授权入口隔离
`Platform` 路由 MUST 只在 active 全局用户具有可信平台资格并取得平台域显式权限时放行，绝不构造 `TenantContext`；`Tenant` 路由 MUST 独立执行成员解析和租户域授权。平台资格、平台权限、普通登录 Token 或 `X-Tenant-ID` MUST NOT 替代租户成员检查，平台主体也不得通过普通租户路由获得租户域角色。

#### Scenario: 平台主体调用租户端点
- **WHEN** 仅有平台角色和平台权限的用户在无 active 成员关系时携带 `X-Tenant-ID` 调用 `/api/v1/tenant/*`
- **THEN** 在成员解析阶段拒绝，不构造 `TenantContext`，不进入 Handler，也不因存在平台权限而授予租户域权限

#### Scenario: 平台目标租户由路径确定
- **WHEN** 平台主体调用作用于单个租户的 `/api/v1/platform/*` 或 `/api/v1/tenants/{tenant_id}/...` 操作
- **THEN** 目标只来自经验证的路径 `tenant_id`，并同时要求对应平台权限；`X-Tenant-ID` 和请求体不得替换或合并目标范围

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
