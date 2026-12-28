# Design

## Context

动机与范围见 `proposal.md`，行为契约见五份 delta specs。当前 `users` 是全局身份，`user_credentials` 独立保存凭据；`api/src/tenant/mod.rs` 与 `api/src/member/mod.rs` 仍是占位模块。生产 `JwtSecurityBackend` 已能验证 Access Token，但 `membership` 固定返回 `TenantDenied`，`authorize` 仍对 Platform、Tenant 与具名权限默认拒绝。`TenantContext` 只能由受控安全编排在成员校验成功后构造。

现有约束决定了实现方向：业务必须留在 `api`；跨模块只走公开服务接口；事务内所有写入与成功审计复用同一 `PgConnection`；迁移及运行账号权限必须最小化；不能通过请求体、查询参数或 `X-Tenant-ID` 直接制造可信上下文。

## Goals / Non-Goals

**Goals:**

- 在共享 Schema 中交付可审计、可回滚的租户和成员模型，成员关系不使用外键。
- 用显式状态机和唯一约束保留移除历史，恢复时复用原成员 ID。
- 让平台与租户内两条管理入口共享同一业务规则，同时保持不同授权边界与作用域来源。
- 将真实成员解析接入生产 `Tenant` 策略，且不改变登录 Token 本身不授予权限的原则。
- 用参数化查询、受影响行数、事务锁和最小 DML 权限证明全操作租户隔离。

**Non-Goals:**

- 不实现角色、权限分配、成员组或租户所有者模型；新增具名权限在独立授权实现前继续默认拒绝。
- 不引入邀请、申请、审批、邮箱验证或成员资料副本。
- 不实现 RLS、独立租户 Schema、跨数据库分片或数据库外键。
- 不改变全局用户、凭据、登录、刷新和 Token 有效期语义。

## Decisions

### 1. 模块边界与装配

沿用现有扁平模块布局，在 `api/src/tenant/` 和 `api/src/member/` 内按实际规模增加 `domain.rs`、`service.rs`、`repository.rs`、`dto.rs`、`handler.rs`、`router.rs`、`error.rs`，不创建空层或独立 Cargo crate。

- `tenant` 拥有 `tenants` 表，公开 `TenantService`、领域类型和 `TenantError`，repository 始终模块私有。
- `member` 拥有 `tenant_members` 表，公开 `MemberService`、领域类型和 `MemberError`；只通过 `TenantService` 与 `UserService` 验证引用，不直接查询 `tenants` 或 `users`。
- `MemberService` 持有可克隆的 `PgPool`、`Arc<SnowflakeGenerator>`、`AuditService`、`TenantService` 与 `UserService`。依赖方向为 `member → tenant/user/audit`，无反向依赖，不形成循环。
- `Services` 新增 `tenant` 与 `member`；`build_router` 以 `AuthService` 和 `MemberService` 构造生产 `JwtSecurityBackend`。`build_router_with_security` 保留，供路由测试注入具备指定权限的测试后端。
- 路由入口负责将已验证 `RequestContext` 转为平台 actor 或租户作用域；领域与服务不读取 HTTP Header。`crates/core` 和 `crates/http` 不增加租户或成员业务类型。

不为 `TenantCode`、`TenantName`、`MemberId` 等创建无行为 newtype；复用 `SnowflakeId`、`String`、`Option` 和 `Vec`。只有有限合法取值且直接决定状态约束的 `TenantStatus`、`MemberStatus` 使用枚举，其 wire/SQL 值固定为 snake_case。

### 2. 数据模型与迁移

新增可逆迁移 `202612280005_tenant_membership.up.sql`/`.down.sql`，不修改已发布迁移。

`tenants`：

