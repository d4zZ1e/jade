# identity-authentication Specification

## Purpose

为全局用户提供基于账号与 password 的登录和 JWT Token 生命周期，使客户端能够取得短期 Access Token 与长期 Refresh Token，并在不信任客户端声明的前提下建立可信用户身份。

## Requirements

### Requirement: 账号 password 登录
`POST /api/v1/auth/login` MUST 为 Public 路由，仅接受 `username` 与 password 字段。系统 MUST 按现有用户规则规范化 username，并且仅在用户为 active 且独立存储的 password 验证器匹配时登录成功；邮箱不得作为账号登录。

#### Scenario: 有效凭据登录
- **WHEN** 已设置 password 的 active 用户提交仅大小写或首尾空白不同的 username 和正确 password
- **THEN** 请求通过规范化后的 username 验证成功并返回 200，不返回凭据哈希

#### Scenario: 邮箱不能替代 username
- **WHEN** 客户端只在 `username` 字段提交某用户的有效 email
- **THEN** 登录按未知账号失败，不签发 Token

### Requirement: 登录失败不泄露账号状态
未知 username、缺失 password 凭据、错误 password 与 disabled 用户 MUST 返回相同的 401 `AUTH.INVALID_CREDENTIALS` 统一错误响应信封和 `WWW-Authenticate: Bearer`。响应与错误不得区分账号是否存在、是否停用或有无凭据，也不得在响应中返回内部失败细节。

#### Scenario: 统一失败响应
- **WHEN** 客户端分别以不存在账号、无凭据账号、错误 password 的账号及 disabled 账号执行同构登录请求
- **THEN** 四者的 HTTP 状态、code、message 与 data 相同（仅 request_id 各自独立），均不签发 Token

### Requirement: 登录签发一对 JWT
登录成功 MUST 在 HTTP 200 的统一响应信封 `{"code":200,"message":"success","data":...,"request_id":"<uuid-v7>"}` 中返回 `access_token`、`refresh_token`、`token_type: Bearer`、`expires_in: 86400` 与 `refresh_expires_in: 1296000`。两个 Token MUST 为用途不同的 JWT，且不得包含 email、display_name 或 password。

#### Scenario: 响应与有效期
- **WHEN** active 用户凭正确 password 登录
- **THEN** 返回 200、code 为 200、message 为 success 的统一信封，data 含两个不同的非空 Token，Access Token 在 86400 秒后到期，Refresh Token 在 1296000 秒后到期

#### Scenario: Token 响应可防护缓存
- **WHEN** 服务返回登录或刷新成功响应
- **THEN** 响应包含 `Cache-Control: no-store`，日志与响应错误不包含 Token 原值

### Requirement: JWT 声明与用途隔离
每个 JWT MUST 包含 `iss`、`aud`、`sub`、`jti`、`iat`、`exp` 和 `token_type`。`sub` MUST 是正 Snowflake ID 的十进制字符串，`jti` MUST 在单次签发内唯一。Access Token 的 `token_type` 为 `access` 且 `aud` 为 `iam-api`；Refresh Token 的 `token_type` 为 `refresh` 且 `aud` 为 `iam-refresh`。

#### Scenario: 声明完整性
- **WHEN** 解码一次成功登录返回的两个 JWT
- **THEN** 两者拥有相同 `iss` 和用户 `sub`，具有不同用途、受众与 `jti`，且 `exp - iat` 分别为 86400 与 1296000 秒

### Requirement: Refresh Token 换取 Access Token
`POST /api/v1/auth/refresh` MUST 为 Public 路由，只接受 `refresh_token`。系统 MUST 校验其为签名有效的 Refresh Token 且对应用户仍为 active，成功后仅签发新的 86400 秒 Access Token；原 Refresh Token MUST 保持可用直至自身到期，不轮换也不被消费。

#### Scenario: 刷新及重复使用
- **WHEN** 客户端用同一有效 Refresh Token 连续调用刷新端点两次
- **THEN** 两次均返回 200 和新的 Access Token，不返回新的 Refresh Token，原 Refresh Token 仍可再次使用

#### Scenario: 无效或不可刷新 Token
- **WHEN** 客户端提交过期、签名错误、格式错误、Access Token、未知用户或 disabled 用户的 Refresh Token
- **THEN** 均返回 401 `AUTH.INVALID_REFRESH_TOKEN`，不签发 Access Token，也不以错误内容区分失败原因

### Requirement: Access Token 认证边界
受保护路由 MUST 仅从长度受限的 `Authorization: Bearer <access_token>` 接受 Access Token。系统 MUST 固定校验签发方、Access 受众、签名、时间与 `token_type: access`；验签成功只产生候选用户 ID，不得直接等同于 active 主体。系统 MUST 在构造主体、解析租户或执行租户业务 SQL 前从数据库确认该全局 User 存在且为 active；有效 Refresh Token MUST 不能作为 Access Token 使用。

#### Scenario: Access Token 与 Refresh Token 不可混用
- **WHEN** 客户端分别以有效 Access Token、有效 Refresh Token、过期 Access Token 和伪造签名令牌访问受保护路由
- **THEN** 仅 Access Token 通过令牌校验，其余请求在 Handler 前返回 401 `AUTH.AUTHENTICATION_REQUIRED`

#### Scenario: 禁用用户的有效 Token 不能建立主体
- **WHEN** 客户端使用签名与有效期均正确、但对应全局用户已 disabled 或不存在的 Access Token 访问受保护路由
- **THEN** 请求在构造主体和执行租户解析前被拒绝，不生成 `TenantContext`，不执行 Handler 或业务 SQL

#### Scenario: JWT 不授予额外主体权限
- **WHEN** 持有效 Access Token 的普通用户访问 Platform、Tenant 或 Internal 策略路由
- **THEN** 登录颁发本身不产生平台、租户或内部权限，缺少独立授权依据时继续返回 403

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
