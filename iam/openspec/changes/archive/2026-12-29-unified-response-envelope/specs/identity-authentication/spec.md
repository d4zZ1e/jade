# Spec Delta

## MODIFIED Requirements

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