- `id BIGINT PRIMARY KEY CHECK (id > 0)`。
- `code TEXT NOT NULL`，去除首尾空白并转 ASCII 小写后满足长度 3～64、格式 `^[a-z0-9][a-z0-9._-]{2,63}$`；命名唯一约束保证全局唯一。
- `name TEXT NOT NULL`，去除首尾空白后长度 1～128。
- `status TEXT NOT NULL DEFAULT 'active'`，CHECK 仅允许 `active`、`disabled`。
- `created_at`/`updated_at TIMESTAMPTZ NOT NULL`，应用更新时间，不增加通用触发器。

`tenant_members`：

- `id BIGINT PRIMARY KEY CHECK (id > 0)`。
- `tenant_id BIGINT NOT NULL CHECK (tenant_id > 0)`、`user_id BIGINT NOT NULL CHECK (user_id > 0)`。
- `status TEXT NOT NULL DEFAULT 'active'`，CHECK 仅允许 `active`、`disabled`、`removed`。
- `created_at`/`updated_at TIMESTAMPTZ NOT NULL`。
- 命名唯一约束 `UNIQUE (tenant_id, user_id)`，并建立 `(tenant_id, status, id)` 索引支持隔离列表和分页。
- **不创建任何外键**，尤其是到 `tenants(id)`、`users(id)` 的外键；不保存用户名、邮箱或展示名。

无外键是明确约束而非疏漏。现有用户与租户均无硬删除路径，新运行账号也无 DELETE 权限；成员写入在同一事务中通过 `TenantService::lock_existing` 与 `UserService::lock_existing` 验证两个引用后插入。这样应用可以避免正常路径产生孤儿关系，同时按需求保持共享 Schema 中间表的无外键设计。数据库仍负责主键、正 ID、状态、规范化租户编码和 `(tenant_id, user_id)` 唯一性。

迁移为 `iam_runtime` 显式撤销默认 DML 后重新授予：`tenants` 仅 SELECT/INSERT 及 `name`、`status`、`updated_at` 的 UPDATE；`tenant_members` 仅 SELECT/INSERT 及 `status`、`updated_at` 的 UPDATE；两表均无 DELETE、TRUNCATE 或 DDL 权限。`down` 只用于停机并具备备份/恢复方案时，按先成员后租户顺序删除表。

### 3. 领域模型与服务接口

计划公开以下最小接口，签名中的异步细节在实现时遵循现有服务风格：

```rust
pub enum TenantStatus { Active, Disabled }
pub enum MemberStatus { Active, Disabled, Removed }

pub struct Tenant {
    pub id: SnowflakeId,
    pub code: String,
    pub name: String,
    pub status: TenantStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub struct Member {
    pub id: SnowflakeId,
    pub tenant_id: SnowflakeId,
    pub user_id: SnowflakeId,
    pub status: MemberStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}
```

`NewTenant`/`TenantChanges` 与 `NewMember`/`MemberChanges` 承载服务输入；`TenantFilter`/`MemberFilter` 使用 `Option<TenantStatus>`、`Option<MemberStatus>`。`TenantChanges.name` 为 `Option<String>`（缺失或新值），`status` 为 `Option<TenantStatus>`；显式 `name: null` 在 DTO 层拒绝。`MemberChanges` 仅接受 `status`，不提供修改 `tenant_id`、`user_id` 的入口。

`TenantService` 提供：

- `create(NewTenant, AuditActor) -> Result<Tenant, TenantError>`
- `list(TenantFilter, PageRequest) -> Result<(Vec<Tenant>, Pagination), TenantError>`
- `get(SnowflakeId) -> Result<Tenant, TenantError>`
- `update(SnowflakeId, TenantChanges, AuditActor) -> Result<Tenant, TenantError>`
- `lock_existing(&mut PgConnection, SnowflakeId) -> Result<Tenant, TenantError>`，供成员模块在调用方事务中验证引用，不自行提交。

`MemberService` 提供两类入口，共享领域转换、repository 和审计逻辑：

