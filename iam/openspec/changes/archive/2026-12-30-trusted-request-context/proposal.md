# Proposal

## Why

当前受保护请求的租户作用域来自客户端提供的 `X-Tenant-ID` 请求头。服务端虽在令牌校验后逐级复核 User、Tenant 与 Member 状态，但请求携带的租户选择本身仍由客户端决定，且令牌内不含租户信息，导致「令牌即身份与作用域」这一入站契约无法成立：同一枚 Access Token 可被指向任意租户，也让令牌缺少自描述能力、无法在解码后独立判定作用域。

需要把租户绑定到令牌中：Access Token 携带 `user_id` 与可选的 `tenant_id`，中间件在验证 Token 合法且未过期后从令牌提取这两个值，再逐级校验用户、租户与成员关系，最终构造可信请求上下文并执行业务操作；不含租户作用域的令牌则走独立的平台与已认证主体分支。这样入站流程只依赖服务端签发的凭证，不再信任任何客户端声明的租户作用域。

## What Changes

- Access Token 声明新增可选 `tenant_id`：仅当客户端在登录时显式选择租户，服务端才在确认该租户为 `active` 且存在唯一 `active` 成员关系后写入该声明；令牌携带的租户成为该令牌唯一可信的租户作用域来源。
- 平台管理员独立于租户：平台资格由 active 平台角色单独判定，不要求任何租户成员关系。平台管理员登录时可不选择租户，取得不含租户作用域的令牌；凭该令牌访问 `Platform` 路由时按“令牌有效 → 全局用户 active → active 平台资格 → 平台域显式权限”验证，不构造 `TenantContext`，目标租户仍只来自路径中的显式 `tenant_id`。
- 令牌提取阶段成为独立门禁：Security 中间件在验签通过后从令牌提取 `user_id` 与 `tenant_id`，提取失败或令牌缺少租户作用域时直接拒绝，不进入用户、租户或成员校验。
- **BREAKING** 移除 `X-Tenant-ID` 请求头的租户选择语义：`Tenant` 策略不再解析该 Header，租户作用域只来自令牌。携带该 Header 的请求不再影响作用域，且不再因格式非法返回 400 `COMMON.BAD_REQUEST`。CORS 允许 Header 列表同步移除该 Header。
- 登录与刷新契约变更：登录请求体新增可选 `tenant_id`；未提供时一律签发不含租户作用域的令牌，不自动绑定租户，因此平台管理员与多租户用户都能正常登录；提供时仅在该租户为 `active` 且该用户存在唯一 `active` 成员关系时签发带该作用域的令牌，否则拒绝签发。刷新沿用签发时令牌中的租户作用域续签，不接受客户端指定租户。
- 凭据校验与成员关系查询保持独立：无租户作用域的令牌只能访问 `Platform`、`Authenticated` 与 `Internal` 策略路由，访问 `Tenant` 策略路由时因缺少可信租户作用域被拒绝；令牌是否携带租户作用域不影响平台资格与平台授权判定。
- 门禁顺序固化为：验证 Token 合法与未过期 → 提取 `user_id` 与可选 `tenant_id` → 校验全局 User 为 `active`；`Tenant` 策略随后校验目标 Tenant 为 `active` → 校验唯一 `active` 成员 → 构造可信 `TenantContext`；`Platform` 策略改校验 active 平台资格且不构造 `TenantContext`；主体限流 → 授权 → 业务操作。
- 错误语义保持收敛：令牌无效、过期或缺少可信租户作用域返回 401 `AUTH.AUTHENTICATION_REQUIRED`；User/Tenant/Member 门禁失败在 `Tenant` 策略下返回 403 `TENANT.ACCESS_DENIED`，其他策略返回 403 `AUTH.PERMISSION_DENIED`；授权失败返回 403 `AUTH.PERMISSION_DENIED`。不新增错误码。
- 既有平台与租户授权边界不变：平台目标租户仍只来自经验证的路径 `tenant_id`；令牌中的租户作用域不授予平台权限，平台主体不因令牌携带租户而获得租户域授权；平台角色也不替代租户成员门禁。

## Capabilities

### New Capabilities

- `trusted-request-context`: 入站可信上下文的建立契约——令牌承载身份与可选租户作用域、令牌提取门禁、逐级主体/租户/成员校验、平台主体独立于租户的验证、可信上下文的构造时机与错误优先级，以及业务操作只在完整可信上下文下执行。

### Modified Capabilities

- `identity-authentication`: JWT 声明新增 `tenant_id`，登录与刷新的租户作用域签发规则、租户作用域缺失令牌的可用范围，以及 Access Token 认证边界从「仅提取用户」扩展为「提取身份与租户作用域」。
- `request-security`: 租户隔离执行流程与 Access Token 接入认证中间件的顺序改为以令牌携带租户为唯一可信来源，`X-Tenant-ID` 选择语义被移除，中间件顺序中的租户解析阶段随之调整。
- `api-contracts`: 登录与刷新请求/响应契约新增租户作用域字段，`X-Tenant-ID` Header 参数从 OpenAPI 与 CORS 允许列表移除，错误优先级与响应 envelope 描述同步更新。
- `tenant-membership`: 成员关系校验的输入来源由客户端选择改为令牌携带的租户作用域，租户入口的作用域唯一来源表述同步更新。
- `authorization-model`: 授权域的租户标识来源由客户端选择改为令牌携带作用域，平台与租户授权域隔离的边界描述同步更新。

## Impact

- Rust 代码：`api/src/auth/`（`token.rs`、`domain.rs`、`service.rs`、`security.rs`、`dto.rs`）新增租户作用域声明的签发与提取；`api/src/member/` 的登录期成员解析与 `resolve_active_membership` 复用；`crates/http/src/security/routing.rs` 的授权中间件移除 `X-Tenant-ID` 解析并改由令牌证据驱动租户作用域；`crates/http/src/context/security.rs` 的 `SecurityBackend::authenticate` 证据类型扩展为携带 `tenant_id`；`crates/http/src/context/identity.rs` 的 `IdentityEvidence`/`Identity` 同步扩展。基础设施 crate 不写入 IAM 业务规则。
- 数据库：无 schema 与迁移变更。登录期租户校验复用既有 `tenants`、`tenant_members` 查询与 `tenant_members` 唯一约束 `(tenant_id, user_id)`；未指定租户时不查询成员关系。
- 依赖：不新增依赖，继续使用现有 `jsonwebtoken`、`sqlx` 与 `secrecy`。
- 配置与运维：不新增配置项。`auth.jwt_secret` 语义与密钥长度要求不变；签发流程变化不影响配置结构。
- API 与客户端：属**破坏性契约变化**。登录请求体新增可选 `tenant_id`，Access Token 新增 `tenant_id` 声明；客户端不再发送 `X-Tenant-ID`，租户路由的目标租户改由登录时选择的租户决定；同一用户访问不同租户需要以不同租户作用域登录换取令牌。
- 测试与文档：新增令牌租户作用域签发/提取/过期校验的单元测试、租户作用域缺失或失配的门禁顺序集成测试、跨租户令牌不可用于其他租户路由的隔离测试、平台管理员无租户作用域仍可验证平台路由且不替代租户成员门禁的测试；更新 `api/openapi.yaml`、`README.md` 与 `docs/authentication.md`、`docs/http-security.md`、`docs/members.md` 中的请求流程与 Header 契约描述。
