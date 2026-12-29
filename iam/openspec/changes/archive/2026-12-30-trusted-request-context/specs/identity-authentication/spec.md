# Spec Delta

## MODIFIED Requirements

### Requirement: 登录签发一对 JWT
登录成功 MUST 在 HTTP 200 的统一响应信封 `{"code":200,"message":"success","data":...,"request_id":"<uuid-v7>"}` 中返回 `access_token`、`refresh_token`、`token_type: Bearer`、`expires_in: 86400` 与 `refresh_expires_in: 1296000`。两个 Token MUST 为用途不同的 JWT，且不得包含 email、display_name 或 password。登录显式选择租户时，两个 Token MUST 携带同一租户作用域；未选择租户时，两个 Token MUST 均不含租户作用域。

#### Scenario: 响应与有效期
- **WHEN** active 用户凭正确 password 登录
- **THEN** 返回 200、code 为 200、message 为 success 的统一信封，data 含两个不同的非空 Token，Access Token 在 86400 秒后到期，Refresh Token 在 1296000 秒后到期

#### Scenario: Token 响应可防护缓存
- **WHEN** 服务返回登录或刷新成功响应
- **THEN** 响应包含 `Cache-Control: no-store`，日志与响应错误不包含 Token 原值

#### Scenario: 登录签发携带租户作用域
- **WHEN** 客户端在登录请求中提供其具有 active 成员关系的租户
- **THEN** 签发的 Access Token 与 Refresh Token 声明包含该租户作用域

#### Scenario: 登录未选择租户
- **WHEN** 客户端登录时未提供 `tenant_id`
- **THEN** 签发的 Access Token 与 Refresh Token 均不含租户作用域，登录成功且不自动绑定任何租户

### Requirement: JWT 声明与用途隔离
每个 JWT MUST 包含 `iss`、`aud`、`sub`、`jti`、`iat`、`exp` 和 `token_type`。`sub` MUST 是正 Snowflake ID 的十进制字符串，`jti` MUST 在单次签发内唯一。Access Token 的 `token_type` 为 `access` 且 `aud` 为 `iam-api`；Refresh Token 的 `token_type` 为 `refresh` 且 `aud` 为 `iam-refresh`。两种 Token MAY 携带 `tenant_id` 声明表示租户作用域，其值 MUST 是正 Snowflake ID 的十进制字符串；同一对 Token 的 `tenant_id` MUST 一致。Refresh Token 携带该声明 MUST NOT 使其可用于受保护路由。

#### Scenario: 声明完整性
- **WHEN** 解码一次成功登录返回的两个 JWT
- **THEN** 两者拥有相同 `iss` 和用户 `sub`，具有不同用途、受众与 `jti`，且 `exp - iat` 分别为 86400 与 1296000 秒

#### Scenario: 租户作用域声明的用途隔离
- **WHEN** 比较 Access Token 与 Refresh Token 的声明
- **THEN** 两者的 `tenant_id` 一致或同时不存在，用途、受众与 `jti` 仍不同，Refresh Token 不能作为 Access Token 使用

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

## ADDED Requirements

### Requirement: 登录期租户作用域确定
登录请求体 MAY 携带可选 `tenant_id` 用于选择登录租户。服务端 MUST 仅在该租户存在且为 `active`、且该用户在该租户下存在唯一 `active` 成员关系时签发携带该租户作用域的令牌。请求未提供 `tenant_id` 时，服务端 MUST 签发不含租户作用域的令牌，且 MUST NOT 自动选择、查询或绑定任何租户；平台管理员 MUST 无需任何租户成员关系即可登录。

#### Scenario: 指定租户登录
- **WHEN** 客户端提交 `tenant_id` 且该用户在对应 active 租户下存在唯一 active 成员关系
- **THEN** 签发的 Access Token 携带该租户作用域

#### Scenario: 指定租户不可用时拒绝签发作用域
- **WHEN** 客户端提交的 `tenant_id` 不存在、已停用，或该用户在该租户下没有 active 成员关系
- **THEN** 登录失败并返回统一错误信封，不签发携带该租户作用域的令牌，且不泄露成员关系的具体失败原因

#### Scenario: 未选择租户时不自动绑定
- **WHEN** 用户在一个或多个租户下有 active 成员关系，但登录请求未提供 `tenant_id`
- **THEN** 登录成功并签发不含租户作用域的令牌，不自动采用任何租户作用域

#### Scenario: 平台管理员无租户成员关系仍可登录
- **WHEN** 具有 active 平台角色的用户没有任何租户成员关系并登录
- **THEN** 登录成功并签发不含租户作用域的令牌，该令牌可按 `Platform` 策略校验平台资格
