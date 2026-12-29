# Design

## Context

当前状态见 `proposal.md` 的 Why。落到代码上，受保护请求的中间件在 `crates/http/src/security/routing.rs` 的 `authorize` 函数中完成 Bearer 提取、`Security::authenticate`、`Security::validate_user`、`X-Tenant-ID` 解析、`Security::establish_verified`、主体限流与 `Security::authorize`；租户选择来自请求头 `x-tenant-id`。

约束：

- 现有 `SecurityBackend` trait 是 `crates/http` 对外暴露的边界，基础设施 crate 不感知 IAM 业务规则；`iam-http` 只定义安全语义与编排，`api` 提供真实实现。
- 现有策略分为 `Public`、`Authenticated`、`Platform`、`Tenant`、`Internal`。`Platform` 策略已独立于 `Tenant`：它通过 `SecurityBackend::platform_access` 校验 active 平台角色，不构造 `TenantContext`，目标租户来自路径中的显式 `tenant_id`。
- `SnowflakeId` 是项目既有的正整数 ID 类型，序列化为十进制字符串；JWT 声明中的 `sub` 已是该类型的字符串形式，`tenant_id` 应保持一致。
- `iam-http` 已有 `Identity`/`Principal`/`TenantContext` 三个类型，分别承担候选身份、已授权主体与租户作用域上下文；`TenantContext` 的字段为私有，构造被刻意限制在安全编排内。
- 登录是 Public 路由，签发路径与中间件路径分离：`JwtCodec` 负责签发与验签，`JwtSecurityBackend` 负责把验签结果转成安全证据。
- 现有 `tenant_members` 已有 `(tenant_id, user_id)` 唯一约束与 `(tenant_id, status, id)` 索引；按 `(tenant_id, user_id)` 查询 active 成员的能力已存在，无需新增按用户跨租户列成员的查询。
- 项目要求标准库优先、不引入不必要依赖与自定义 newtype；`secrecy::SecretString` 已用于承载令牌原值。

## Goals / Non-Goals

**Goals:**

- `Tenant` 策略的租户作用域改由令牌承载，中间件从令牌提取 `user_id` 与可选 `tenant_id`，移除对 `X-Tenant-ID` 的信任。
- 平台管理员纳入同一入站验证流程，但保持独立于租户：不要求租户作用域或成员关系，凭平台资格与平台域权限放行，不构造 `TenantContext`。
- 保持“基础设施 crate 不含 IAM 规则”的边界：作用域提取仍是通用的令牌证据提取，租户/成员与平台资格判断仍在 `api` 侧后端。
- 复用既有 `Identity`/`Principal`/`TenantContext` 类型，不新增包装类型。
- 登录规则简单可预测：显式选择租户才绑定作用域，未选择即签发无租户作用域的令牌。

**Non-Goals:**

- 不引入令牌撤销列表、会话存储或在途请求即时撤销；现有无状态设计保持不变。
- 不改变登录限流、主体限流、CORS、超时与请求体限制的既有语义。
- 不改变平台域授权模型：平台资格仍来自 active 平台角色，目标租户仍只来自路径 `tenant_id`。
- 不实现「一个令牌多个租户」的切换；跨租户访问通过以不同租户登录换取令牌实现。
- 不实现平台管理员的租户模拟（impersonation）或跨租户成员豁免。

## Decisions

### 决策 1：租户作用域以 JWT 可选声明 `tenant_id` 承载

在 `TokenClaims` 中新增可选字段 `tenant_id: Option<String>`；登录显式选择租户时，同一对 Access Token 与 Refresh Token 写入相同的 `tenant_id`；未选择租户时两者均不写入。Refresh Token 携带该声明是为了在刷新时原样续签，不能作为 Access Token 使用（`token_type`/`aud` 已隔离）。

理由：令牌是服务端签发的唯一可信凭证，把作用域放入令牌后「谁在哪个租户」在签发时确定并签名，客户端既无法伪造也无法在请求时改写。可选声明同时覆盖了平台管理员这一独立于租户的主体：没有租户作用域是合法的一等状态。

