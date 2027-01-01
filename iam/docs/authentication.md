# 身份认证

身份认证提供统一账号 password 登录、Workspace 模型与工作空间权限码快照、租户切换、JWT 签发、Refresh Token 换取 Access Token，以及受保护路由的 Bearer Access Token 验证。认证只使用全局用户的规范化 `username`，不使用 email；凭据验证继续由 `user_credentials` 中的独立 Argon2 验证器完成。

## 登录

`POST /api/v1/auth/login` 是 Public 路由，是统一登录入口，请求只接受 `username` 与 password：

```sh
curl --fail-with-body http://127.0.0.1:8080/api/v1/auth/login \
  -H 'Content-Type: application/json' \
  -d '{"username":"alice","password":"<correct-password>"}'
```

统一登录规则：

- 登录成功后签发不含租户作用域的 Access Token 与 Refresh Token，不自动选择、查询或绑定任何租户；凭据正确的用户即使属于多个租户也只完成一次登录。
- 登录响应在 Token 字段外返回 Workspace 模型：`user`、`workspaces`、`defaultWorkspaceId` 与 `permissions`。`user` 提供字符串 `id` 和展示用 `name`；`name` 优先使用 `display_name`，未设置时回退到规范化 `username`，不返回邮箱或凭据信息。
- `workspaces` 是当前用户可见的工作区列表。存在 active 平台角色分配时，首项包含 `{"id":"platform","scope":"PLATFORM","name":"平台管理中心"}`，不携带 `tenantId`；每个具有 active 成员关系的 active 租户生成 `{"id":"tenant:<id>","scope":"TENANT","tenantId":"<id>","name":"<租户名称>"}`，按租户 ID 升序且不重复。普通租户用户不包含 `PLATFORM` 工作区。
- `defaultWorkspaceId` 是登录时建议进入的默认工作区：有租户工作区时取租户 ID 最小的 `tenant:<id>`；没有租户工作区但具有平台资格时为 `platform`；没有任何可见工作区时为 `null`。切换租户成功后，该字段为本次目标 `tenant:<id>`。
- `permissions` 是当前响应面向工作空间的有效权限码快照（字符串数组，按字典序去重）：登录响应为平台工作空间的有效平台域权限码，没有 active 平台角色时为空数组；`switch-tenant` 响应为目标租户工作空间的有效租户域权限码，不包含 `platform:*`。它只用于客户端菜单与页面直达提示，不是授权凭证：权限变更在下一次登录或 `switch-tenant` 时反映，受保护请求始终实时重新授权。
- Workspace 的 `scope` 用于客户端区分平台管理菜单与租户菜单，不替代后端授权。平台工作区来自 active 平台角色分配，租户工作区来自 active 租户成员关系；每次访问受保护路由仍会实时重新校验资格与权限，Workspace 上下文本身不授予任何权限。
- 登录请求拒绝未知字段；提交 `tenant_id` 会返回 400 `COMMON.BAD_REQUEST`，不再支持在登录时选择租户。

`username` 按用户创建规则执行 trim 和小写化。账号不存在、无 password 凭据、password 错误、email 被当作 username 或用户为 `disabled` 时，统一返回 401 `AUTH.INVALID_CREDENTIALS` 与 `WWW-Authenticate: Bearer`，不泄露账号状态。每次候选认证都执行等价的 Argon2 验证路径。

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
    "refresh_expires_in": 1296000,
    "user": {
      "id": "<user-snowflake-id>",
      "name": "alice"
    },
    "workspaces": [
      {
        "id": "tenant:<tenant-snowflake-id>",
        "scope": "TENANT",
        "tenantId": "<tenant-snowflake-id>",
        "name": "Default"
      }
    ],
    "defaultWorkspaceId": "tenant:<tenant-snowflake-id>",
    "permissions": []
  },
  "request_id": "<uuid-v7>"
}
```

## 切换租户

前端可从登录响应的 `workspaces` 中筛选 `scope` 为 `TENANT` 的项，并按各自的 `tenantId` 调用切换租户端点：

```sh
curl --fail-with-body http://127.0.0.1:8080/api/v1/auth/switch-tenant \
  -H 'Authorization: Bearer <signed-access-jwt>' \
  -H 'Content-Type: application/json' \
  -d '{"tenant_id":"<target-tenant-snowflake-id>"}'
