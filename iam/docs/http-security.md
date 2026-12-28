# HTTP 安全机制

业务路由必须进入私有字段 PolicyRouter，使用 policy_route 返回的 PolicyMethodRouter 显式声明 Public、Authenticated、Platform、Tenant 或 Internal。生产 `build_router` 从私有认证服务构造 `JwtSecurityBackend`：Authentication 阶段验证固定 HS256、issuer、Access 受众、过期时间与 `token_type: access`，成功只产生普通 Authenticated 用户；Platform、Tenant、Internal 仍须独立资格、会员和授权决策，未具备时继续返回 403。Internal 同样要求验证。登录与刷新是 Public 路由，不要求 Bearer；Refresh Token 不能作为 Access Token。api 聚合实际路由，测试用路由不进入生产。TenantContext 无公开构造/反序列化入口，X-Tenant-ID 只作为选择输入。

请求进入时由服务端生成 RFC 9562 UUID v7 Request ID（规范 36 字符小写字符串，同时作为 `x-request-id` 响应头），与实体 Snowflake 主键相互独立；客户端提供的 `X-Request-Id` 被忽略，不回信伪造值。UUID v7 生成不依赖 Snowflake 发号器，也不存在发号失败分支。顺序为 Request ID、独立 Access Log、Recovery、可信代理、安全 Header、CORS、Body Limit、Timeout、IP 限流、认证、租户归属、主体限流、授权、Handler。Access Log 位于错误归一化与 Recovery 外，记录最终响应且每次请求只输出一个 `http.access`；错误收尾补齐 Request ID/安全 Header/CORS，Panic 不返回 payload。

健康探针是明确例外：不生成 request_id，不经过依赖型限流和认证；保留安全 Header、Recovery、短超时。live 仅表明进程活着，ready 检查数据库、进程内发号状态和生命周期，失败返回无 request_id 的脱敏 Problem Details。

CORS 默认不允许跨域。启用时 origin 必须精确列出，合法 OPTIONS 预检在认证前返回。客户端 IP 默认来自连接对端；只有对端在 trusted_proxies 内才解析 X-Forwarded-For，从右向左剥离可信代理，第一跳不可信地址作为客户端，非法或过长头退回对端。禁止直接信任请求提供的 IP。

生产在可信代理终止 HTTPS，设置 https_proxy=true 并限定代理网段/应用网络入口，启用 HSTS。认证只从 `Authorization: Bearer <access_token>` 接受 Access Token，不提供 Cookie 或 query Token；若未来引入 Cookie，必须同时提供 CSRF 防护。

内存限流每实例独立：HTTP IP 与主体预算分离，主体预算在该实例全部路由间共享，过期清理且状态数量有上限。登录在数据库查询和 Argon2 前额外执行规范化 username 每分钟 10 次与可信 `client_ip` 每分钟 30 次双维度固定窗口；`client_ip` 来自 Trusted Proxy 解析后的 `RequestContext`，不可信 `X-Forwarded-For` 不能切换额度。登录状态容量同样受 `http.rate_limit_capacity` 限制并在容量耗尽时拒绝。多副本不提供全局配额或分布式限流。限流 429 和 Retry-After，超时 504，body 超限 413。HTTP 取消不保证数据库副作用回滚，必须配合显式事务及 statement_timeout。

API 错误使用 application/problem+json 与稳定 MODULE.ERROR_NAME code；Json/Query/Path rejection 和 404/405 均统一，405 保留 Allow，401 返回 WWW-Authenticate。ID 为十进制字符串，时间 RFC3339 UTC，枚举 snake_case；金额使用十进制字符串或最小单位整数；DTO 必须使用白名单，凭证模型不直接序列化。PATCH 用 Missing/Null/Value 三态，破坏性变更升级 API 版本。

## 平台管理路由

用户与凭据管理路由全部声明 `Platform` 策略，权限由认证中间件从已验证主体解析，不接受客户端 Header 或请求体指定主体：

| 方法 | 路径 | 权限 |
|---|---|---|
| GET | `/api/v1/users` | `platform.users.read` |
| POST | `/api/v1/users` | `platform.users.write` |
| GET | `/api/v1/users/{user_id}` | `platform.users.read` |
| PATCH | `/api/v1/users/{user_id}` | `platform.users.write` |
| GET | `/api/v1/users/{user_id}/credentials/password` | `platform.credentials.read` |
| PUT | `/api/v1/users/{user_id}/credentials/password` | `platform.credentials.write` |
| DELETE | `/api/v1/users/{user_id}/credentials/password` | `platform.credentials.write` |

未认证请求返回 401，主体缺少对应权限返回 403，且 Handler 不会执行、不会产生业务副作用；伪造的身份 Header 不改变结果。用户资源不提供 DELETE 方法（405）；凭据 DELETE 为显式撤销，成功返回 204 空 body。凭据密码字段只写，响应只包含五项元数据，错误与 Problem Details 均不回显密码或 credential_hash。

生产 `build_router` 使用 `JwtSecurityBackend` 验证 Access Token；登录会向用户返回一对 JWT，但该身份本身不包含 Platform 权限，因此仅持登录 Access Token 访问上述路由仍在授权阶段返回 403。未携带、格式错误、签名错误、过期或使用 Refresh Token 时，在 Handler 前返回 401 `AUTH.AUTHENTICATION_REQUIRED`。测试可通过 `build_router_with_security` 注入安全后端验证权限矩阵。OpenAPI 中每个操作同时声明 `x-route-policy` 与 `x-permission`，与上表及 `api/tests/openapi.rs`、`api/tests/http_api.rs` 保持一致；认证接口契约见 [身份认证](authentication.md)。