- 租户内入口接收 `&TenantContext`：`list_for_tenant`、`get_for_tenant`、`add_for_tenant`、`update_for_tenant`、`restore_for_tenant`；`tenant_id` 只从上下文读取，签名中不存在可覆盖作用域的租户 ID 参数。
- 平台入口接收已由 `Platform` 路由验证的目标 `tenant_id`：`list_for_platform`、`get_for_platform`、`add_for_platform`、`update_for_platform`、`restore_for_platform`；服务先验证目标租户存在。
- `resolve_active(SnowflakeId user_id, SnowflakeId tenant_id) -> Result<SnowflakeId, MemberError>` 仅返回唯一 active 成员 ID；任一对象不存在、用户/租户/成员非 active 均统一映射为无权建立租户上下文。

租户内操作从 `&TenantContext` 读取 `tenant_id`、`identity().user_id()` 与 `member_id`；请求关联 ID 由 Handler 从同一个已验证 `RequestContext` 传入。现有 `AuditActor` 继续表示平台操作者，不改变已有公开调用；不新增可被客户端反序列化的可信类型。tenant 路由 Handler 只接受 `PrincipalScope::Tenant` 且带 `TenantContext` 的 `RequestContext`，否则返回 403。

### 4. 成员状态机与显式恢复

状态转换在锁定成员行后判断，规则固定如下：

| 当前状态 | 请求 | 结果 |
|---|---|---|
| 无记录 | `POST members` | 新建 `active` |
| `active` | 任意 `POST members` | 409 `MEMBER.ALREADY_EXISTS` |
| `disabled`/`removed` | 任意 `POST members` | 409 `MEMBER.ALREADY_EXISTS`，不隐式恢复 |
| `active` | PATCH `disabled` 或 `removed` | 转为目标状态并审计 |
| `disabled` | PATCH `active` 或 `removed` | 转为目标状态并审计 |
| `active`/`disabled`/`removed` | PATCH 同一状态 | 200 幂等返回，无写入、无成功审计 |
| `removed` | PATCH `active` 或 `disabled` | 409 `MEMBER.INVALID_TRANSITION` |
| `removed` | restore | 转为 `active`，保持 ID 与 `created_at` |
| `active`/`disabled` | restore | 409 `MEMBER.INVALID_TRANSITION` |

`POST members` 只接受 `{ "user_id": "<id>" }`。移除不调用 DELETE 或删除行；再次加入必须先定位原成员记录，再调用显式 restore，因此 `id`、`tenant_id`、`user_id`、`created_at` 始终不变，只有 `status` 与 `updated_at` 变化。该设计把“移除历史保留”和“重新加入沿用 ID”固化为可测试的状态约束，而不是依赖客户端记忆旧 ID。成员列表默认包含全部状态，可显式按状态过滤，便于查找 `removed` 记录。

### 5. 双入口、权限与错误

接口如下，所有 ID 在 JSON 中为十进制字符串：

| 入口 | 方法与路径 | 策略与权限 |
|---|---|---|
| 平台租户 | `GET /api/v1/tenants`、`GET /api/v1/tenants/{tenant_id}` | `Platform` + `platform.tenants.read` |
| 平台租户 | `POST /api/v1/tenants`、`PATCH /api/v1/tenants/{tenant_id}` | `Platform` + `platform.tenants.write` |
| 平台成员 | `GET /api/v1/tenants/{tenant_id}/members`、`GET .../{member_id}` | `Platform` + `platform.members.read` |
| 平台成员 | `POST .../members`、`PATCH .../{member_id}`、`POST .../{member_id}/restore` | `Platform` + `platform.members.write` |
| 租户成员 | `GET /api/v1/tenant/members`、`GET /api/v1/tenant/members/{member_id}` | `Tenant` + `tenant.members.read` |
| 租户成员 | `POST /api/v1/tenant/members`、`PATCH .../{member_id}`、`POST .../{member_id}/restore` | `Tenant` + `tenant.members.write` |

