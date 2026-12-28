# 身份认证

身份认证提供账号 password 登录、JWT 签发、Refresh Token 换取 Access Token，以及受保护路由的 Bearer Access Token 验证。认证只使用全局用户的规范化 `username`，不使用 email；凭据验证继续由 `user_credentials` 中的独立 Argon2 验证器完成。

## 登录

`POST /api/v1/auth/login` 是 Public 路由，请求只接受 `username` 和 password 字段：

```sh
curl --fail-with-body http://127.0.0.1:8080/api/v1/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"username":"alice","password":"<correct-password>"}'
```

成功返回 200，Token 只出现在响应体中：

```json
{
  "data": {
    "token_type": "Bearer",
    "access_token": "<signed-access-jwt>",
    "expires_in": 86400,
    "refresh_token": "<signed-refresh-jwt>",
    "refresh_expires_in": 1296000
  },
  "request_id": "<uuid-v7>"
}
```

`username` 按用户创建规则执行 trim 和小写化。账号不存在、无 password 凭据、password 错误、email 被当作 username 或用户为 `disabled` 时，统一返回 401 `AUTH.INVALID_CREDENTIALS` 与 `WWW-Authenticate: Bearer`，不泄露账号状态。每次候选认证都执行等价的 Argon2 验证路径。

## 使用 Access Token

Access Token 只在受保护业务路由的 Header 中使用：

```sh
curl -i http://127.0.0.1:8080/api/v1/users \
  -H 'Authorization: Bearer <signed-access-jwt>'
```

缺少、格式错误、签名错误、过期、issuer/audience 不符或使用 Refresh Token 时，Authentication 阶段返回 401 `AUTH.AUTHENTICATION_REQUIRED`，Handler 不执行。有效 Access Token 只建立普通 `Authenticated` 用户身份，不自动授予 Platform、Tenant、Internal 或具名权限；当前用户和凭据路由均为 Platform 策略，所以仅携带登录 Access Token 访问上述示例仍返回 403 `AUTH.PERMISSION_DENIED`，需由独立授权后端授予相应权限。

## 刷新

`POST /api/v1/auth/refresh` 是 Public 路由，只接受 `refresh_token`：

```sh
curl --fail-with-body http://127.0.0.1:8080/api/v1/auth/refresh \
  -H 'Content-Type: application/json' \
  -d '{"refresh_token":"<signed-refresh-jwt>"}'
```

成功返回 200，仅包含新的 Access Token：

```json
{
  "data": {
    "token_type": "Bearer",
    "access_token": "<new-signed-access-jwt>",
    "expires_in": 86400
  },
  "request_id": "<uuid-v7>"
}
```

刷新时重新确认用户仍为 `active`。过期、篡改、格式错误、Access Token 冒充、未知或停用用户均返回 401 `AUTH.INVALID_REFRESH_TOKEN`，不区分内部失败原因。原 Refresh Token 不被消费或轮换，可在 15 天有效期内重复换取新的 Access Token。

## 声明与有效期

两个 Token 均是由 `jsonwebtoken` 库签发和验证的 HS256 JWT。验证固定算法、issuer、audience 和过期时间，不读取调用者传入的算法偏好。

| 字段 | Access Token | Refresh Token |
|---|---|---|
| `iss` | `iam-api` | `iam-api` |
| `aud` | `iam-api` | `iam-refresh` |
| `sub` | 用户正 Snowflake ID 十进制字符串 | 同左 |
| `jti` | 单次签发唯一 UUID | 同左 |
| `token_type` | `access` | `refresh` |
| TTL | 86400 秒（1 天） | 1296000 秒（15 天） |

Token 不包含 email、display_name、password、验证器或其他资料。成功响应由全局安全 Header 标记 `Cache-Control: no-store`。

## 限流

登录在数据库查询和 Argon2 前执行两个独立的内存固定窗口额度：

- 规范化 username：每 60 秒 10 次。
- 现有 Trusted Proxy 解析后的可信 `client_ip`：每 60 秒 30 次。

任一碗桶耗尽都返回 429 `COMMON.RATE_LIMITED` 和 `Retry-After`。已存在和不存在账号使用相同规则，不可信 `X-Forwarded-For` 不能切换 IP 额度。状态容量受 `http.rate_limit_capacity` 限制，过期项会被清理，容量耗尽时默认拒绝。额度按进程实例计数，不适配多实例全局配额。

## 配置与安全边界

`auth.jwt_secret` 必须通过 `APP_AUTH__JWT_SECRET` 或只读配置注入，原始长度为至少 32 字节；生成方式和配置优先级见 [配置与命令](configuration.md)。密钥在启动前校验，不进入默认配置、日志、Problem Details、审计或公开 DTO。更换密钥会使所有已签发 Token 失效，多实例必须共享同一密钥。

当前没有注册、邮箱登录、Cookie 会话、登出、Refresh Token 轮换或服务端撤销。Access Token 是自包含凭证，验证时不查询用户状态：停用用户不能再次登录或刷新，但此前签发的 Access Token 在最多 1 天内仍可能通过认证。若需要即时停用、改密失效或登出，必须另行设计撤销或版本状态，不能把当前 JWT 行为描述为即时失效。
