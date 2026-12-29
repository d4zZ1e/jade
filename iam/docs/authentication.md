# 身份认证

身份认证提供账号 password 登录、JWT 签发、Refresh Token 换取 Access Token，以及受保护路由的 Bearer Access Token 验证。认证只使用全局用户的规范化 `username`，不使用 email；凭据验证继续由 `user_credentials` 中的独立 Argon2 验证器完成。

## 登录

`POST /api/v1/auth/login` 是 Public 路由，请求接受 `username`、password 与可选的 `tenant_id`：

```sh
curl --fail-with-body http://127.0.0.1:8080/api/v1/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"username":"alice","password":"<correct-password>"}'
```

需要以某个租户身份访问租户内接口时，显式给出 `tenant_id`：

```sh
curl --fail-with-body http://127.0.0.1:8080/api/v1/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"username":"alice","password":"<correct-password>","tenant_id":"<tenant-snowflake-id>"}'
```

租户作用域规则：

- 提供 `tenant_id` 时，服务端必须确认该租户为 `active` 且该用户在该租户下存在唯一 `active` 成员关系，才签发携带该租户作用域的 Access Token 与 Refresh Token；两者携带相同作用域。
- 未提供 `tenant_id` 时签发不含租户作用域的令牌，不自动选择、查询或绑定任何租户；一个用户拥有多个租户成员关系也不影响登录。
- 平台管理员无需任何租户成员关系即可登录，登录结果是不含租户作用域的令牌；平台资格在每次访问平台路由时现查 active 平台角色。
- `tenant_id` 格式非法返回 400 `COMMON.BAD_REQUEST`；租户不存在、已停用或缺少 active 成员关系时返回与账号失败一致的 401 `AUTH.INVALID_CREDENTIALS`，不泄露成员关系状态。
- 登录请求拒绝未知字段，因此不能提交 `refresh_token` 等多余字段。

租户作用域一旦签发即固定在该令牌上，跨租户访问需以目标租户重新登录换取令牌。

成功返回 200，Token 只出现在响应体中：

```json
{
  "code": 200,
  "message": "success",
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

缺少、格式错误、签名错误、过期、issuer/audience 不符或使用 Refresh Token 时，Authentication 阶段返回 401 `AUTH.AUTHENTICATION_REQUIRED`，不查询 User、不解析租户，Handler 不执行。验签成功只得到候选用户 ID 与可选租户作用域，不直接等同于 active 主体：受保护路由随后从数据库确认全局 User 存在且为 `active`；不存在或 disabled 时，`Tenant` 策略返回 403 `TENANT.ACCESS_DENIED`，`Platform`、`Authenticated` 与 `Internal` 策略返回 403 `AUTH.PERMISSION_DENIED`。User 校验通过后，`Tenant` 策略要求令牌携带租户作用域，缺失时在成员查询之前返回 401 `AUTH.AUTHENTICATION_REQUIRED`；作用域存在时再校验 active 租户与唯一 active 成员以建立可信 `TenantContext`。`Platform` 策略不依赖令牌的租户作用域，按 active 平台资格与平台域权限判定且不构造 `TenantContext`；`Authenticated` 与 `Internal` 策略同样不构造 `TenantContext`。主体限流与授权钩子在可信上下文构造之后执行，授权通过前不执行 Handler 或租户业务 SQL。

`X-Tenant-ID` 请求头已被移除并被忽略：携带该请求头不会改变作用域，也不会因格式非法返回 400。租户作用域只来自 Access Token 声明，客户端请求头、查询参数与请求体中的租户输入一律不参与作用域判定。

有效 Access Token 本身不自动授予 Platform、Tenant、Internal 或具名权限；令牌携带租户作用域同样不授予平台权限；用户和凭据等平台路由要求 active 平台角色资格，并由 `casbin-rs` 在 `platform` 域按 active 角色的显式权限并集执行 allow-only 决策，缺少显式 allow、未注册/停用权限或跨域权限均返回 403 `AUTH.PERMISSION_DENIED`，因此仅携带登录 Access Token 访问上述示例仍被拒绝。平台管理员不会自动成为租户成员或获得 `/api/v1/tenant/*` 的租户域权限；完整模型、角色管理与归属约束见 [统一授权体系](authorization.md)。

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
  "code": 200,
  "message": "success",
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

`auth.jwt_secret` 必须通过 `APP_AUTH__JWT_SECRET` 或只读配置注入，原始长度为至少 32 字节；生成方式和配置优先级见 [配置与命令](configuration.md)。密钥在启动前校验，不进入默认配置、日志、统一错误信封、审计或公开 DTO。更换密钥会使所有已签发 Token 失效，多实例必须共享同一密钥。

当前没有注册、邮箱登录、Cookie 会话、登出、Refresh Token 轮换或服务端撤销。Access Token 仍是无状态 JWT，服务端不维护撤销列表；验签本身不查询数据库，但每个受保护请求都会在认证后从数据库重新确认全局 User 仍为 active，`Tenant` 策略还会重新校验目标租户与唯一 active 成员。因此停用用户、禁用租户或移除成员后，已签发但未过期的 Access Token 会在后续受保护请求的 Handler 前被拒绝；已经在途的请求不会被中断。这仍不是对在途请求的即时撤销或全局 Token 吊销；若需要中断在途请求、改密失效或登出，必须另行设计撤销或版本状态。
