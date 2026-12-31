# trusted-request-context Specification

## Purpose

定义入站请求建立可信上下文的完整契约：服务端签发的 Access Token 承载用户身份与租户作用域，Security 中间件在验证令牌合法且未过期后提取该作用域，逐级校验用户、租户与成员关系，构造不可由客户端伪造的请求上下文，并在完整可信上下文下才允许执行业务操作。

## Requirements

### Requirement: 令牌承载身份与租户作用域
Access Token MUST 在声明中承载用户标识；租户作用域存在时 MUST 在声明中承载 `tenant_id`。租户作用域 MUST 由服务端在签发时根据 active 成员关系确定，MUST NOT 由客户端在任何受保护请求的 Header、查询参数或业务请求体中指定或覆盖。统一登录 MUST 签发不含租户作用域的令牌；客户端只能调用 `Authenticated` 路由 `POST /api/v1/auth/switch-tenant` 请求目标租户，由服务端校验 active 租户与唯一 active 成员关系后换发带目标租户作用域的新 Token 对。无租户作用域的令牌 MUST 仍可用于不要求租户作用域的路由，但访问 `Tenant` 策略路由 MUST 被拒绝。

#### Scenario: 切换租户后签发带租户作用域的令牌
- **WHEN** 已认证用户在某个 active 租户下存在唯一 active 成员关系，并调用切换租户端点选择该租户
- **THEN** 服务端为该用户签发携带该用户标识与目标租户标识的新 Access Token 与 Refresh Token，同一用户切换不同租户后签发的令牌携带不同租户作用域

#### Scenario: 统一登录签发无作用域令牌
- **WHEN** 用户完成统一登录，不论其是否存在 active 租户成员关系
- **THEN** Access Token 不含租户作用域，响应中的 `auth_context.tenants` 列出其全部 active 可切换租户（无则为空）；该令牌访问要求租户作用域的路由时被拒绝，访问 `Authenticated` 切换端点时允许继续校验目标成员关系

### Requirement: 令牌提取门禁
Security 中间件 MUST 在验证令牌签名合法、用途正确且未过期之后，从令牌中提取用户标识与租户作用域，再进入后续校验。提取失败、声明缺失或格式非法 MUST 在用户、租户与成员校验之前拒绝，MUST NOT 构造任何主体或租户上下文。

#### Scenario: 提取阶段先于业务校验
- **WHEN** 客户端携带签名有效但声明缺少租户作用域格式的令牌访问受保护路由
- **THEN** 请求在提取阶段被拒绝，不查询用户、租户或成员关系，不构造 `TenantContext`，Handler 与业务 SQL 均不执行

#### Scenario: 过期令牌不进入提取
- **WHEN** 客户端携带已过期或签名无效的令牌访问受保护路由
- **THEN** 请求在令牌验证阶段被拒绝，不进入提取与后续校验，Handler 与业务 SQL 均不执行

### Requirement: 逐级主体租户成员校验
提取成功后，系统 MUST 依次校验全局用户为 `active`、令牌携带的目标租户为 `active`、该用户在该租户下存在唯一 `active` 成员关系。任一环节失败 MUST 停止后续阶段，MUST NOT 构造租户上下文，MUST NOT 执行 Handler 或业务 SQL。

#### Scenario: 完整可信上下文链路
- **WHEN** 客户端携带携带有效租户作用域的令牌发起租户路由请求，且用户、租户与成员关系均为 `active`
- **THEN** 服务端按顺序完成校验，构造包含可信用户标识、租户标识与成员标识的租户上下文，授权通过后执行 Handler 与以该租户标识限定的业务 SQL

#### Scenario: 成员状态失效阻断租户上下文
- **WHEN** 令牌携带的租户作用域有效，但该用户的成员关系已变为 `disabled` 或 `removed`
- **THEN** 在成员校验阶段被拒绝，不构造租户上下文，不执行 Handler 或业务 SQL，客户端输入无法绕过该判定

#### Scenario: 租户被停用阻断租户上下文
- **WHEN** 令牌携带的租户作用域对应租户已被停用
- **THEN** 在租户校验阶段被拒绝，不构造租户上下文，不执行 Handler 或业务 SQL

### Requirement: 租户作用域唯一来源
受保护请求的租户作用域 MUST 只来自令牌，MUST NOT 来自请求 Header、查询参数或请求体。客户端提供的租户输入 MUST NOT 扩大、缩小或替换令牌携带的租户作用域，也 MUST NOT 改变校验结果。

#### Scenario: 客户端租户输入不改变作用域
- **WHEN** 客户端携带租户 A 作用域的令牌访问租户路由，同时在 Header、查询参数或请求体中提供租户 B 的标识
- **THEN** 服务端仍只使用令牌中的租户 A 建立租户上下文，租户 B 的输入被忽略且不产生 400 错误

#### Scenario: 跨租户令牌不可用于其他租户
- **WHEN** 客户端携带租户 A 作用域的令牌访问仅对租户 B 有效的成员或角色资源
- **THEN** 资源作用域校验拒绝该请求，不执行跨租户的业务 SQL，也不因平台身份而放行

### Requirement: 业务操作在可信上下文下执行
Handler 与业务逻辑 MUST 仅在完整可信上下文建立后执行，并 MUST 只使用上下文中的租户标识限定作用域。MUST NOT 依据请求输入构造或覆盖作用域，MUST NOT 在授权通过前产生任何业务副作用。

#### Scenario: 授权拒绝无业务副作用
- **WHEN** 可信租户上下文已构造，但路由权限或资源归属校验拒绝该请求
- **THEN** Handler 与业务 SQL 均不执行，数据库无写入，响应为统一错误信封

#### Scenario: 上下文在请求内有效
- **WHEN** 任一受保护请求完成
- **THEN** 用户标识、租户标识与成员标识仅在该请求内有效，响应与日志不接受客户端伪造值，也不跨请求复用

### Requirement: 平台主体独立于租户验证
平台管理员 MUST 经过与租户主体相同的入站流程：验证 Access Token 合法且未过期、提取 `user_id`、校验全局 User 为 `active`。其平台资格 MUST 由 active 平台角色独立判定，MUST NOT 要求令牌携带租户作用域，MUST NOT 要求任何租户成员关系，也 MUST NOT 构造 `TenantContext`。令牌携带的租户作用域 MUST NOT 授予、扩大或限制平台权限。

#### Scenario: 平台主体验证链路
- **WHEN** 具有 active 平台角色的用户携带不含租户作用域的有效 Access Token 访问 `Platform` 策略路由
- **THEN** 服务端依次完成令牌验证、全局用户 active 校验与 active 平台资格校验，构造平台主体并按平台域显式权限授权，不查询租户或成员关系，不构造 `TenantContext`

#### Scenario: 平台资格缺失被拒绝
- **WHEN** 有效 Access Token 对应全局用户为 active，但没有任何 active 平台角色
- **THEN** 在平台资格阶段拒绝，不执行 Handler 或业务 SQL，令牌是否携带租户作用域不改变结果

#### Scenario: 平台身份不替代租户成员门禁
- **WHEN** 仅有平台角色与平台权限、但在目标租户没有 active 成员关系的用户访问 `/api/v1/tenant/*` 租户路由
- **THEN** 因缺少有效成员关系被拒绝，不构造 `TenantContext`，不进入 Handler

#### Scenario: 平台目标租户来自路径
- **WHEN** 平台主体调用作用于单个租户的 `Platform` 策略路由
- **THEN** 目标租户只来自路径中的显式 `tenant_id`，令牌携带的租户作用域不参与目标解析，也不扩大或缩小目标范围
