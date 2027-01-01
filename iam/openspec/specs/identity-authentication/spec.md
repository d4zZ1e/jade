# identity-authentication Specification

## Purpose

为全局用户提供基于账号与 password 的统一登录、Workspace 模型、租户切换和 JWT Token 生命周期，使客户端能够取得短期 Access Token 与长期 Refresh Token、识别平台管理员与租户工作区及其菜单范围，并在不信任客户端声明的前提下建立可信用户身份。

## Requirements

### Requirement: 账号 password 登录
`POST /api/v1/auth/login` MUST 为统一登录入口与 Public 路由，请求 DTO MUST 只接受 `username` 与 password 并拒绝未知字段，MUST NOT 接受 `tenant_id`。系统 MUST 按现有用户规则规范化 username，并且仅在用户为 active 且独立存储的 password 验证器匹配时登录成功；邮箱不得作为账号登录。

#### Scenario: 有效凭据登录
- **WHEN** 已设置 password 的 active 用户提交仅大小写或首尾空白不同的 username 和正确 password
- **THEN** 请求通过规范化后的 username 验证成功并返回 200，不返回凭据哈希

#### Scenario: 邮箱不能替代 username
- **WHEN** 客户端只在 `username` 字段提交某用户的有效 email
- **THEN** 登录按未知账号失败，不签发 Token

#### Scenario: 统一登录拒绝租户选择字段
- **WHEN** 客户端在登录请求体中提交 `tenant_id`
- **THEN** 请求因未知字段返回 400 `COMMON.BAD_REQUEST`，不签发 Token

### Requirement: 登录失败不泄露账号状态
未知 username、缺失 password 凭据、错误 password 与 disabled 用户 MUST 返回相同的 401 `AUTH.INVALID_CREDENTIALS` 统一错误响应信封和 `WWW-Authenticate: Bearer`。响应与错误不得区分账号是否存在、是否停用或有无凭据，也不得在响应中返回内部失败细节。

#### Scenario: 统一失败响应
- **WHEN** 客户端分别以不存在账号、无凭据账号、错误 password 的账号及 disabled 账号执行同构登录请求
- **THEN** 四者的 HTTP 状态、code、message 与 data 相同（仅 request_id 各自独立），均不签发 Token

### Requirement: 登录签发一对 JWT 与 Workspace 模型
登录成功 MUST 在 HTTP 200 的统一响应信封 `{"code":200,"message":"success","data":...,"request_id":"<uuid-v7>"}` 中返回 `access_token`、`refresh_token`、`token_type: Bearer`、`expires_in: 86400`、`refresh_expires_in: 1296000`、`user`、`workspaces`、`defaultWorkspaceId` 与 `permissions`。两个 Token MUST 为用途不同的 JWT，且不得包含 email、display_name 或 password。统一登录签发的两个 Token MUST 均不含 `tenant_id` 租户作用域。

#### Scenario: 响应与有效期
- **WHEN** active 用户凭正确 password 登录
- **THEN** 返回 200、code 为 200、message 为 success 的统一信封，data 含两个不同的非空 Token、user、workspaces 与 defaultWorkspaceId，Access Token 在 86400 秒后到期，Refresh Token 在 1296000 秒后到期

#### Scenario: Token 响应可防护缓存
- **WHEN** 服务返回登录或刷新成功响应
- **THEN** 响应包含 `Cache-Control: no-store`，日志与响应错误不包含 Token 原值

#### Scenario: 统一登录不绑定租户
- **WHEN** 用户在一个或多个租户下有 active 成员关系并执行统一登录
- **THEN** 登录成功，签发的 Access Token 与 Refresh Token 均不含 `tenant_id` 租户作用域；defaultWorkspaceId 只是建议初始工作区，不改变令牌作用域

#### Scenario: 登录返回 Workspace 模型
- **WHEN** active 用户登录成功
- **THEN** `user` 包含字符串 `id` 与展示名称 `name`（优先 display_name，否则 username）；`workspaces` 与 `defaultWorkspaceId` 符合 Workspace 范围、排序和默认选择规则

#### Scenario: 平台管理员工作区不依赖租户成员
- **WHEN** 具有 active 平台角色但没有租户成员关系的用户登录
- **THEN** 登录成功，`workspaces` 只包含 `id: platform`、`scope: PLATFORM`、`name: 平台管理中心` 的项，`defaultWorkspaceId` 为 `platform`，两个 Token 均不含租户作用域

### Requirement: 登录与租户切换返回工作空间权限码快照
登录与 `switch-tenant` 成功响应 MUST 返回字符串数组 `permissions`，按字典序去重给出当前响应面向工作空间的有效权限码：登录响应 MUST 为平台工作空间的有效平台域权限码，没有 active 平台角色时为空数组；`switch-tenant` 响应 MUST 为目标租户工作空间的有效租户域权限码，MUST NOT 包含 `platform:*`。权限码 MUST 仅来源于 active 角色分配、active 角色、active `role_permissions` 授权、active 权限与 active 资源，且资源 scope MUST 与工作空间一致；停用或跨域授权 MUST NOT 出现在结果中。`permissions` 只是响应时点的菜单提示快照，MUST NOT 作为授权依据。

