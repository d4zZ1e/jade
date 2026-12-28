# HTTP 安全机制

业务路由必须进入私有字段 PolicyRouter，使用 policy_route 返回的 PolicyMethodRouter 显式声明 Public、Authenticated、Platform、Tenant 或 Internal。生产 `build_router` 以认证服务、用户服务与成员服务构造 `JwtSecurityBackend`：Authentication 阶段验证固定 HS256、issuer、Access 受众、过期时间与 `token_type: access`，成功只得到候选用户 ID；随后通过 `UserService` 确认全局 User 存在且为 active。`JwtSecurityBackend::validate_user` 对不存在、disabled 或查询失败的全局 User 统一拒绝；`membership` 调用 `MemberService::resolve_active_membership`，只检查 active 租户与唯一 active 成员关系。Platform、Tenant、Internal 仍须独立资格、会员和授权决策，未具备时继续返回 403；`authorize` 仍保持默认拒绝，只有空权限的普通 Authenticated 验证可通过，Platform 与全部具名权限在独立授权模型落地前继续拒绝。Internal 同样要求验证。登录与刷新是 Public 路由，不要求 Bearer；Refresh Token 不能作为 Access Token。api 聚合实际路由，测试用路由不进入生产。TenantContext 无公开构造/反序列化入口，X-Tenant-ID 只作为 Tenant 策略的选择输入。

请求进入时由服务端生成 RFC 9562 UUID v7 Request ID（规范 36 字符小写字符串，同时作为 `x-request-id` 响应头），与实体 Snowflake 主键相互独立；客户端提供的 `X-Request-Id` 被忽略，不回信伪造值。UUID v7 生成不依赖 Snowflake 发号器，也不存在发号失败分支。顺序为 Request ID、独立 Access Log、Recovery、可信代理、安全 Header、CORS、Body Limit、Timeout、IP 限流；受保护路由随后依次执行 Authentication、User 状态校验、仅 Tenant 策略的 `X-Tenant-ID` 解析、Tenant/Member 解析与可信 `TenantContext` 构造、主体限流、Authorization、Handler。认证、状态门禁或授权失败均不进入 Handler，也不执行租户业务 SQL。Access Log 位于错误归一化与 Recovery 外，记录最终响应且每次请求只输出一个 `http.access`；错误收尾补齐 Request ID/安全 Header/CORS，Panic 不返回 payload。

健康探针是明确例外：不生成 request_id，不经过依赖型限流和认证；保留安全 Header、Recovery、短超时。live 仅表明进程活着，ready 检查数据库、进程内发号状态和生命周期，失败返回无 request_id 的脱敏 Problem Details。

## 租户选择与成员解析

`X-Tenant-ID` 仅用于 `Tenant` 策略，并且只在 Access Token 验签与全局 User 状态校验通过后解析；`Platform`、`Authenticated` 与 `Internal` 策略忽略该 Header，不因其格式非法返回 400，也不构造 `TenantContext`。`Tenant` 策略要求该 Header 为正十进制 Snowflake ID；全局 User 已通过且 Header 格式非法时返回 400 `COMMON.BAD_REQUEST`；Header 缺失、目标租户不存在或非 active、或当前用户不存在唯一 active 成员关系（`disabled`/`removed`）时返回 403 `TENANT.ACCESS_DENIED`。全局 User 不存在或 disabled 时先于 Header 解析拒绝：`Tenant` 策略统一返回 403 `TENANT.ACCESS_DENIED`（不返回 400），其他策略返回 403 `AUTH.PERMISSION_DENIED`。平台路由不会用该 Header 覆盖路径中的 `tenant_id`；租户内 Handler 只从已建立的可信 `TenantContext` 读取 `tenant_id`，不读取请求体、查询参数或 Header 来决定作用域。