备选方案：

- **保持 `X-Tenant-ID` 请求头**：与目标流程不符，租户作用域仍由客户端决定。
- **令牌内嵌租户列表**：需要在请求时再做选择，等价于把客户端选择搬进令牌，增加解析与歧义处理成本。
- **服务端会话 + 不透明令牌**：可承载多租户，但需引入存储与撤销语义，超出本次范围。
- **只给 Access Token 写 `tenant_id`、Refresh Token 不写**：刷新将丢失作用域，除非刷新接口接受客户端指定租户，反而重新引入客户端作用域输入。因此两种 Token 都携带并在刷新时沿用。

`tenant_id` 使用 `Option<String>` 而非 `Option<SnowflakeId>`：`TokenClaims` 现有字段均为 `String`/`u64` 的纯 serde 类型，保持 `String` 并在解析处用 `FromStr` 转换为 `SnowflakeId`，与 `sub` 的现有处理一致。

### 决策 2：作用域提取复用 `IdentityEvidence`，不新增类型

`iam_http::context::IdentityEvidence` 现有字段为 `user_id` 与 `internal`，扩展为 `user_id`、`tenant_id: Option<SnowflakeId>` 与 `internal`。`Identity` 同步携带 `tenant_id: Option<SnowflakeId>` 并提供只读访问方法。

理由：`IdentityEvidence` 的既定语义是「只由受信任后端返回的未经验证的证据」，正好承载验签后得到的候选作用域，无需再造「令牌载荷」类型。`Option<SnowflakeId>` 直接表达「该令牌未绑定租户」这一合法状态（平台管理员、未选择租户的登录）。

备选方案：

- **新增 `TokenScope` 结构体**：仅包装字段的 newtype，与项目「标准库优先、避免不必要包装」的约定冲突。
- **把 `tenant_id` 直接放进 `Identity` 而非 `IdentityEvidence`**：`IdentityEvidence` 是后端与编排之间的契约，后端必须显式交出作用域，编排层才能区分「后端未提供」与「该令牌无作用域」。

### 决策 3：租户/成员有效性判断保持在 `api` 侧后端

`SecurityBackend::membership(user, tenant)` 的既有签名已能表达「给定用户与租户，校验并返回成员 ID」。中间件提取到 `tenant_id` 后，对 `Tenant` 策略调用该方法即可复用既有的「租户为 active 且存在唯一 active 成员」判定，无需在 `iam-http` 中新增租户查询。

`JwtSecurityBackend::membership` 的实现保持现状（`MemberService::resolve_active_membership` 已同时校验租户状态与成员状态），`iam-http` 侧只负责把 `tenant_id` 传入。

### 决策 4：`Tenant` 策略在缺少令牌作用域时于成员查询前拒绝

中间件在 `Tenant` 策略下，若令牌未携带 `tenant_id`，直接返回 401 `AUTH.AUTHENTICATION_REQUIRED`，不调用 `membership`，也不做租户查询。

理由：缺少作用域属于「无法建立可信租户上下文」，与无效令牌同级；此时发起租户查询既无输入也无意义。返回 401 而非 403，与「认证阶段失败」的错误类别和 `WWW-Authenticate: Bearer` 语义一致，并让客户端能区分「未选择租户的令牌」与「有作用域但无权限」。

备选方案：**返回 403 `TENANT.ACCESS_DENIED`**。会与「令牌有效但无租户权限」混淆，客户端无法区分令牌缺失作用域与成员/权限不足。

### 决策 5：登录期租户作用域的确定规则

登录请求 DTO 新增可选 `tenant_id`：

1. 提供 `tenant_id`：校验该租户存在且为 `active`，且该用户在该租户下存在唯一 `active` 成员关系；成立则签发携带该租户作用域的一对令牌。
2. 未提供 `tenant_id`：直接签发不含租户作用域的一对令牌，不查询成员关系、不自动选择租户。

