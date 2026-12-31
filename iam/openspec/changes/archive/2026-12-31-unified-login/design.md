# Design

## Context

现有登录把可选 `tenant_id` 放在登录请求中，服务端验证成员关系后直接签发带作用域的令牌。新流程把“验证账号”和“选择租户”拆开：账号认证只负责证明用户身份，租户作用域在登录后由受保护端点按当前成员关系换取。

## Goals / Non-Goals

**Goals:** 登录入口只接收用户名与密码；登录后返回完整可切换租户与平台管理员标识；租户切换由服务端重新校验并原子返回新 Token 对和最新上下文；刷新保持既有租户作用域。

**Non-Goals:** 不自动为用户选择租户，不因平台管理员身份自动授予任意租户访问权，不接受客户端 Header 或业务参数直接指定作用域，不增加登出、令牌撤销或 Refresh Token 轮换。

## Decisions

### 1. 统一登录签发无租户作用域令牌

- `LoginRequest` 保留 `username` 与 password，通过 `deny_unknown_fields` 明确拒绝 `tenant_id` 等未知字段。
- 认证成功后在同一个数据库连接中读取 `tenant_members` 与 `tenants` 的 active 关系，按租户 ID 升序构造 `tenants`。
- `is_platform_admin` 只依据 active 用户的 active 平台角色分配计算；与租户成员关系独立。上下文是登录时快照，不替代受保护路由上的实时资格与权限校验。
- Access Token 与 Refresh Token 均不设置 `tenant_id`，`current_tenant_id` 为 `null`。

### 2. 受保护租户切换重新验证并换发令牌

- `POST /api/v1/auth/switch-tenant` 使用 `Authenticated` 策略，请求只接受 Snowflake `tenant_id` 并拒绝未知字段。
- 服务端重新确认全局用户、目标租户与唯一 active 成员关系；任一不满足统一返回 403 `TENANT.ACCESS_DENIED`，避免泄露成员状态差异。
- 成功后签发同时携带目标 `tenant_id` 的 Access/Refresh Token，并返回与登录同形的响应及最新 `auth_context`；原 Token 不撤销且作用域保持不变。
- 平台管理员若需进入某租户，仍必须具备该租户的 active 成员关系，避免平台治理资格隐式扩展为租户数据访问。

### 3. 刷新与安全边界

- Refresh 接口只接受原 Refresh Token；新 Access Token 沿用 Refresh Token 自身携带的可选租户作用域。
- 只有服务端在确认 active 成员关系后签发的 Token 才能形成租户作用域；`X-Tenant-ID`、查询参数和业务请求体均不能选择或覆盖作用域。
- 统一登录的无作用域令牌可以调用 `Authenticated` 的切换端点并访问不要求租户作用域的 Platform 路由，但访问 `Tenant` 策略路由时返回 401 `AUTH.AUTHENTICATION_REQUIRED`。

### 4. 前端协作契约

登录与切换响应必须同时通过 Token 字段与 `auth_context` 结构校验；前端保存完整上下文，工作台展示平台管理员标识与可切换租户。切换成功后以新 Token 对和新上下文原子替换会话，失败时保留原会话；退出或新登录期间迟到的旧刷新或切换结果不得覆盖当前会话。

## Risks / Trade-offs

- [认证上下文是登录时快照] → 受保护请求仍实时校验用户、成员、平台资格与权限；切换租户会返回最新上下文，状态变化后重新登录或切换即可刷新展示。
- [切换端点允许无租户作用域的已认证令牌调用] → 端点只签发经数据库重新确认成员关系的作用域，不接受客户端直接声明，未授权目标统一返回 403。
- [原 Token 未被撤销] → 既有无状态 Token 模型保持不变；旧 Token 只能维持原作用域，不能借切换操作扩大权限。

## Validation

- 单元与 HTTP 测试覆盖仅凭据登录、拒绝 `tenant_id`、响应上下文排序与平台标识、切换成功、未知或停用租户与成员、未认证调用、未知字段、刷新保留作用域及既有租户隔离边界。
- OpenAPI 路由与 Schema 测试、`cargo fmt --check`、完整 `cargo test --workspace` 均在隔离 PostgreSQL 环境通过。
