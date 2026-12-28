# Design

## Context

动机与行为契约见 `proposal.md` 与四份 delta specs。当前实现中：

- `crates/core/src/context.rs` 定义 `RoutePolicy`、`SecurityBackend`、`Security`、不可伪造的 `TenantContext` 与 `Principal`。
- `crates/http/src/security.rs` 在单个 `authorize` 路由中间件内完成 Token 认证、`X-Tenant-ID` 解析、主体/租户上下文建立、主体限流、授权与 Handler 调用。
- `api/src/auth/security.rs` 的 `JwtSecurityBackend` 只验证 Access Token；其 `membership` 调用 `MemberService::resolve_active`，`authorize` 在生产组合中默认拒绝具名权限。
- `api/src/member/service.rs` 的 `resolve_active` 依次读取全局 User、Tenant 与唯一 active 成员，导致 User 状态检查隐式依赖成员解析。

当前顺序的实际问题是 `X-Tenant-ID` 在 User 状态检查前解析：disabled 用户携带非法 Header 会先得到 400，而且 User 状态与 Tenant/Member 状态无法分别验证。约束是保持现有模块边界、标准类型优先、不引入新依赖或迁移，并维持 `TenantContext` 只能由受控安全编排构造。

## Goals / Non-Goals

**Goals:**

- 让“Token 验证 → User 状态 → 租户选择解析 → Tenant/Member 状态 → 可信上下文 → 授权 → Handler/业务 SQL”的顺序在类型接口和 HTTP 行为上均可验证。
- 在 `Tenant` 策略下继续以统一 `403 TENANT.ACCESS_DENIED` 隐藏 User/Tenant/Member 的具体拒绝原因。
- 保证业务 SQL 不会在隔离门禁或授权失败时执行，且租户作用域只来自可信上下文或经独立授权的显式平台目标。
- 为后续管理权限及归属模型保留既有授权钩子，不提前引入权限存储或角色模型。

**Non-Goals:**

- 不实现角色、权限授予、资源归属、ABAC/RBAC 或平台管理员模型；生产端具名权限继续默认拒绝。
- 不新增数据库迁移、RLS、独立 Schema、成员外键或修改成员状态机。
- 不改变登录、刷新、Token 有效期、无状态撤销边界或主体限流位置。
- 不尝试中断已经在执行的请求；状态变化只保证后续请求重新校验。

## Decisions

### 1. 在 `SecurityBackend` 增加显式 User 状态门禁

扩展 `crates/core/src/context.rs` 的 `SecurityBackend`：

```rust
pub trait SecurityBackend: Send + Sync + 'static {
    fn authenticate(
        &self,
        bearer: Option<&str>,
    ) -> impl Future<Output = Result<IdentityEvidence, SecurityError>> + Send;

    fn validate_user(
        &self,
        user_id: SnowflakeId,
    ) -> impl Future<Output = Result<(), SecurityError>> + Send;

    fn membership(
        &self,
        user: SnowflakeId,
        tenant: SnowflakeId,
    ) -> impl Future<Output = Result<SnowflakeId, SecurityError>> + Send;

    fn authorize(
        &self,
        principal: &Principal,
        permission: &str,
    ) -> impl Future<Output = Result<(), SecurityError>> + Send;
}
```

`validate_user` 不提供默认成功实现，避免测试或未来后端漏掉门禁；现有测试后端与 `DenyAll` 需要显式实现。`Security` 增加：

```rust
pub async fn validate_user(
    &self,
    policy: RoutePolicy,
    identity: &Identity,
) -> Result<(), SecurityError>
```

语义如下：

- `Public` 直接成功；HTTP 中间件不会对 Public 调用它。
- `Tenant` 策略下后端拒绝统一映射为 `SecurityError::TenantDenied`，保持 403 `TENANT.ACCESS_DENIED` 且不暴露 User/Tenant/Member 中哪一项失败。
- `Platform`、`Authenticated`、`Internal` 策略透传后端错误；生产后端以 `SecurityError::Forbidden` 表示 User 不存在或非 active，对外为 403 `AUTH.PERMISSION_DENIED`。

`Security::establish` 改为依次调用 `authenticate`、`validate_user`、`establish_verified`，保证直接使用核心编排的调用方与 HTTP 路径语义一致。`establish_verified` 明确只负责 scope 与 Tenant/Member 解析，不再重复 User 状态查询；其前置条件是身份已完成 User 校验。

选择新增接口而不是把 User 查询塞进 `authenticate`，原因是：HTTP 需要区分 Token 失败（401）与 User 状态失败（`Tenant` 策略下 403 `TENANT.ACCESS_DENIED`、其他策略 403 `AUTH.PERMISSION_DENIED`），并保证 Header 解析严格位于 User 门禁之后。不新增 `SecurityError` 变体或自定义结果枚举；现有错误足以表达默认拒绝，也避免改变公共错误契约。