理由：显式选择模型简单可预测，避免了「同一用户有唯一成员关系时被隐式绑定租户」的意外；平台管理员无需任何租户成员关系即可登录，用户即使拥有多个租户成员关系也不会因未选择而登录失败。需要租户作用域的客户端显式传 `tenant_id` 即可。

这条规则同时去掉了在原方案中为「未指定租户时自动选出唯一租户」而需要的「按用户列出全部 active 成员」查询与 `tenant_members (user_id, status)` 索引迁移：成员校验只走既有的 `(tenant_id, user_id)` 路径，数据库无 schema 变更。

登录失败语义：提供 `tenant_id` 但租户不可用或成员关系不成立时，返回与账号失败一致的 401 `AUTH.INVALID_CREDENTIALS` 统一错误信封，避免通过登录端点探测成员关系状态。

平台管理员登录：平台资格不写入令牌，也不在登录时判定；登录只处理身份与可选租户作用域。平台资格在每次 `Platform` 策略请求时由 `platform_access` 现查 active 平台角色。

### 决策 6：移除 `X-Tenant-ID`，不做兼容回退

删除 `crates/http/src/security/routing.rs` 中对 `x-tenant-id` 的解析分支；CORS 允许 Header 列表移除 `X-Tenant-ID`；`crates/http/tests/contracts.rs` 与 `crates/cli/tests/seed.rs` 中的相关 Header 断言同步调整。

理由：保留回退会形成两条作用域来源，令牌声明与请求头可能不一致，反而引入「以谁为准」的歧义。既然令牌已承载作用域，客户端作用域输入就是噪声，忽略即可；且不再因格式非法返回 400。

兼容影响：已在客户端携带 `X-Tenant-ID` 的请求行为不变（该 Header 被忽略）；真正变化的是租户路由的可达性——用户必须以目标租户显式登录才能访问该租户的租户路由。

### 决策 7：`Security` 编排结构调整

`Security::establish_verified(policy, identity, tenant)` 的 `tenant: Option<SnowflakeId>` 参数不再由调用方从 Header 解析，而是取自 `identity.tenant_id()`。`Security::establish` 与 `Security::verify` 的 `tenant` 参数同步移除，作用域统一由 `Identity` 承载。

`crates/http/src/security/routing.rs` 中 `authorize` 中间件的顺序调整为：

1. 提取 Bearer（沿用现有长度上限与 `Bearer ` 前缀约束）。
2. `security.authenticate(bearer)` → 得到 `Identity`（含候选 `user_id` 与可选 `tenant_id`）。失败返回 401。
3. `security.validate_user(policy, &identity)` → 校验全局用户为 `active`。失败按策略映射为 403。
4. 按策略建立主体：
   - `Tenant`：从 `identity.tenant_id()` 取作用域，缺失返回 401；调用 `establish_verified` 走 `membership` 校验并构造 `TenantContext`。
   - `Platform`：调用 `platform_access(user_id)` 校验 active 平台资格；不要求也不读取 `tenant_id`，不构造 `TenantContext`。
   - `Authenticated` / `Internal`：按既有规则建立主体，不构造 `TenantContext`。
5. 主体限流 → `security.authorize(...)` → 写入 `RequestContext.principal` 与 `TenantContext` 扩展 → `next.run(request)`。

与现状相比，租户来源从 Header 改为令牌；`Platform` 分支的判定逻辑与现状一致，只是明确不依赖令牌的租户作用域。

### 决策 8：平台管理员独立于租户，纳入同一验证流程

平台管理员是 `PrincipalScope::Platform` 主体，验证链为：令牌合法且未过期 → 提取 `user_id` → 全局 User 为 `active` → `platform_access` 确认存在 active 平台角色 → `authorize` 在 `platform` 域按显式权限求值 → Handler。全程不要求 `tenant_id`、不查询租户/成员、不构造 `TenantContext`。