生产 `JwtSecurityBackend::validate_user(user_id)` 从 `UserService` 读取全局用户并确认状态为 `active`；不存在、disabled 或存储错误统一拒绝。`JwtSecurityBackend::membership(user_id, tenant_id)` 调用 `MemberService::resolve_active_membership(user_id, tenant_id)`，只确认目标租户为 `active` 且 `(tenant_id, user_id)` 存在唯一 `active` 成员，并返回成员 ID 供私有 `TenantContext` 使用；任何失败均映射为 403 `TENANT.ACCESS_DENIED`，不泄露具体拒绝原因。`MemberService::resolve_active(user_id, tenant_id)` 保留完整语义：先确认 active 全局 User，再委托 `resolve_active_membership`，供直接调用服务的路径使用，避免安全后端重复查询 User。

主体限流位于可信上下文构造之后、授权钩子之前；User、Tenant 或 Member 门禁失败不会消耗主体额度，认证失败也不会触发用户查询或租户解析。`SecurityBackend::authorize(&Principal, permission)` 是当前也是后续管理权限及资源归属校验的扩展点：它在可信上下文构造后、Handler 前执行；生产实现当前默认拒绝具名权限，active 成员关系不等于管理权限。后续归属模型若需目标资源 ID，只能在授权层扩展输入，不得把归属判断下移到 Handler 后或省略 SQL 的 `tenant_id` 条件。业务 SQL 仅在隔离门禁和授权通过后执行，租户内 SQL 只绑定 `TenantContext.tenant_id`，平台跨租户 SQL 只绑定经独立 `Platform` 授权验证的路径 `tenant_id`。

Access Token 仍是无状态 JWT，服务端不维护撤销列表。成员、租户或用户状态变化不会中断已经进入执行的并发请求，但后续携带未过期 Access Token 的受保护请求会在 Handler 前重新读取数据库：所有受保护策略重新校验全局 User 为 active，`Tenant` 策略还重新校验目标租户与唯一 active 成员，失败即拒绝。这构成无状态 Token 的后续请求边界，而非对在途请求的即时撤销承诺。登录 Token 不会自动获得 Platform、Tenant 或任何具名权限。

CORS 默认不允许跨域。启用时 origin 必须精确列出，合法 OPTIONS 预检在认证前返回。客户端 IP 默认来自连接对端；只有对端在 trusted_proxies 内才解析 X-Forwarded-For，从右向左剥离可信代理，第一跳不可信地址作为客户端，非法或过长头退回对端。禁止直接信任请求提供的 IP。

生产在可信代理终止 HTTPS，设置 https_proxy=true 并限定代理网段/应用网络入口，启用 HSTS。认证只从 `Authorization: Bearer <access_token>` 接受 Access Token，不提供 Cookie 或 query Token；若未来引入 Cookie，必须同时提供 CSRF 防护。

内存限流每实例独立：HTTP IP 与主体预算分离，主体预算在该实例全部路由间共享，过期清理且状态数量有上限。登录在数据库查询和 Argon2 前额外执行规范化 username 每分钟 10 次与可信 `client_ip` 每分钟 30 次双维度固定窗口；`client_ip` 来自 Trusted Proxy 解析后的 `RequestContext`，不可信 `X-Forwarded-For` 不能切换额度。登录状态容量同样受 `http.rate_limit_capacity` 限制并在容量耗尽时拒绝。多副本不提供全局配额或分布式限流。限流 429 和 Retry-After，超时 504，body 超限 413。HTTP 取消不保证数据库副作用回滚，必须配合显式事务及 statement_timeout。

API 错误使用 application/problem+json 与稳定 MODULE.ERROR_NAME code；Json/Query/Path rejection 和 404/405 均统一，405 保留 Allow，401 返回 WWW-Authenticate。ID 为十进制字符串，时间 RFC3339 UTC，枚举 snake_case；金额使用十进制字符串或最小单位整数；DTO 必须使用白名单，凭证模型不直接序列化。PATCH 用 Missing/Null/Value 三态，破坏性变更升级 API 版本。

## 平台管理路由

用户、凭据与平台租户/成员管理路由声明 `Platform` 策略，权限由认证中间件从已验证主体解析，不接受客户端 Header 或请求体指定主体：