### 2. HTTP 中间件内顺序固定，不拆分成多层中间件

沿用 `crates/http/src/security.rs` 中的单个路由 `authorize` 中间件，按以下顺序执行：

1. `Public` 直接放行到 Handler。
2. 提取长度受限的 Bearer Token，调用 `security.authenticate`；失败返回 401，不查询 User、不解析 Header、不解析成员。
3. 调用 `security.validate_user(policy, &identity)`；失败立即返回，不解析 `X-Tenant-ID`。
4. 仅当 `policy == RoutePolicy::Tenant` 时解析 `X-Tenant-ID` 为正 Snowflake ID；格式非法返回 400。其他策略忽略该 Header 并传入 `None`。
5. 调用 `security.establish_verified(policy, identity, tenant)`：校验 scope，`Tenant` 策略调用后端成员解析并生成私有 `TenantContext`；失败返回 403。
6. 记录已认证的 `user_id` / `tenant_id` / `member_id` 字段；执行既有主体限流；调用 `security.authorize(&principal, permission)`。
7. 仅在授权通过后将 `TenantContext` 写入请求 Extension，并将 `Principal` 写回 `RequestContext`，随后调用 Handler。

把 `TenantContext` 放入请求 Extension 的时机后移到授权通过之后：它仍按顺序在授权前构造于 `Principal` 内，但任何授权前的中间件或下游逻辑都不能从 Extension 读取到可信租户作用域。主体限流保持在可信上下文构造后、授权前，属于独立的资源保护措施，不替代隔离门禁。

不增加多个 Axum 中间件层，是因为策略、权限和请求上下文需要共享同一个 `RouteSecurity` 状态；单函数顺序更便于用事件记录测试验证，也不会引入重复提取和层间状态传递。

非 `Tenant` 策略忽略 `X-Tenant-ID` 是对现有文档语义的收紧：该 Header 只定义于租户选择。`Platform` 路由仍从路径获取显式 `tenant_id`，在独立 `Platform` 授权和后续 Handler/Service 校验中处理，不通过 `TenantContext`。

### 3. 生产后端与成员服务的职责拆分

`api/src/auth/security.rs` 中 `JwtSecurityBackend` 增加 `UserService` 依赖：

```rust
pub(crate) struct JwtSecurityBackend {
    auth: AuthService,
    users: UserService,
    members: MemberService,
}
```

`api/src/router.rs` 从 `Services` 克隆 `user` 传入构造函数。`JwtSecurityBackend` 行为：

- `authenticate` 仍只固定验证 Access Token 并返回 `IdentityEvidence { user_id, .. }`；Token 本身不携带可信任的 active 状态。
- `validate_user` 调用 `UserService::get(user_id)`，仅当用户存在且状态为 `UserStatus::Active` 时成功；不存在、disabled 或查询/存储错误均默认拒绝为 `Forbidden`。不把 Token 声明或客户端 Header 当作状态来源。
- `membership` 改为调用 `MemberService::resolve_active_membership(user_id, tenant_id)`，只读取目标 Tenant 与 `(tenant_id, user_id)` 成员关系。
- `authorize` 保持现状：仅空权限的普通 `Authenticated` 可通过；`Platform`、`Tenant` 与具名权限继续默认拒绝。后续权限与归属模型只需替换此实现，不改隔离管线的位置。

`api/src/member/service.rs` 保持公开 `resolve_active(user_id, tenant_id)` 的完整语义，并将其拆为：

```rust
pub(crate) async fn resolve_active_membership(
    &self,
    user_id: SnowflakeId,
    tenant_id: SnowflakeId,
) -> Result<SnowflakeId, MemberError>
```

`resolve_active` 先检查 active User，再委托 `resolve_active_membership` 检查 active Tenant 与唯一 active 成员；`JwtSecurityBackend::membership` 因已通过显式 User 门禁，直接调用 `resolve_active_membership`。两者复用同一段 Tenant/Member 查询，避免在安全后端重复读取 User。不引入新领域类型；现有 `SnowflakeId`、`UserStatus`、`TenantStatus`、`MemberError` 与 `SecurityError` 已足够表达接口。

### 4. SQL 作用域与后续权限/归属扩展点

本次不修改 Repository 的 SQL 条件或数据库约束，继续依赖现有 `TenantContext` 与作用域化服务入口：