#### Scenario: 平台工作空间权限码
- **WHEN** active 用户通过一个 active 平台角色获得 `platform:tenant:read` 与 `platform:user:read` 授权并登录
- **THEN** 登录响应 `data.permissions` 为 `["platform:tenant:read","platform:user:read"]`

#### Scenario: 租户工作空间权限码
- **GIVEN** 用户是某 active 租户的 active 成员且被分配该租户的 `tenant_admin` 角色
- **WHEN** 用户成功调用 `switch-tenant` 切换到该租户
- **THEN** 响应 `data.permissions` 为该租户 active 租户域权限码的字典序列表，且不包含任何 `platform:` 权限码

#### Scenario: 没有授权或授权失效
- **WHEN** 用户没有任何 active 角色、平台角色被停用，或角色未绑定任何有效权限
- **THEN** 对应响应的 `data.permissions` 为空数组，不返回错误

### Requirement: JWT 声明与用途隔离
每个 JWT MUST 包含 `iss`、`aud`、`sub`、`jti`、`iat`、`exp` 和 `token_type`。`sub` MUST 是正 Snowflake ID 的十进制字符串，`jti` MUST 在单次签发内唯一。Access Token 的 `token_type` 为 `access` 且 `aud` 为 `iam-api`；Refresh Token 的 `token_type` 为 `refresh` 且 `aud` 为 `iam-refresh`。统一登录签发的两种 Token MUST NOT 携带 `tenant_id` 声明；租户切换成功后签发的两种 Token MUST 均携带目标租户的 `tenant_id` 声明，其值 MUST 是正 Snowflake ID 的十进制字符串且同一对 Token 一致。Refresh Token 携带该声明 MUST NOT 使其可用于受保护路由。

#### Scenario: 声明完整性
- **WHEN** 解码一次成功登录返回的两个 JWT
- **THEN** 两者拥有相同 `iss` 和用户 `sub`，具有不同用途、受众与 `jti`，且 `exp - iat` 分别为 86400 与 1296000 秒

#### Scenario: 租户作用域声明的用途隔离
- **WHEN** 比较 Access Token 与 Refresh Token 的声明
- **THEN** 两者的 `tenant_id` 一致（统一登录时同时不存在），用途、受众与 `jti` 仍不同，Refresh Token 不能作为 Access Token 使用

### Requirement: Refresh Token 换取 Access Token
`POST /api/v1/auth/refresh` MUST 为 Public 路由，只接受 `refresh_token`。系统 MUST 校验其为签名有效的 Refresh Token 且对应用户仍为 active，成功后仅签发新的 86400 秒 Access Token；原 Refresh Token MUST 保持可用直至自身到期，不轮换也不被消费。刷新 MUST NOT 接受客户端指定租户；签发的 Access Token MUST 沿用该 Refresh Token 携带的租户作用域（存在时）。

#### Scenario: 刷新及重复使用
- **WHEN** 客户端用同一有效 Refresh Token 连续调用刷新端点两次
- **THEN** 两次均返回 200 和新的 Access Token，不返回新的 Refresh Token，原 Refresh Token 仍可再次使用

#### Scenario: 无效或不可刷新 Token
- **WHEN** 客户端提交过期、签名错误、格式错误、Access Token、未知用户或 disabled 用户的 Refresh Token
- **THEN** 均返回 401 `AUTH.INVALID_REFRESH_TOKEN`，不签发 Access Token，也不以错误内容区分失败原因

#### Scenario: 刷新不接受客户端租户输入
- **WHEN** 客户端在刷新请求体提交 `tenant_id`，或在 Header 中提交租户标识
- **THEN** 请求体中的未知字段返回 400 `COMMON.BAD_REQUEST`，Header 中的租户标识被忽略；签发的 Access Token 租户作用域只沿用 Refresh Token 携带的值

### Requirement: Access Token 认证边界
受保护路由 MUST 仅从长度受限的 `Authorization: Bearer <access_token>` 接受 Access Token。系统 MUST 固定校验签发方、Access 受众、签名、时间与 `token_type: access`；验签成功只产生候选用户 ID 与候选租户作用域，不得直接等同于 active 主体。系统 MUST 在构造主体、校验租户或执行租户业务 SQL 前从数据库确认该全局 User 存在且为 active；有效 Refresh Token MUST 不能作为 Access Token 使用。