| 方法 | 路径 | 权限 |
|---|---|---|
| GET | `/api/v1/users` | `platform.users.read` |
| POST | `/api/v1/users` | `platform.users.write` |
| GET | `/api/v1/users/{user_id}` | `platform.users.read` |
| PATCH | `/api/v1/users/{user_id}` | `platform.users.write` |
| GET | `/api/v1/users/{user_id}/credentials/password` | `platform.credentials.read` |
| PUT | `/api/v1/users/{user_id}/credentials/password` | `platform.credentials.write` |
| DELETE | `/api/v1/users/{user_id}/credentials/password` | `platform.credentials.write` |
| GET | `/api/v1/tenants` | `platform.tenants.read` |
| POST | `/api/v1/tenants` | `platform.tenants.write` |
| GET | `/api/v1/tenants/{tenant_id}` | `platform.tenants.read` |
| PATCH | `/api/v1/tenants/{tenant_id}` | `platform.tenants.write` |
| GET | `/api/v1/tenants/{tenant_id}/members` | `platform.members.read` |
| POST | `/api/v1/tenants/{tenant_id}/members` | `platform.members.write` |
| GET | `/api/v1/tenants/{tenant_id}/members/{member_id}` | `platform.members.read` |
| PATCH | `/api/v1/tenants/{tenant_id}/members/{member_id}` | `platform.members.write` |
| POST | `/api/v1/tenants/{tenant_id}/members/{member_id}/restore` | `platform.members.write` |

未认证请求返回 401，全局 User 不可用或主体缺少对应权限返回 403，且 Handler 不会执行、不会产生业务 SQL 或副作用；`Platform` 路由忽略 `X-Tenant-ID`，伪造的身份 Header 不改变结果。用户资源不提供 DELETE 方法（405）；凭据 DELETE 为显式撤销，成功返回 204 空 body。凭据密码字段只写，响应只包含五项元数据，错误与 Problem Details 均不回显密码或 credential_hash。

## 租户内成员路由

租户内入口全部声明 `Tenant` 策略，要求有效 Access Token、active 全局 User、可解析的 `X-Tenant-ID` 选择输入、active 目标租户与唯一 active 成员；通过后构造可信 `TenantContext`，再执行主体限流与授权钩子：

| 方法 | 路径 | 权限 |
|---|---|---|
| GET | `/api/v1/tenant/members` | `tenant.members.read` |
| POST | `/api/v1/tenant/members` | `tenant.members.write` |
| GET | `/api/v1/tenant/members/{member_id}` | `tenant.members.read` |
| PATCH | `/api/v1/tenant/members/{member_id}` | `tenant.members.write` |
| POST | `/api/v1/tenant/members/{member_id}/restore` | `tenant.members.write` |

租户内列表、创建与更新 DTO 拒绝未知字段和客户端 `tenant_id`；restore 无请求体。成员读取、计数、更新与恢复始终同时绑定 `TenantContext.tenant_id` 与 `member_id`，其他租户的成员 ID 返回 404 `MEMBER.NOT_FOUND`。`tenant.members.*` 仍是具名权限，生产 `JwtSecurityBackend` 在现有授权模型下默认拒绝，active 成员关系本身不授予管理权限；测试通过受控安全后端验证授权通过后的 Handler 行为。路由和错误契约见 [租户管理](tenants.md)、[成员管理](members.md) 与 `api/openapi.yaml`。

生产 `build_router` 使用 `JwtSecurityBackend` 验证 Access Token、校验全局 User 状态并解析成员；登录会向用户返回一对 JWT，但该身份本身不包含 Platform 或具名权限，因此仅持登录 Access Token 访问上述路由仍在授权阶段返回 403。未携带、格式错误、签名错误、过期、issuer/audience 不符或使用 Refresh Token 时，在 User 状态校验、租户解析、主体限流、授权与 Handler 前返回 401 `AUTH.AUTHENTICATION_REQUIRED`。测试可通过 `build_router_with_security` 注入安全后端验证权限矩阵。OpenAPI 中每个操作同时声明 `x-route-policy` 与 `x-permission`，与上表及 `api/tests/openapi.rs`、`api/tests/http_api.rs` 保持一致；认证接口契约见 [身份认证](authentication.md)。
