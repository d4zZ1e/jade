# HTTP 安全机制

业务路由必须进入私有字段 PolicyRouter，使用 policy_route 返回的 PolicyMethodRouter 显式声明 Public、Authenticated、Platform、Tenant 或 Internal。生产 `build_router` 以认证、用户、成员、角色与授权服务构造 `JwtSecurityBackend`：Authentication 阶段验证固定 HS256、issuer、Access 受众、过期时间与 `token_type: access`，成功只得到候选用户 ID 与可选租户作用域；随后通过 `UserService` 确认全局 User 存在且为 active。`JwtSecurityBackend::validate_user` 对不存在、disabled 或查询失败的全局 User 统一拒绝；`membership` 调用 `MemberService::resolve_active_membership`，只检查 active 租户与唯一 active 成员关系；`platform_access` 调用 `RoleService::has_active_platform_role`，只承认 active 用户上的 active 平台角色分配，平台资格不来自租户角色或请求身份声明。`authorize` 保留空权限的普通 Authenticated 验证，其余权限全部委托 `AuthorizationService`：授权服务使用 `permission` 模块自己的只读查询模型，在 `REPEATABLE READ READ ONLY` 事务内读取 active 权限目录、active 角色及对应域的 `role_permissions`，以请求局部 Casbin Enforcer 执行 allow-only RBAC with Domains 决策。平台域为 `platform`，租户域为 `tenant:<tenant_id>`；权限码必须已在目录注册为 active 且 scope 与当前域匹配，缺少角色、缺少授权、目录/存储加载失败或 scope 不匹配均返回 403。Internal 同样要求验证。统一登录与刷新是 Public 路由，不要求 Bearer；`/api/v1/auth/switch-tenant` 是 Authenticated 路由，需要有效 Access Token，但不要求现有租户作用域与具名权限；Refresh Token 不能作为 Access Token。api 聚合实际路由，测试用路由不进入生产。TenantContext 无公开构造/反序列化入口，租户作用域只来自 Access Token 声明；客户端不再通过 Header、查询参数或业务请求体提供租户选择输入，登录后通过受保护的 `switch-tenant` 请求选择目标租户，由服务端校验 active 成员关系并换发带作用域令牌。

请求进入时由服务端生成 RFC 9562 UUID v7 Request ID（规范 36 字符小写字符串，同时作为 `x-request-id` 响应头），与实体 Snowflake 主键相互独立；客户端提供的 `X-Request-Id` 被忽略，不回信伪造值。UUID v7 生成不依赖 Snowflake 发号器，也不存在发号失败分支。顺序为 Request ID、独立 Access Log、Recovery、可信代理、安全 Header、CORS、Body Limit、Timeout、IP 限流；受保护路由随后依次执行 Authentication、令牌作用域提取、User 状态校验、仅 Tenant 策略的租户作用域门禁与 Tenant/Member 解析、可信 `TenantContext` 构造、主体限流、Authorization、Handler。认证、状态门禁或授权失败均不进入 Handler，也不执行租户业务 SQL。Access Log 位于错误归一化与 Recovery 外，记录最终响应且每次请求只输出一个 `http.access`；错误收尾补齐 Request ID/安全 Header/CORS，Panic 不返回 payload。

健康探针独立生成 UUID v7 request_id，响应体与 x-request-id 一致，不经过依赖型限流、认证或租户解析；保留安全 Header、Recovery、短超时。live 仅表明进程活着，ready 检查数据库、进程内发号状态和生命周期；成功为 HTTP 200 统一成功信封，ready 不可用或超时为 503 统一错误信封。

## 租户选择与成员解析