列表统一使用 `PageRequest`，租户排序白名单为 `code`、`name`、`status`、`created_at`、`updated_at`、`id`，成员再增加状态过滤；成员排序白名单为 `status`、`created_at`、`updated_at`、`id`，默认并始终追加 `id`。成员 DTO 只含白名单字段。租户成员 DTO 和查询拒绝未知字段，尤其不接受 `tenant_id`；平台成员 DTO 也不接受可修改 `tenant_id`、`user_id` 的 PATCH 字段。

错误使用统一 Problem Details：

- `TENANT.NOT_FOUND` 404、`TENANT.CODE_CONFLICT` 409、`TENANT.VALIDATION_FAILED` 422。
- `MEMBER.NOT_FOUND` 404、`MEMBER.ALREADY_EXISTS` 409、`MEMBER.INVALID_TRANSITION` 409、`MEMBER.USER_NOT_FOUND` 404、`MEMBER.VALIDATION_FAILED` 422。
- 未认证沿用中间件 401；已认证但 scope、权限或租户归属不符返回 403。租户策略解析不泄露成员是 disabled、removed 还是不存在。

`resolve_active` 的内部失败对外统一为 `SecurityError::TenantDenied`；平台/租户成员 API 的独立错误不经过该映射。新增具名权限只在通过独立 Authorization 后开放：本次不增加角色/权限存储，因此生产组合中的 `authorize` 仍默认拒绝新权限；测试通过受控 `SecurityBackend` 注入权限并验证 Handler 只在授权通过后执行。这是与现有平台用户端点一致的边界。

### 6. 生产成员解析与可信上下文

`JwtSecurityBackend` 新增 `MemberService` 依赖，`SecurityBackend::membership(user, tenant)` 调用 `resolve_active`。成功时返回数据库中的成员 ID，由 `iam_core` 现有只读构造路径生成 `TenantContext`；失败时返回 `TenantDenied`。客户端仍不能构造或反序列化 `TenantContext`。

解析按以下语义执行：

1. HTTP Authentication 阶段先验证 Access Token，失败时不解析 `X-Tenant-ID`。
2. `X-Tenant-ID` 只解析为候选正 Snowflake ID；格式非法返回 400，缺少时租户上下文解析拒绝。
3. 通过 `MemberService` 检查租户 active、成员 active、全局用户 active，并返回唯一成员 ID；任一不满足都返回 403。
4. `TenantContext` 仅作为请求 Extension 和 `Principal` 内的租户作用域存在；主体限流、独立权限授权和 Handler 仍按原顺序执行。

因此成员或租户被 disabled/removed 后，后续请求即使持有尚未过期的 Access Token 也必须在 Handler 前重新读取数据库并拒绝；已经执行中的请求不承诺被即时中断。解析由三次有界服务读取组成，不把跨模块表名写入 `member` repository；由于所有对象均无硬删除，并发状态变更最多导致请求基于检查时刻的已提交状态继续，下一次请求重新判断，满足现有 Token 无状态撤销边界。

### 7. 事务、并发与审计

创建租户、更新租户、创建成员、成员状态转换和 restore 均在单一 `PgPool` 事务中执行：

- 先在事务外完成字段与分页校验；状态转换在事务内锁定成员行后再校验，不能以锁定前的状态做最终判断。
- 创建成员时在同一事务中锁定并验证目标租户与全局用户，再插入成员；唯一约束作为并发最终防线。冲突映射为 `MEMBER.ALREADY_EXISTS`。
- 更新与 restore 的 SQL 同时包含 `tenant_id` 和 `id`，检查受影响行数；零行映射为 `MEMBER.NOT_FOUND`，不执行后续审计成功写入。
- 成功业务写入与 `AuditService::record_success` 使用同一连接并一起提交；审计失败必须回滚业务。事务回滚后再独立尝试失败审计，失败原因只用固定枚举，原始 SQL 错误不入库。