#### Scenario: Access Token 与 Refresh Token 不可混用
- **WHEN** 客户端分别以有效 Access Token、有效 Refresh Token、过期 Access Token 和伪造签名令牌访问受保护路由
- **THEN** 仅 Access Token 通过令牌校验，其余请求在 Handler 前返回 401 `AUTH.AUTHENTICATION_REQUIRED`

#### Scenario: 禁用用户的有效 Token 不能建立主体
- **WHEN** 客户端使用签名与有效期均正确、但对应全局用户已 disabled 或不存在的 Access Token 访问受保护路由
- **THEN** 请求在构造主体和执行租户校验前被拒绝，不生成 `TenantContext`，不执行 Handler 或业务 SQL

#### Scenario: JWT 不授予额外主体权限
- **WHEN** 持有效 Access Token 的普通用户访问 Platform、Tenant 或 Internal 策略路由
- **THEN** 登录颁发本身不产生平台、租户或内部权限，缺少独立授权依据时继续返回 403

#### Scenario: 令牌携带租户作用域
- **WHEN** 验签通过的 Access Token 携带 `tenant_id` 声明
- **THEN** 该声明作为候选租户作用域进入后续租户与成员校验，不直接等同于可信租户上下文

### Requirement: 认证限流与隔离状态
登录 MUST 在查询账号和验证 password 前同时执行按规范化 username 与可信 `client_ip` 的有界内存限流，任一碗桶超过每分钟 10 次账号额度或 30 次 IP 额度 MUST 返回 429。所有账号存在性与状态 MUST 使用相同计数规则，状态容量有上限且过期项可清理。

#### Scenario: 双维度限流
- **WHEN** 同一 username 在一分钟内第十一次尝试登录，或同一可信客户端 IP 在一分钟内第三十一次尝试登录
- **THEN** 超限请求在 Argon2 与数据库查询前返回 429 和 `Retry-After`

#### Scenario: 不存在账号不绕过限流
- **WHEN** 客户端反复以不存在和已存在的 username 发起登录
- **THEN** 两类请求均消耗账号与 IP 两个维度，不因账号不存在而获得更高额度

### Requirement: 认证材料保护
JWT Secret、Access Token、Refresh Token、原始 password 与凭据验证器 MUST NOT 出现在日志、审计、Panic、错误或除成功 Token/刷新响应外的任何响应中。认证失败 MUST 只记录脱敏事件；Token 和密钥类型 MUST 避免意外调试输出。

#### Scenario: 敏感哨兵扫描
- **WHEN** 使用唯一哨兵作为 JWT Secret、password 和 Token 覆盖登录成功、登录失败、刷新成功、刷新失败与受保护路由拒绝
- **THEN** 除协议要求的成功 Token 响应字段外，日志、错误、审计和其余响应均不含哨兵

### Requirement: Workspace 模型与租户切换
统一登录 MUST NOT 接受租户选择。`workspaces` MUST 先列 active 平台管理员的 `platform`（`scope: PLATFORM`）工作区，再按租户 ID 升序列 active 租户成员的 `tenant:<id>`（`scope: TENANT`、`tenantId: <id>`）工作区且不重复；`scope` 只用于客户端区分菜单，不授予权限。`defaultWorkspaceId` MUST 在存在租户工作区时取首个 `tenant:<id>`，否则平台工作区 `platform`，均无时为 `null`。租户作用域 MUST 通过 `POST /api/v1/auth/switch-tenant` 选择，成功后返回最新 Workspace 模型。

#### Scenario: 切换租户成功
- **WHEN** 已认证的 active 用户提交其具有 active 成员关系的 active 目标 `tenant_id`
- **THEN** 返回 200，签发均携带目标租户 `tenant_id` 声明的新 Access Token 与 Refresh Token，`defaultWorkspaceId` 为目标 `tenant:<id>`，`user` 与 `workspaces` 保持当前完整列表；原 Token 不被撤销但作用域不变

#### Scenario: 切换租户目标不可用
- **WHEN** 目标 `tenant_id` 不存在、已停用，或该用户的成员关系不存在、为 disabled 或 removed
- **THEN** 返回 403 `TENANT.ACCESS_DENIED`，不签发携带该租户作用域的令牌，且不泄露成员关系的具体失败原因

#### Scenario: 切换租户请求校验
- **WHEN** 未认证用户调用切换端点，或已认证用户提交格式非法的 `tenant_id` 或未知字段
- **THEN** 未认证返回 401 `AUTH.AUTHENTICATION_REQUIRED`；字段格式非法或未知字段返回 400 `COMMON.BAD_REQUEST`

#### Scenario: 平台管理员无租户成员关系仍可登录
- **WHEN** 具有 active 平台角色的用户没有任何租户成员关系并登录
- **THEN** 登录成功，签发不含租户作用域的令牌，Workspace 模型包含 `platform` 且无 TENANT 工作区，该令牌可按 `Platform` 策略校验平台资格