租户作用域只来自 Access Token 的 `tenant_id` 声明。统一登录只接受 `username` 与 password，签发不含租户作用域的令牌，并在响应中返回 user、workspaces 与 defaultWorkspaceId：active 平台角色产生 platform（PLATFORM）工作区，active 租户成员关系产生 tenant:<id>（TENANT）工作区；前端可随后调用 `POST /api/v1/auth/switch-tenant` 选择目标租户。该路由由 `Authenticated` 策略保护，服务端在确认 active 全局 User、active 目标租户与唯一 active 成员关系后签发携带目标租户作用域的新 Token 对及最新 Workspace 模型；目标不可用时统一返回 403 `TENANT.ACCESS_DENIED`。`X-Tenant-ID` 请求头已被移除并被忽略：任意策略路由携带该请求头都不会改变校验结果，也不会因其格式非法返回 400。`Tenant` 策略要求令牌携带租户作用域，缺失时在成员查询之前返回 401 `AUTH.AUTHENTICATION_REQUIRED`；作用域存在但目标租户不存在或非 active、或当前用户不存在唯一 active 成员关系（`disabled`/`removed`）时返回 403 `TENANT.ACCESS_DENIED`。全局 User 不存在或 disabled 时先于租户作用域门禁拒绝：`Tenant` 策略统一返回 403 `TENANT.ACCESS_DENIED`，其他策略返回 403 `AUTH.PERMISSION_DENIED`。平台策略只治理平台资源与非租户内部的生命周期操作，不接收目标租户，也不读取令牌租户作用域；租户内 Handler 只从已建立的可信 `TenantContext` 读取 `tenant_id`，不读取请求体、查询参数或 Header 来决定作用域。

生产 `JwtSecurityBackend::validate_user(user_id)` 从 `UserService` 读取全局用户并确认状态为 `active`；不存在、disabled 或存储错误统一拒绝。`JwtSecurityBackend::membership(user_id, tenant_id)` 调用 `MemberService::resolve_active_membership(user_id, tenant_id)`，只确认目标租户为 `active` 且 `(tenant_id, user_id)` 存在唯一 `active` 成员，并返回成员 ID 供私有 `TenantContext` 使用；任何失败均映射为 403 `TENANT.ACCESS_DENIED`，不泄露具体拒绝原因。`MemberService::resolve_active(user_id, tenant_id)` 保留完整语义：先确认 active 全局 User，再委托 `resolve_active_membership`，供直接调用服务的路径使用，避免安全后端重复查询 User。

主体限流位于可信上下文构造之后、授权钩子之前；User、Tenant 或 Member 门禁失败不会消耗主体额度，认证失败也不会触发用户查询或租户解析。`SecurityBackend::authorize(&Principal, permission)` 在可信上下文构造后、Handler 前执行，并由生产 `JwtSecurityBackend` 委托给基于真实数据库状态的 Casbin 授权服务。active 成员关系只证明可以进入租户域，不等于拥有任何具名权限；平台角色不会提升租户域权限，租户角色也不会产生平台资格。后续归属模型若需目标资源 ID，只能在授权层扩展输入，不得把归属判断下移到 Handler 后或省略 SQL 的 `tenant_id` 条件。业务 SQL 仅在隔离门禁和授权通过后执行，租户内 SQL 只绑定 `TenantContext.tenant_id`；平台不提供跨租户成员或角色管理 SQL 入口。

Access Token 仍是无状态 JWT，服务端不维护撤销列表。成员、租户、用户、角色或权限状态变化不会中断已经进入执行的并发请求，但后续携带未过期 Access Token 的受保护请求会在 Handler 前重新读取数据库：所有受保护策略重新校验全局 User 为 active，`Tenant` 策略还重新校验目标租户与唯一 active 成员，`Platform` 策略重新校验 active 平台角色分配，授权阶段按当前 active 角色权限快照执行 Casbin 决策，失败即拒绝。这构成无状态 Token 的后续请求边界，而非对在途请求的即时撤销承诺。登录 Token 不会自动获得 Platform、Tenant 或任何具名权限。

CORS 默认不允许跨域。启用时 origin 必须精确列出，合法 OPTIONS 预检在认证前返回。客户端 IP 默认来自连接对端；只有对端在 trusted_proxies 内才解析 X-Forwarded-For，从右向左剥离可信代理，第一跳不可信地址作为客户端，非法或过长头退回对端。禁止直接信任请求提供的 IP。

