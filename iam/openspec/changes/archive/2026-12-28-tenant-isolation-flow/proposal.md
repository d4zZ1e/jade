# Proposal

## Why

当前受保护请求已经具备 Access Token 验证、active 用户/租户/成员检查和可信 `TenantContext`，但阶段职责仍混在 `crates/http`、`JwtSecurityBackend` 与 `MemberService::resolve_active` 中：`X-Tenant-ID` 在 User 状态校验前解析，disabled 用户携带非法 Header 会先收到 400；User 状态又由成员解析顺带检查，导致“验证 Token → 校验 User 状态 → 解析租户信息 → 校验 Tenant/Member 状态 → 构造可信上下文 → 校验管理权限及归属 → 执行带 `tenant_id` 的 SQL”缺少可独立验证的执行契约。需要在管理权限与归属模型落地前固定这条隔离管线，避免后续授权逻辑插入错误位置或绕过租户边界。

## What Changes

- 将受保护请求的租户隔离执行顺序固定为：验证 Bearer Access Token → 从数据库校验全局 User 为 `active` → 解析 `X-Tenant-ID` 候选租户 → 校验目标 Tenant 为 `active` 且存在唯一 `active` 成员 → 构造不可伪造的 `TenantContext` → 保留主体限流并调用现有授权钩子 → Handler/Service/Repository。
- 在 `SecurityBackend` 增加独立 User 状态校验接口；生产 `JwtSecurityBackend` 在 Token 验签后读取全局用户，不存在或非 `active` 时拒绝。`MemberService` 分开提供 User 状态与 Tenant/Member 作用域解析，成员解析不再重复承担 User 门禁。
- `X-Tenant-ID` 仅在 `Tenant` 策略且 User 校验通过后解析；非 `Tenant` 策略忽略该选择 Header。平台入口继续使用路径中的显式 `tenant_id`，并依赖独立 `Platform` 授权，不构造租户上下文。
- 保持对外拒绝语义收敛：Token 无效返回 401；`Tenant` 策略下 User、Tenant 或 Member 门禁失败仍统一返回 403 `TENANT.ACCESS_DENIED`，不新增错误码。User 状态拒绝现在优先于非法 `X-Tenant-ID` 的 400；active 用户携带非法 Header 仍返回 400。
- 明确后续管理权限及归属的扩展点：继续由 `SecurityBackend::authorize(&Principal, &str)` 在可信上下文构造后、Handler 前执行；本次不实现角色、权限授予或资源归属模型，生产端对 Platform/Tenant 具名权限保持默认拒绝。
- 固定数据访问边界：业务 SQL 只能在隔离门禁和授权通过后执行；租户内 SQL 只绑定 `TenantContext.tenant_id`，平台跨租户 SQL 只绑定经 `Platform` 授权验证的显式目标 `tenant_id`，请求体、查询参数或 Header 不得覆盖作用域。
- 更新 `request-security`、`identity-authentication`、`database-isolation`、`api-contracts` 规格，以及 OpenAPI、安全/架构文档和安全、隔离、集成测试；不新增数据库迁移、成员表约束或运行时依赖。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `request-security`: 固化租户隔离执行阶段、User 状态门禁、`X-Tenant-ID` 解析时机、可信上下文构造与授权扩展点。
- `identity-authentication`: 明确 Access Token 验签只得到候选用户 ID，受保护请求必须随后验证全局 User 仍为 `active`。
- `database-isolation`: 明确带 `tenant_id` 的业务 SQL 必须在可信上下文和授权门禁通过后执行，作用域不得由请求输入覆盖。
- `api-contracts`: 更新 `X-Tenant-ID` 的解析条件、非 `Tenant` 策略的忽略语义及认证/用户/租户错误优先级。

## Impact

- 代码：`crates/core/src/context.rs`、`crates/http/src/security.rs`、`api/src/auth/security.rs`、`api/src/member/service.rs`、`api/src/router.rs` 及对应测试。
- API 与文档：更新 `api/openapi.yaml`、`docs/http-security.md`、`docs/architecture.md`、`docs/authentication.md`、`docs/members.md` 中的执行顺序与 Header/错误说明。
- 数据与依赖：无迁移、无新表、无新依赖；`tenant_members` 的无外键关系、唯一约束、状态历史、显式恢复和现有 SQL 隔离规则保持不变。
- 兼容性：路由、权限名和状态码类别不变；既有实现中“禁用的全局用户携带非法 `X-Tenant-ID` 先返回 400”改为先按 User 门禁返回 403。