审计动作固定为 `tenant.create`、`tenant.update`、`member.create`、`member.update`、`member.restore`。平台租户操作的 `actor_type` 为 `platform`，平台成员操作记录目标 `tenant_id`；租户入口操作使用 `actor_type: tenant`、`tenant_id: TenantContext.tenant_id`、`actor_id: identity.user_id`。`before_data`/`after_data` 只允许 `status` 等现有白名单标量，不记录用户名、邮箱、租户名称或原始错误文本。

### 8. 测试与契约验证

验证分为四层：

- 领域/DTO 单元测试：租户编码规范化、状态枚举、PATCH 三态、状态转换矩阵、响应白名单、restore 无请求体及租户入口拒绝 `tenant_id`。
- 真实 PostgreSQL 集成测试：迁移 up/down、约束、确认没有任何外键、唯一冲突、无孤儿事务、行锁下并发创建与状态转换、成功审计同事务回滚、失败审计独立持久化、运行账号无 DELETE/DDL 权限。
- 安全与 HTTP 测试：伪造 Token 在租户解析前拒绝；真实 active 成员生成 `TenantContext`；disabled/removed 成员、disabled 租户、disabled 全局用户都拒绝；跨租户 ID 返回 404 且列表计数不含他租户；平台与租户入口权限矩阵及 Handler 无副作用。
- 契约测试：更新 `api/openapi.yaml`、`api/tests/openapi.rs` 与 HTTP 路由测试，逐项匹配路径、方法、策略、权限、状态码、错误码和分页；生成新的 SQLx 离线元数据并执行 `cargo sqlx prepare --workspace --check`、fmt、clippy、workspace tests 与 OpenAPI 校验。

不新增依赖。`tenant`/`member` 的动态列表继续使用 `QueryBuilder` 绑定参数和静态排序映射；固定查询使用 SQLx 编译期检查宏。

## Risks / Trade-offs

- [无外键允许数据库管理员直接写入孤儿成员] → 正常应用路径使用同事务引用检查，用户与租户无硬删除，运行角色无 DELETE；通过真实数据库测试、最小权限和恢复检查约束运维操作，不把应用保证误写为数据库外键保证。
- [成员解析与状态变更并发] → 检查失败立即拒绝，检查成功后可能已有状态变更提交；与无状态 Access Token 的撤销边界一致，下一次请求重新查询，不声称撤销在途请求。
- [生产具名权限仍默认拒绝] → 不把 active 成员关系误当作管理权限；先交付真实上下文与可测试 API，后续授权模型提供独立权限来源。
- [平台与租户双入口产生规则漂移] → 两个入口复用同一 `MemberService`、领域状态机和 repository，仅在作用域来源与权限声明处区分。
- [共享 Schema 依赖所有查询显式带 tenant_id] → 服务入口不暴露租户内自由 tenant_id 参数，仓储条件、count 和分页共享同一作用域构建逻辑，并用跨租户矩阵测试覆盖。
- [无硬删除会长期保留 removed 行] → 这是历史与 ID 复用需求的有意结果；列表过滤、索引和后续归档策略另行设计，不把状态移除实现为物理删除。

## Migration Plan

1. 新增 `202612280005_tenant_membership.up.sql`/`.down.sql`，先在隔离 PostgreSQL 验证 up、status、约束、权限、down 与重新 up，确认旧迁移校验和不变。
2. 实现领域、服务、repository、路由、成员解析、OpenAPI 和 SQLx 离线元数据，执行本轮新增的真实数据库、HTTP 与安全测试。
3. 部署时停止写入并备份，使用独立迁移账号执行 `migrate up`，确认 `tenant_members` 无外键而唯一约束与运行权限生效，再启动新版本；`serve` 继续只读检查迁移完整性。
4. 该迁移仅新增表和权限，不改写既有用户、凭据与审计数据。回滚必须停止服务、确认备份与恢复计划并执行 down；down 会删除全部租户与成员数据，不作为常规降级。应用回滚到旧版本前无需转换既有表，但应确保新版本写入数据已按恢复方案保留。