生产在可信代理终止 HTTPS，设置 https_proxy=true 并限定代理网段/应用网络入口，启用 HSTS。认证只从 `Authorization: Bearer <access_token>` 接受 Access Token，不提供 Cookie 或 query Token；若未来引入 Cookie，必须同时提供 CSRF 防护。

内存限流每实例独立：HTTP IP 与主体预算分离，主体预算在该实例全部路由间共享，过期清理且状态数量有上限。登录在数据库查询和 Argon2 前额外执行规范化 username 每分钟 10 次与可信 `client_ip` 每分钟 30 次双维度固定窗口；`client_ip` 来自 Trusted Proxy 解析后的 `RequestContext`，不可信 `X-Forwarded-For` 不能切换额度。登录状态容量同样受 `http.rate_limit_capacity` 限制并在容量耗尽时拒绝。多副本不提供全局配额或分布式限流。限流 429 和 Retry-After，超时 504，body 超限 413。HTTP 取消不保证数据库副作用回滚，必须配合显式事务及 statement_timeout。

API 错误使用 application/json 与稳定 MODULE.ERROR_NAME code；Json/Query/Path rejection 和 404/405 均统一，405 保留 Allow，401 返回 WWW-Authenticate。ID 为十进制字符串，时间 RFC3339 UTC，枚举 snake_case；金额使用十进制字符串或最小单位整数；DTO 必须使用白名单，凭证模型不直接序列化。PATCH 用 Missing/Null/Value 三态，破坏性变更升级 API 版本。

## 平台管理路由

用户、凭据、租户生命周期与平台角色/目录路由声明 `Platform` 策略，先验证当前用户存在 active 平台角色分配，再由授权中间件按路由声明的权限码在 `platform` 域执行 Casbin 决策；不接受客户端 Header 或请求体指定主体。平台路由只治理平台域：不包含任何管理租户内部成员或租户角色/成员角色的跨租户端点。下表保留当前代码声明的路由权限标识，授权服务只会匹配权限目录中已注册的活动权限，未注册或 scope 不匹配均拒绝：

| 方法 | 路径 | 权限 |
|---|---|---|
| GET | `/api/v1/users` | `platform:user:read` |
| POST | `/api/v1/users` | `platform:user:create` |
| GET | `/api/v1/users/{user_id}` | `platform:user:read` |
| PATCH | `/api/v1/users/{user_id}` | `platform:user:update` |
| GET | `/api/v1/users/{user_id}/credentials/password` | `platform:credential:read` |
| PUT | `/api/v1/users/{user_id}/credentials/password` | `platform:credential:write` |
| DELETE | `/api/v1/users/{user_id}/credentials/password` | `platform:credential:write` |
| GET | `/api/v1/tenants` | `platform:tenant:read` |
| POST | `/api/v1/tenants` | `platform:tenant:create` |
| GET | `/api/v1/tenants/{tenant_id}` | `platform:tenant:read` |
| PATCH | `/api/v1/tenants/{tenant_id}` | `platform:tenant:update` |

平台域另有 `/api/v1/platform/resources`、`/api/v1/platform/permissions`、`/api/v1/platform/roles`（含角色权限授予/撤销）与 `/api/v1/platform/users/{user_id}/roles`（平台用户角色分配），分别使用 `platform:resource:read`、`platform:permission:read`、`platform:role:*`、`platform:permission:grant`/`revoke`、`platform:role:assign`；完整清单见 [统一授权体系](authorization.md)。原 `/api/v1/tenants/{tenant_id}/members...` 与 `/api/v1/platform/tenants/{tenant_id}/...` 路径均未注册，客户端访问返回 404，`platform:member:*` 权限已从目录与 `platform_admin` 模板移除。