理由：平台资格是全局用户与平台域角色的关系，与租户成员关系正交。把平台资格放入令牌会引入撤销延迟（角色停用后令牌仍声称有资格），而现有模型每次请求现查 active 平台角色即可即时生效；令牌中是否带 `tenant_id` 对平台域授权既不是必要条件也不是充分条件。

由此得到三条边界：

- 平台管理员访问 `/api/v1/platform/*` 或 `/api/v1/tenants/{tenant_id}/...`（`Platform` 策略）时，目标租户只来自路径中的显式 `tenant_id`，令牌携带的租户作用域（若有）不参与解析。
- 平台管理员访问 `/api/v1/tenant/*`（`Tenant` 策略）时仍须以该租户登录并具备 active 成员关系；平台角色不替代成员门禁。
- 平台管理员同时也是某租户成员时，以该租户登录后得到带作用域的令牌，`Platform` 路由与 `Tenant` 路由分别按各自域校验，互不推导。

关于「平台管理员是否要显式选择租户才能操作某租户」：不需要——平台路由的目标租户来自路径参数，平台资格来自平台域权限；只有使用租户自助入口 `/api/v1/tenant/*` 时才需要以该租户登录。

## Risks / Trade-offs

- **[同一用户需为不同租户分别登录]** → 换来「一枚令牌只对应一个租户作用域」的强隔离语义；客户端可在登录时用 `tenant_id` 切换租户。
- **[未选择租户的令牌无法访问租户路由]** → 这是显式选择模型的必然结果，错误为 401 且行为可预测；客户端只需在需要租户路由时于登录请求携带 `tenant_id`。
- **[既有客户端携带的 `X-Tenant-ID` 失效]** → 破坏性契约变化，迁移期需客户端改造；服务端忽略该 Header，不因此报错，失败表现为租户路由 401（缺作用域）或 403（作用域不符）。
- **[旧令牌无法访问租户路由]** → 上线前签发的令牌不含 `tenant_id`，访问租户路由返回 401，需要重新登录；`Platform`/`Authenticated`/`Internal` 路由不受影响。
- **[平台管理员若误用租户路由]** → 平台角色不替代成员门禁，`/api/v1/tenant/*` 仍要求租户作用域与 active 成员；平台操作应使用带显式 `tenant_id` 的平台路由，文档与 OpenAPI 需明确两类入口。
- **[令牌中租户作用域过期]** → 成员关系或租户状态变化后，已签发令牌仍带旧作用域，但每次受保护请求都重新校验租户与成员状态，失效即时阻断，无需等待令牌过期。
- **[登录期一次额外的租户/成员校验]** → 仅当客户端提供 `tenant_id` 时发生一次既有查询；未指定租户时不查询。

## Migration Plan

1. 发布服务端：上线新的令牌签发与提取逻辑。无数据库迁移。
2. 新旧令牌：`tenant_id` 为 `Option`，旧令牌缺少该声明，解码后视为「无租户作用域」，`Platform`/`Authenticated`/`Internal` 路由照常工作，租户路由返回 401，不会被误判为其他租户。
3. 客户端改造：需要租户路由的客户端在登录时携带 `tenant_id`，停止依赖 `X-Tenant-ID`。
4. 观察指标：登录请求携带 `tenant_id` 的比例、租户路由 401 的比例（用于识别仍在使用旧令牌或未选择租户的客户端）。
5. 回滚策略：回滚服务端版本后，旧版本仍按 `X-Tenant-ID` 解析租户，客户端若已停止发送该 Header，租户路由会返回 403 `TENANT.ACCESS_DENIED`。因此回滚需与客户端改造同步，或保留一个过渡期内继续发送 `X-Tenant-ID` 的客户端版本。

## Open Questions

- 登录时指定了不可用租户的响应码：当前设计选择与账号失败一致的 401 `AUTH.INVALID_CREDENTIALS` 以避免成员关系探测。若产品希望显式区分「租户不可用」与「凭据错误」，需要新增错误码，这会改变 `api-contracts` 的错误契约，应在实现前确认。