```

`POST /api/v1/auth/switch-tenant` 是 `Authenticated` 路由，需要有效 Access Token 且对应全局 User 为 `active`；请求体只接受 `tenant_id` 并拒绝未知字段：

- 服务端重新确认目标租户为 `active` 且当前用户在该租户下存在唯一 `active` 成员关系，然后签发携带目标租户作用域的新 Access Token 与 Refresh Token；两者携带相同作用域。
- 成功响应与登录响应同形：返回新的 Token 信息、最新 Workspace 模型与目标租户工作空间的有效权限码，其中 `defaultWorkspaceId` 为目标 `tenant:<id>`，`permissions` 为该租户的 active 租户域权限码（不包含平台域权限，没有授权时为空数组），`user` 与 `workspaces` 仍反映当前用户及其全部可见工作区。
- 目标租户不存在、已停用，或成员关系为 `disabled`/`removed`/不存在时，统一返回 403 `TENANT.ACCESS_DENIED`，不泄露具体原因；切换路由本身不依赖原 Token 的租户作用域，因此可从统一登录的无作用域令牌直接调用，也可继续切换到其他租户。
- 缺少或无效 Access Token 返回 401 `AUTH.AUTHENTICATION_REQUIRED`；`tenant_id` 格式非法返回 400 `COMMON.BAD_REQUEST`。
- 切换不会撤销原 Token；原 Token 在自身到期前仍按原作用域有效。前端应在切换成功后原子替换本地保存的 Access Token、Refresh Token、到期时间与 Workspace 上下文。

权限码快照与受保护路由的授权求值使用相同口径：只统计 active 角色分配（平台域取 `platform_user_roles`，租户域取 `tenant_member_roles`）、active 角色、active `role_permissions` 授权、active 权限与 active 资源，且资源 scope 必须与工作空间一致（平台 `platform`、租户 `tenant`）。未分配角色、停用角色、停用权限、停用资源或跨域授权都不会产生权限码。刷新 Access Token 只返回新的令牌，不重新下发权限码；权限变更后由下一次登录或 `switch-tenant` 获取最新快照。

租户作用域一旦签发即固定在该令牌上；跨租户访问通过 `switch-tenant` 换发令牌，或在客户端重新执行统一登录。

## 使用 Access Token

Access Token 只在受保护业务路由的 Header 中使用：

```sh
curl -i http://127.0.0.1:8080/api/v1/users \
  -H 'Authorization: Bearer <signed-access-jwt>'
```

缺少、格式错误、签名错误、过期、issuer/audience 不符或使用 Refresh Token 时，Authentication 阶段返回 401 `AUTH.AUTHENTICATION_REQUIRED`，不查询 User、不解析租户，Handler 不执行。验签成功只得到候选用户 ID 与可选租户作用域，不直接等同于 active 主体：受保护路由随后从数据库确认全局 User 存在且为 `active`；不存在或 disabled 时，`Tenant` 策略返回 403 `TENANT.ACCESS_DENIED`，`Platform`、`Authenticated` 与 `Internal` 策略返回 403 `AUTH.PERMISSION_DENIED`。User 校验通过后，`Tenant` 策略要求令牌携带租户作用域，缺失时在成员查询之前返回 401 `AUTH.AUTHENTICATION_REQUIRED`，因此统一登录返回的无作用域令牌不能直接访问租户内接口，须先通过 `switch-tenant` 选择租户；作用域存在时再校验 active 租户与唯一 active 成员以建立可信 `TenantContext`。`Platform` 策略不依赖令牌的租户作用域，按 active 平台资格与平台域权限判定且不构造 `TenantContext`；`Authenticated`（包括 `switch-tenant`）与 `Internal` 策略同样不构造 `TenantContext`。主体限流与授权钩子在可信上下文构造之后执行，授权通过前不执行 Handler 或租户业务 SQL。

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

刷新时重新确认用户仍为 `active`，并沿用该 Refresh Token 携带的租户作用域（切换租户后签发的是带目标作用域的新 Refresh Token）；刷新请求不接受租户选择。过期、篡改、格式错误、Access Token 冒充、未知或停用用户均返回 401 `AUTH.INVALID_REFRESH_TOKEN`，不区分内部失败原因。原 Refresh Token 不被消费或轮换，可在 15 天有效期内重复换取新的 Access Token。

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

统一登录签发的 Token 不含 `tenant_id` 声明；`switch-tenant` 成功签发的同一对 Token 均包含相同的 `tenant_id` 声明。Token 不包含 email、display_name、password、验证器或其他资料。成功响应由全局安全 Header 标记 `Cache-Control: no-store`。

## 限流

登录在数据库查询和 Argon2 前执行两个独立的内存固定窗口额度：

- 规范化 username：每 60 秒 10 次。
- 现有 Trusted Proxy 解析后的可信 `client_ip`：每 60 秒 30 次。

任一碗桶耗尽都返回 429 `COMMON.RATE_LIMITED` 和 `Retry-After`。已存在和不存在账号使用相同规则，不可信 `X-Forwarded-For` 不能切换 IP 额度。状态容量受 `http.rate_limit_capacity` 限制，过期项会被清理，容量耗尽时默认拒绝。额度按进程实例计数，不适配多实例全局配额。

## 配置与安全边界

`auth.jwt_secret` 必须通过 `APP_AUTH__JWT_SECRET` 或只读配置注入，原始长度为至少 32 字节；生成方式和配置优先级见 [配置与命令](configuration.md)。密钥在启动前校验，不进入默认配置、日志、统一错误信封、审计或公开 DTO。更换密钥会使所有已签发 Token 失效，多实例必须共享同一密钥。

当前没有注册、邮箱登录、Cookie 会话、登出、Refresh Token 轮换或服务端撤销。Access Token 仍是无状态 JWT，服务端不维护撤销列表；验签本身不查询数据库，但每个受保护请求都会在认证后从数据库重新确认全局 User 仍为 active，`Tenant` 策略还会重新校验目标租户与唯一 active 成员。因此停用用户、禁用租户或移除成员后，已签发但未过期的 Access Token 会在后续受保护请求的 Handler 前被拒绝；已经在途的请求不会被中断。这仍不是对在途请求的即时撤销或全局 Token 吊销；若需要中断在途请求、改密失效或登出，必须另行设计撤销或版本状态。