未认证请求返回 401，全局 User 不可用、缺少 active 平台角色分配或主体缺少对应目录权限返回 403，且 Handler 不会执行、不会产生业务 SQL 或副作用；`Platform` 路由不依赖令牌租户作用域，伪造的身份 Header 不改变结果。用户资源不提供 DELETE 方法（405）；凭据 DELETE 为显式撤销，成功返回 200 统一成功信封（data 为 null）。凭据密码字段只写，响应只包含五项元数据，错误与 统一错误信封 均不回显密码或 credential_hash。

## 租户内路由

租户内入口全部声明 `Tenant` 策略，要求有效 Access Token、active 全局 User、令牌携带的租户作用域、active 目标租户与唯一 active 成员；通过后构造可信 `TenantContext`，再执行主体限流与授权钩子。授权只在 `tenant:<tenant_id>` 域查询当前 active 成员所持 active 角色的权限，平台角色与平台权限不会进入该域：

| 方法 | 路径 | 权限 |
|---|---|---|
| GET | `/api/v1/tenant/overview` | `iam:overview:read` |
| GET | `/api/v1/tenant/members` | `iam:member:read` |
| POST | `/api/v1/tenant/members` | `iam:member:write` |
| GET | `/api/v1/tenant/members/{member_id}` | `iam:member:read` |
| PATCH | `/api/v1/tenant/members/{member_id}` | `iam:member:write` |
| POST | `/api/v1/tenant/members/{member_id}/restore` | `iam:member:write` |

租户总览在单条 SQL 中按可信 `TenantContext.tenant_id` 聚合租户资料、运行时长、成员与角色统计及授权关系统计，不接受客户端覆盖作用域，也不返回成员或角色明细列表。租户内列表、创建与更新 DTO 拒绝未知字段和客户端 `tenant_id`；restore 无请求体。成员读取、计数、更新与恢复始终同时绑定 `TenantContext.tenant_id` 与 `member_id`，其他租户的成员 ID 返回 404 `MEMBER.NOT_FOUND`。成员管理权限必须由当前租户 active 角色的显式授权提供，active 成员关系本身不授予管理权限，仅有平台角色也不能通过租户路由；上表即当前路由声明，与 Casbin 目录及 OpenAPI 保持一致。角色、权限目录与成员角色管理路由见 [统一授权体系](authorization.md)，其他错误契约见 [租户管理](tenants.md)、[成员管理](members.md) 与 `api/openapi.yaml`。

生产 `build_router` 使用 `JwtSecurityBackend` 验证 Access Token、校验全局 User 状态、解析成员并接入 `AuthorizationService`；登录会向用户返回一对 JWT，但该身份本身不包含 Platform、Tenant 或具名权限，因此仅持登录 Access Token 访问上述租户路由时，缺少 active 成员返回 403 `TENANT.ACCESS_DENIED`，只有成员而无显式角色授权返回 403 `AUTH.PERMISSION_DENIED`。未携带、格式错误、签名错误、过期、issuer/audience 不符或使用 Refresh Token 时，在 User 状态校验、租户解析、主体限流、授权与 Handler 前返回 401 `AUTH.AUTHENTICATION_REQUIRED`。测试可通过 `build_router_with_security` 注入安全后端验证权限矩阵，并通过 `build_router` 与真实数据库验证生产 Casbin 链路。OpenAPI 中每个操作同时声明 `x-route-policy` 与 `x-permission`，与上表及 `api/tests/openapi.rs`、`api/tests/http_api.rs` 保持一致；认证接口契约见 [身份认证](authentication.md)。

## 统一响应信封

所有成功操作返回 HTTP 200 和 `{"code":200,"message":"success","data":...,"request_id":"<uuid-v7>"}`；无数据操作的 data 为 null，分页列表另含顶层 pagination。创建接口保留 Location。错误保留原 HTTP 状态与字符串业务码，使用 `{"code":"USER.NOT_FOUND","message":"user not found","data":null,"request_id":"<uuid-v7>"}`；响应不含 type/title/status/detail/errors，字段校验与内部失败明细仅进入关联日志。