- 租户内 Service 方法只接收 `&TenantContext` 或从上下文读取 `tenant_id`；Handler 不读取请求体、查询参数或 Header 作为租户作用域。
- 租户内 Repository 的所有读取、写入、统计、分页和批量语句继续显式绑定 `tenant_id`；业务数据访问只在中间件放行后发生。
- 平台跨租户接口使用 `PrincipalScope::Platform` 与独立权限声明，目标 `tenant_id` 来自经校验的路径参数；不存在 `0`/负数特权租户。
- 权限与归属检查的当前唯一位置是 `SecurityBackend::authorize(&Principal, permission)`；当前不新增参数或 trait。若后续归属模型需要目标资源 ID，仅在授权层扩展输入，不得把归属判断下放到 Handler 后或省略 SQL 的 `tenant_id` 条件。

### 5. 错误映射与可观测性

错误顺序固定为：

1. Token 缺失、格式错误、签名错误、过期、错误受众或错误类型：401 `AUTH.AUTHENTICATION_REQUIRED`。
2. 有效 Token 但全局 User 不存在/disabled：`Tenant` 策略 403 `TENANT.ACCESS_DENIED`；其他策略 403 `AUTH.PERMISSION_DENIED`。
3. active User 但 `Tenant` 策略的 `X-Tenant-ID` 格式非法：400 `COMMON.BAD_REQUEST`。
4. `X-Tenant-ID` 缺失、Tenant 不存在/disabled、成员不存在/disabled/removed：403 `TENANT.ACCESS_DENIED`。
5. 授权钩子拒绝：403 `AUTH.PERMISSION_DENIED`。

日志沿用 `security.denied` 脱敏事件，不记录原始 Token、密码或 `X-Tenant-ID` 原值；新增测试只断言状态、错误码与阶段调用，不依赖错误 detail 暴露内部原因。数据库不可用导致状态无法确认时按失败关闭处理，不将不确定状态视为 active。

### 6. 并发与一致性边界

User、Tenant、Member 状态来自不同读取，不在一个长事务或行锁中跨阶段持有。请求只根据各读取时刻的已提交状态推进；若状态在两次读取之间或完成校验后变化，已经在途的请求可能继续执行，而后续请求会重新校验。这与现有无状态 Access Token 的撤销边界一致，也避免认证链路与成员管理写事务互相阻塞。

若未来要求严格的单快照一致性，可在成员解析层合并为只读事务或单条查询，但本次不引入跨服务事务、锁或新的抽象。User 校验对所有受保护策略生效，会给非 `Tenant` 路由增加一次有界主键读取；`Tenant` 请求则用该读取替代原先 `resolve_active` 内部的 User 读取，总查询次数不增加。

## Risks / Trade-offs

- [阶段拆分后 User 读取与 Tenant/Member 读取非原子] → 明确只承诺已提交状态检查与后续请求重查，不承诺即时撤销在途请求；通过并发测试和文档固定边界。
- [新增 `validate_user` 要求所有 `SecurityBackend` 实现显式适配] → 不提供默认成功方法，编译失败优于静默绕过；测试后端用受控实现验证顺序与默认拒绝。
- [`Tenant` 策略统一返回 `TENANT.ACCESS_DENIED` 可能掩盖故障原因] → 这是避免泄露用户/租户/成员状态的既有隐私取舍；内部保留结构化阶段日志，但不记录原始 Header 或 Token。
- [非 `Tenant` 策略忽略非法 `X-Tenant-ID` 会改变旧有的 400 行为] → 该 Header 本就不是其他策略的输入；在 OpenAPI、错误契约和回归测试中明确，平台仍严格使用路径 `tenant_id`。
- [授权钩子尚不区分权限与资源归属] → 通过明确顺序和“授权前不执行 Handler/业务 SQL”测试冻结扩展点，生产环境继续默认拒绝，避免以 active 成员关系冒充管理权限。
- [非 `Tenant` 路由新增一次 User 查询可能增加数据库负载] → 复用主键查询与连接池，保持有界；若未来需要缓存，必须保留状态变更后的实时失效语义，不纳入本次范围。

## Migration Plan

本次无数据库结构或数据迁移，不需要停机窗口。部署时按正常应用版本发布：

1. 先发布核心接口与生产后端实现，确保所有 `SecurityBackend` 实现都完成 `validate_user`，且 `JwtSecurityBackend` 装配注入 `UserService`。
2. 部署新版本后以只读请求验证：无效 Token 仍为 401；disabled User 在 `Tenant` 策略下优先返回 403 而非 Header 400；active User + 非法 Header 仍为 400；disabled Tenant/Member 为 403；具名权限仍默认拒绝且 Handler 无副作用。
3. 回滚仅需回退应用版本；没有数据回滚步骤。回滚后旧的 Header 解析先后顺序恢复，成员与租户数据不受影响。
