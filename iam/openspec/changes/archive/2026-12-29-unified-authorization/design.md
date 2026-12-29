# Design

## Context

动机与范围见 `proposal.md - Why`，行为契约见 12 份 delta specs。当前实现提供了以下可复用基础：

- `iam_core::Security` 已固定请求处理顺序：验证 Access Token、校验全局 `User` 为 active、`Tenant` 策略解析 `X-Tenant-ID` 并验证 active 租户与唯一 active 成员、构造 `TenantContext`、主体限流、调用 `SecurityBackend::authorize`。
- `api/src/auth/security.rs` 的 `JwtSecurityBackend::authorize` 只接受 `(Principal, permission: &str)`，当前对具名权限默认拒绝；`api/src/role`、`permission`、`resource` 仍是占位模块。
- 业务模块通过 `api/src/state.rs` 的 `Services` 装配，repository 保持模块私有；成功业务写入与成功审计共享同一事务，跨模块只走公开服务接口。
- `tenants`、`tenant_members`、`users`、`user_credentials` 与 `audit_events` 已存在；`tenant_members` 明确无外键，新迁移不得修改已发布文件，但可以新增授权表及补充唯一约束。
- 当前路由使用点分权限字符串（如 `platform.tenants.read`、`tenant.members.read`），它们从未在生产 Casbin 模型中获得授权，因此本次可以直接替换，无需为旧字符串保留宽松别名。

## Goals / Non-Goals

**Goals:**

- 由 `casbin-rs` 唯一负责 RBAC with Domains 的匹配与权限并集求值，所有缺省路径失败关闭。
- 让平台域与租户域从数据库约束、授权快照、主体构造到路由声明全程分离。
- 提供可管理、可并发控制、可审计的角色、权限授予和角色分配；系统角色由可信初始化维护。
- 确保资源归属和租户约束始终从数据库读取，并在单资源、列表、搜索、统计、导出和批量操作中先于数据暴露或副作用执行。
- 保持改动适合现有模块化单体，不新增 crate 或通用规则引擎抽象。

**Non-Goals:**

- 不实现角色继承、权限委派、临时授权、条件属性策略、ABAC、通配符权限、deny 规则或跨域超级管理员。
- 不实现资源实例同步、业务表统一基类、通用 ORM 过滤器、菜单/按钮管理系统或前端鉴权。
- 不把 Casbin 策略表作为主业务模型的替代品；角色、授权、归属和状态仍由领域表和约束维护。
- 不做多实例策略缓存、pub/sub 失效、Redis 或分布式锁；初始实现以数据库一致快照换取跨实例安全一致。

## Decisions

### 1. 模块边界与依赖

沿用 `api/src` 垂直模块，不新增 crate：

- `api/src/resource/`：拥有 `resources` 与 `permissions` 两张目录表，提供可信静态声明、`CatalogService::sync`、目录查询与按 code 查找 active 定义。`ResourceScope` 与状态枚举用于约束有限语义；Resource/Permission 结构体是服务边界 DTO 与持久化模型，不能只用裸字符串表达多项约束。
- `api/src/role/`：拥有 `roles`、`role_permissions`、`tenant_member_roles`、`platform_user_roles`，实现角色 CRUD、系统保护、角色权限授予/撤销、成员/平台用户角色分配，以及按可信域查询 active 角色和授权关系。它通过公开的 `CatalogService` 校验权限，通过 `MemberService`、`UserService` 校验分配目标，不直接查询其他模块表。
- `api/src/permission/`：不拥有业务表；持有内嵌的 Casbin 模型和 `AuthorizationService`，依赖 `RoleService` 与 `CatalogService` 构造请求级策略快照并执行 `enforce`，同时提供资源归属硬约束 helper。模板驱动或自写字符串匹配不会出现在本模块。
- `api/src/auth/security.rs`：保留 `JwtSecurityBackend` 的 Token、用户、成员职责；`authorize` 委托 `AuthorizationService`。平台资格通过新增的 `SecurityBackend::platform_access(user_id)` 查询可信平台角色，生产实现不信任 JWT 自报字段。
- `api/src/state.rs` / `router.rs`：`Services` 增加 `resource`、`role`、`permission` 服务；构建顺序为 `resource -> role -> permission -> auth security`，不存在反向依赖。

依赖方向固定为 `permission -> role -> resource/member/user/audit`，`auth -> permission/user/member`。`crates/core` 只扩展安全后端 trait，不包含角色、权限或资源业务类型；`crates/http` 只负责策略路由和错误归一化。

### 2. Rust 类型与公开接口

领域类型仅在有有限取值或多字段语义时定义：

```rust
pub enum ResourceScope { Platform, Tenant }
pub enum ResourceStatus { Active, Disabled }
pub enum PermissionStatus { Active, Disabled }
pub enum RoleStatus { Active, Disabled }

pub struct Resource {
    pub id: SnowflakeId,
    pub code: String,
    pub name: String,
    pub scope: ResourceScope,
    pub status: ResourceStatus,
    pub description: Option<String>,
}

pub struct Permission {
    pub id: SnowflakeId,
    pub resource_id: SnowflakeId,
    pub resource_code: String,
    pub scope: ResourceScope,
    pub action: String,
    pub code: String,
    pub status: PermissionStatus,
}

pub struct Role {
    pub id: SnowflakeId,
    pub tenant_id: Option<SnowflakeId>,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub status: RoleStatus,
    pub is_system: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub version: i64,
}
```

`tenant_id = None` 只表示平台角色，非空只表示该租户的角色。内部持久化使用与 `tenant_id` 绑定的非空 `domain`（`platform` 或 `tenant:<id>`）作为 Casbin 域和复合外键键；`domain` 不替代 API 的 `tenant_id`，也不暴露给客户端。不会建立 `RoleId`、`PermissionCode` 等仅包裹字符串的 newtype；合法的正整数继续使用 `SnowflakeId`。

输入使用现有服务风格：

```rust
pub struct NewRole { pub code: String, pub name: String, pub description: Option<String> }
pub struct RoleChanges {
    pub name: Option<String>,
    pub description: Option<Option<String>>, // None 缺失；Some(None) 清空
    pub status: Option<RoleStatus>,
    pub version: i64,
}
```

`CatalogService` 提供 `sync`、`list_active_assignable(scope, ...)`、`get_active_permission(code)`；`RoleService` 提供角色 CRUD、`grant_permission`、`revoke_permission`、`assign_member_role`、`unassign_member_role`、`assign_platform_user_role`、`unassign_platform_user_role`、`has_active_platform_role`。需要同事务读取时，沿用 `lock_existing` 风格提供 `*_in_tx(&mut PgConnection, ...)`，repository 与 SQL Row 仍不公开。

`SecurityBackend` 移除可由身份证据直接置为 true 的 `platform` 布尔值，新增：

```rust
fn platform_access(
    &self,
    user_id: SnowflakeId,
) -> impl Future<Output = Result<(), SecurityError>> + Send;
```

`Security::establish_verified` 在 `RoutePolicy::Platform` 分支调用它，只有数据库存在 active 平台角色分配时才构造 `PrincipalScope::Platform`；随后仍须通过精确的平台域权限码求值。`Tenant` 分支完全不调用平台资格检查，避免平台资格渗入租户上下文。

### 3. 数据库模型与迁移

新增 `migrations/202612290001_unified_authorization.up.sql` / `.down.sql`，并在同一迁移中为 `tenant_members` 增加 `UNIQUE (tenant_id, id)`，供成员角色分配复合外键引用。已发布迁移保持不变。

#### 目录表

- `resources`：`id BIGINT PRIMARY KEY CHECK (id > 0)`；`code TEXT NOT NULL UNIQUE`，形如 `iam:role` / `platform:tenant`；`name TEXT NOT NULL`；`scope IN ('platform','tenant')`；`status IN ('active','disabled')`；可空 `description`；UTC 时间戳。命名 CHECK 约束格式、非空、scope 与 status。
- `permissions`：`id BIGINT PRIMARY KEY`；`resource_id REFERENCES resources(id) ON DELETE RESTRICT`；`action`；全局唯一 `code`，形如 `iam:role:read`；`status IN ('active','disabled')`；UTC 时间戳；`UNIQUE (resource_id, action)`。应用同步时强制 `code = resource.code || ':' || action`，并校验三段式格式；数据库唯一约束阻止重复安全语义。
- 目录表不保存业务实例；实例归属仍由各业务表维护。

#### 角色与授权表

- `roles`：`id`、可空 `tenant_id`（非空时外键到 `tenants(id) ON DELETE RESTRICT`）、非空 `domain`、`code`、`name`、可空 `description`、`status`、`is_system`、`created_at`、`updated_at`、`version > 0`。命名约束强制：
  - `domain = 'platform'` 当且仅当 `tenant_id IS NULL`；
  - 租户角色的 `domain = 'tenant:' || tenant_id::text`；
  - `UNIQUE (domain, code)` 实现租户内唯一，并同时定义平台域唯一；
  - `UNIQUE (domain, id)` 与 `UNIQUE (tenant_id, id)` 供组合外键引用。
- `role_permissions`：`id`、可空 `tenant_id`、`domain`、`role_id`、`permission_id`、`granted_by`、`created_at`。`FOREIGN KEY (domain, role_id) REFERENCES roles(domain, id)` 始终验证角色域；租户行还必须满足非空 `tenant_id` 与 `FOREIGN KEY (tenant_id, role_id) REFERENCES roles(tenant_id, id)`。CHECK 约束保证平台行的 `tenant_id IS NULL`、租户行的 `domain`/`tenant_id` 一致；`UNIQUE (domain, role_id, permission_id)` 使重复授予可幂等收敛。作用域匹配（tenant 角色只能授 tenant 权限）在授予事务和加载策略时都验证。
- `tenant_member_roles`：`id`、非空 `tenant_id`、`domain`、`member_id`、`role_id`、`assigned_by`、`created_at`。`FOREIGN KEY (tenant_id, role_id)` 与 `FOREIGN KEY (tenant_id, member_id)` 保证角色和成员都属于同一租户；`UNIQUE (tenant_id, member_id, role_id)` 防止重复分配。成员无硬删除，disabled/removed 期间分配保留但永不产生有效授权。
- `platform_user_roles`：`id`、非空 `user_id REFERENCES users(id)`、`role_id`、`domain CHECK (domain = 'platform')`、`assigned_by`、`created_at`。`FOREIGN KEY (domain, role_id) REFERENCES roles(domain, id)` 保证只能分配平台角色；`UNIQUE (user_id, role_id)` 防止重复分配。

运行角色 `iam_runtime` 对目录表按 seed 需要授SELECT/INSERT/列级 UPDATE，不开放运行期目录写 API；对授权表只授完成角色维护、授予/撤销和分配/取消所需的 SELECT/INSERT/UPDATE/DELETE，不授 TRUNCATE/DDL。角色表只允许更新 `name`、`description`、`status`、`updated_at`、`version` 列，运行账号无法直接改写 `id`、`tenant_id`、`domain`、`code`、`is_system`。增加数据库 trigger 拒绝删除 `is_system = true` 的角色；其余业务守卫（系统角色不可 PATCH/授予权限、未分配角色才可 DELETE）仍由同一事务内的服务逻辑执行。

down 迁移按依赖逆序删除新表与 `tenant_members` 新增唯一约束，仅用于停机、备份与显式回退；审计事实不被删除。

### 4. 权限目录与可信同步

目录声明位于 `api/src/resource/catalog.rs`，使用一个 `&'static [PermissionDefinition]` 列表描述每条权限的 `resource_code`、`resource_name`、`scope`、`resource_description`、`action`；资源按 `resource_code` 分组，完整权限码由 `format!("{resource_code}:{action}")` 生成。这样保留单一来源，不增加独立 DSL 或多层 trait。

同步规则：

1. 校验静态声明无重复资源/权限码、资源码两段式、动作合法、权限码三段式且无通配符。
2. 在单一事务中按 `code` upsert Resource；已存在记录的 `scope` 不得改变，否则整体失败。
3. 按 `code` upsert Permission；保留 ID，更新描述/状态；目录中已移除的权限只设为 `disabled`，不删除也不把 code 重新解释。
4. 目录变更写 system 审计并提交；并发 seed 用固定键事务 advisory lock 或唯一约束收敛，失败可安全重跑。

`api-server seed` 从当前 no-op 改为可信初始化入口：加载数据库配置、使用显式 `snowflake.worker_id` 生成 ID、同步目录与系统角色模板，不启动 HTTP，也不要求 JWT 密钥；`serve` 不自动同步目录或创建角色。系统角色模板只列出明确 permission code，不使用通配符；本阶段为平台域创建 `platform_admin`（全部平台管理权限）并为已存在租户创建 `tenant_admin`（全部租户 IAM 管理权限）。新建租户在下次可信 seed 前没有 `tenant_admin`，保持默认拒绝而非由租户请求自动授权。`seed --platform-admin-user-id <id>` 是本地可信 bootstrap 选项，用于验证 active 用户后分配初始平台角色；该选项不接受来自 HTTP 的调用。

### 5. Casbin 模型与请求级策略快照

工作区增加 `casbin`（固定为 3.x 系列并写入 `Cargo.lock`，仅启用 `runtime-tokio` 等实际需要的特性，不启用 async-std 运行时）。模型文本内嵌在 `api/src/permission/`，使用标准 RBAC with Domains 结构：

```ini
[request_definition]
r = sub, dom, obj, act

[policy_definition]
p = sub, dom, obj, act

[role_definition]
g = _, _, _

[policy_effect]
e = some(where (p.eft == allow))

[matchers]
m = g(r.sub, p.sub, r.dom) && r.dom == p.dom && r.obj == p.obj && r.act == p.act
```

- subject 使用 `user:<id>` 与 `role:<id>`，domain 使用 `platform` 或 `tenant:<id>`，`obj` 为 Resource code（如 `iam:role`），`act` 为 action（如 `read`）。
- `g` 只装载 active 角色分配；不写入角色到角色的 `g`，因此没有隐式层级。`p` 只装载 active 角色、active 权限、active Resource 且 scope 匹配的授予；没有 deny policy 和通配符。
- `casbin::Enforcer` 不是线程安全的全局对象，因此不把可变 Enforcer 放入共享状态。每次授权在 `REPEATABLE READ READ ONLY` 事务中取得一致快照，通过 `RoleService` 和 `CatalogService` 的公开事务方法读取必要行，创建请求局部 `Enforcer` + `MemoryAdapter` 注入 `g`/`p` 后调用 `enforce((user_subject, domain, resource_code, action))`。允许决策仅来自 Casbin 返回的 `true`，任何加载错误、无权限定义或 `false` 都拒绝。
- 该方案不做进程内缓存，撤销角色、权限或禁用角色对下一个请求立即生效，也不存在实例间缓存不一致；代价是每次授权增加有界只读查询，后续只能在证明不会保留旧权限后优化。

### 6. 路由授权、主体与硬门禁顺序

保留现有中间件顺序，不把资源归属判断移到 Handler 之后：

1. 现有 Authentication、active User、Tenant/Member 解析和主体限流保持原位。
2. `Platform` 路由在 User active 后调用 `platform_access(user_id)`，只有存在 active 平台角色分配才构造平台 principal；`Tenant` 路由不会查询平台资格，只使用 `TenantContext`。
3. 路由声明的权限码必须是目录中已注册的 `namespace:resource:action`。`AuthorizationService::authorize(principal, permission_code)` 从目录解析定义，验证权限 `scope` 与 principal 域一致，再运行 Casbin；`Authenticated` 路由仅在权限为空时沿用现有空权限语义，`Platform`/`Tenant`/具名权限缺 allow 均拒绝。
4. `authorization` 通过后 Handler 才能执行；业务服务从可信数据库读取资源归属，做归属/租户校验后才会返回数据或产生副作用。

平台管理员即便拥有平台角色，也不会因此生成 `TenantContext`。调用 `/api/v1/tenant/*` 仍必须按 `Tenant` 策略完成 active 成员解析，并只使用该租户域的角色；平台跨租户接口使用独立路由、独立平台权限与显式 path `tenant_id`，不把路径目标写入 `TenantContext`。

### 7. 资源归属与全操作隔离

`AuthorizationService` 提供同步的归属硬约束 helper：

```rust
pub enum OwnershipRule { TenantWide, OwnerOnly }

pub(crate) fn ensure_ownership(
    &self,
    principal: &Principal,
    target_tenant_id: SnowflakeId,
    owner_id: Option<SnowflakeId>,
    rule: OwnershipRule,
) -> Result<(), SecurityError>;
```

`OwnershipRule` 只表达两种稳定的、不可由租户配置的语义：同租户可见，或还必须匹配可信记录的 owner。`target_tenant_id` 必须来自 `TenantContext` 或平台路由经 `TenantService` 验证的 path，不接受 DTO 字段。Tenant principal 的上下文租户必须与目标一致；`OwnerOnly` 还要求可信 `owner_id == identity.user_id`。Platform principal 可用于显式平台目标上的 `TenantWide` 操作，但同样不能因拥有更高角色而绕过 `OwnerOnly`；Authenticated/Internal 等其他 principal 一律拒绝。需要不可见时由拥有资源的模块把 `SecurityError::Forbidden` 映射为 404，避免泄露存在性。

执行规则由拥有业务表的模块承担，因为只有该模块能安全构造 SQL：

- 单资源读取、更新、删除/恢复：同一事务内先按可信作用域/ID查询并锁定，行中的 `tenant_id`/`owner_id` 传给 `ensure_ownership`，通过后才返回或写回；跨租户 ID 零行统一映射 404。
- 列表、搜索、统计、count、聚合、导出：在进入 count/page/聚合/导出构建器前把可信 `tenant_id` 和必要的 `owner_id` 绑定为 SQL 条件；过滤、搜索、排序和分页共享同一条件，绝不查询全量后在 Rust 中 `retain`。现有用户、租户、成员列表改用同一作用域构造方式，并补齐真实数据库隔离测试。
- 批量操作：在同一事务中按可信作用域与归属谓词锁定所有目标；目标集合与预期不一致或任一目标不满足 owner 约束时回滚整个批次，不返回部分成功。数量校验、归属复核和状态转换都在锁内完成。

本阶段生产 IAM 资源（角色、角色授权、角色分配、成员）按 `TenantWide` 处理，因为归属单位是租户；测试专用 `OwnerOnly` fixture 位于 `api/tests/ownership.rs` 与 `api/tests/fixtures/owner_only.sql`，覆盖单资源读取/写入/删除/恢复、同租户非 owner、跨租户、伪造 `tenant_id`/`owner_id`、平台角色越权、搜索/计数/统计/导出与批量原子回滚。`OwnerOnly` 校验与 SQL 绑定模式成为后续业务模块必须复用的安全契约，不建立通用反射式 ORM 层。

### 8. 角色生命周期、授权变更与 API

#### 角色

- 创建：规范化并校验 `code`/`name`/`description`，服务端固定 `is_system = false`、`status = active`、`version = 1`。租户由 `TenantContext` 提供；平台角色由平台端点固定在 `platform` 域。唯一冲突返回 409 `ROLE.CODE_CONFLICT`。
- 查询：按可信域分页和过滤，排序白名单 `code/name/status/is_system/created_at/updated_at/id`，列表计数与数据 SQL 条件一致。
- PATCH：DTO 使用三态 `description`；不可写字段（`id/tenant_id/code/is_system/created_at`）不出现在 schema 并拒绝未知字段。事务锁定角色行，校验 `is_system` 与 `version`，只有 `WHERE domain/id/version` 命中一行才保存并 `version = version + 1`。不匹配返回 412 `ROLE.VERSION_CONFLICT`。
- DELETE：仅允许非系统且没有成员/用户分配的租户或平台角色，携带当前 `version`；事务锁角色、检查分配、删除该角色的权限关系后删除角色并提交审计。仍有分配返回 409 `ROLE.IN_USE`；`is_system` 返回 409 `ROLE.SYSTEM_PROTECTED`。
- 系统角色：普通角色 PATCH/DELETE/授权/撤销接口都检查 `is_system` 并返回 409；只允许按普通分配规则给 active 主体分配/取消系统角色。

#### 权限授予与角色分配

- 授予/撤销先锁角色并检查系统保护，再经 `CatalogService` 解析权限并校验 active/scope 匹配；`INSERT ... ON CONFLICT DO NOTHING` 与 `DELETE` 返回的实际受影响行数决定是否写成功审计，重复请求幂等且不产生重复成功审计。
- 租户成员角色分配先在同一事务验证成员属于可信租户且为 active，再插入/删除带复合租户约束的关系；平台用户角色分配验证用户 active 且角色为平台域。角色不存在、跨租户或跨域目标返回 404/422，不泄露其他租户 ID。
- 禁用/移除成员不物理删除角色分配，但成员门禁会在构造 `TenantContext` 前拒绝对话；恢复成员是显式可信操作，之后角色是否有效仍取决于角色与授权的当前 active 状态。

#### 路由与权限码

现有路由的权限元数据全部替换，不保留点分别名：

| 现有操作 | 新权限码 |
|---|---|
| 用户读 / 创建 / 更新 | `platform:user:read` / `platform:user:create` / `platform:user:update` |
| 凭据读 / 写与撤销 | `platform:credential:read` / `platform:credential:write` |
| 租户读 / 创建 / 更新 | `platform:tenant:read` / `platform:tenant:create` / `platform:tenant:update` |
| 平台成员读 / 写 | `platform:member:read` / `platform:member:write` |
| 租户成员读 / 写 | `iam:member:read` / `iam:member:write` |

新增端点：

- 租户域：`GET /api/v1/tenant/permissions`（`iam:permission:read`）；`/api/v1/tenant/roles` 的 GET/POST 与 `/{role_id}` 的 GET/PATCH/DELETE（`iam:role:read|create|update|delete`）；`/{role_id}/permissions` 的 GET/POST 与 `/{permission_id}` 的 DELETE（`iam:permission:read|grant|revoke`）；`/api/v1/tenant/members/{member_id}/roles` 的 GET 与 `/{role_id}` 的 PUT/DELETE（`iam:role:read|assign`）。
- 平台域：`GET /api/v1/platform/resources`（`platform:resource:read`）；`GET /api/v1/platform/permissions`（`platform:permission:read`）；`/api/v1/platform/roles` 与 `/{role_id}` 的 CRUD（`platform:role:read|create|update|delete`）；`/{role_id}/permissions` 的 GET/POST 与 `/{permission_id}` 的 DELETE（`platform:permission:read|grant|revoke`）；`GET /api/v1/platform/users/{user_id}/roles` 与 PUT/DELETE `/{role_id}`（`platform:role:read|assign`）。
- 平台显式跨租户引导/分配：`GET /api/v1/platform/tenants/{tenant_id}/roles`、`GET /api/v1/platform/tenants/{tenant_id}/members/{member_id}/roles`（`platform:role:read`）；`PUT/DELETE /api/v1/platform/tenants/{tenant_id}/members/{member_id}/roles/{role_id}`（`platform:role:assign`）。这些路由先验证 path 中目标租户，再验证角色/成员属于该租户；`X-Tenant-ID` 被忽略，平台权限不会生成租户域权限。

资源目录没有运行期写路由；菜单/按钮配置不进入授权 API，也不被 `policy_route` 接受为权限来源。

### 9. 错误、事务与审计

- 路由层缺少权限仍返回 403 `AUTH.PERMISSION_DENIED`；租户上下文/成员门禁仍返回 403 `TENANT.ACCESS_DENIED`，错误优先级保持不变。
- 授权管理模块新增稳定错误：`ROLE.NOT_FOUND` 404、`ROLE.CODE_CONFLICT` 409、`ROLE.SYSTEM_PROTECTED` 409、`ROLE.IN_USE` 409、`ROLE.VERSION_CONFLICT` 412、`ROLE.VALIDATION_FAILED` 422、`PERMISSION.NOT_FOUND` 404、`PERMISSION.NOT_ASSIGNABLE` 422、`ROLE.ASSIGNMENT_TARGET_INVALID` 422。跨域或跨租户访问不返回存在性信息。
- 所有角色/授权写操作在一个事务中完成业务写入、锁/版本检查与成功审计；任何唯一冲突、版本冲突、保护错误或审计失败都回滚。回滚后失败审计使用独立连接和固定 `FailureReason`，不保存原始异常。
- 审计动作固定为 `role.create`、`role.update`、`role.delete`、`role.permission.grant`、`role.permission.revoke`、`role.assign`、`role.unassign`、`catalog.resource.sync`、`catalog.permission.sync`。租户操作 `actor_type = tenant` 且 `tenant_id` 来自可信上下文；平台操作 `actor_type = platform`；seed 使用 `actor_type = system`。`before_data`/`after_data` 只保留现有白名单中的 `code/name/status/version` 标量，不记录 description、完整请求体或错误文本。

### 10. 测试与契约验证

- Casbin 单元测试：active 角色权限取并集、无角色/disabled 角色/disabled 权限/未注册权限/撤销后拒绝、跨域不匹配、无通配符和隐式角色继承、同一用户不同租户角色互不污染。
- 领域与真实 PostgreSQL 集成测试：目录幂等同步与停用、role 唯一性与系统保护、复合外键/域约束、version 乐观锁并发、授予/撤销/分配幂等、事务审计回滚、`iam_runtime` 无越权 DDL/系统角色删除。
- HTTP/授权链路测试：平台资格来自 active 平台角色而非 JWT、平台主体调用租户路由必须成员校验、平台路径目标显式且忽略 `X-Tenant-ID`、平台管理员不自动获得租户域权限、`OwnerOnly` fixture 的同租户非 owner/跨租户/变量伪造/列表计数搜索导出/批量原子性。
- 契约测试：更新 `api/openapi.yaml`、`api/tests/openapi.rs` 与路由清单，逐项核对路径、方法、`x-route-policy`、`x-permission`、DTO 白名单、分页/version/错误码；新增路由常量与目录 code 集合断言完全一致，防止路由引用未注册权限。
- 全量门禁：`cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`SQLX_OFFLINE=true cargo build --workspace --locked`、`cargo test --workspace --locked`、`cargo sqlx prepare --workspace --check` 与 `python3 -m openapi_spec_validator api/openapi.yaml`。

## Risks / Trade-offs

- [每次请求构建 Casbin Enforcer 并读策略，增加查询与 CPU 开销] → 仅读取当前用户/域的策略和目录，使用有界索引查询与请求级快照；先保证撤销即时生效和跨实例一致，后续优化必须引入可信版本号且不能让旧权限继续通过。
- [平台与租户共用 `roles` 表可能被错误查询混淆] → 每张授权表保存与 `tenant_id` 校验绑定的非空 `domain`，Casbin 与 SQL 都同时过滤域；复合外键和直接 SQL 测试覆盖跨域写入。
- [系统角色同步遗漏新租户会暂时无人管理] → 默认拒绝而非自动授权；部署流程在创建租户后执行可信 seed，平台管理员再经独立平台权限显式分配 `tenant_admin`。该空窗可由运维显式同步，不会产生越权。
- [角色硬删除与并发分配产生悬挂关系] → 删除事务锁定角色、检查分配、版本匹配并删除未分配角色；分配也锁角色。已有分配只能先显式取消或改为 disabled。
- [成员恢复可能重新启用历史角色分配] → 成员在 disabled/removed 时从不参与授权；恢复是显式操作。管理员若要求移除权限，应在禁用/移除前后显式取消角色分配；后续可将“移除自动撤销分配”作为单独策略变更。
- [复合外键与可空平台 `tenant_id`] → 所有角色都有非空 `domain`；关联表始终通过 `(domain, role_id)` 外键，租户行额外通过 `(tenant_id, role_id)`（成员分配还通过 `(tenant_id, member_id)`），避免 NULL 使外键被跳过。
- [`platform_admin` / `tenant_admin` 默认模板权限较宽] → 模板逐条列出权限码，不使用通配符；新权限不会自动进入模板，系统角色不能由普通管理员修改或删除。
- [既有客户端依赖点分权限元数据] → 本次是明确破坏性变更；项目此前没有可生效的角色授权数据，所以无需迁移旧 grant。发布说明与 OpenAPI 一次切换，旧码默认拒绝而非兼容放行。

## Migration Plan

1. 停止写入并备份 PostgreSQL；由独立迁移账号执行 `migrate up`，验证新表、唯一/复合外键、系统角色删除 trigger、`tenant_members (tenant_id, id)` 约束与 `iam_runtime` 列级权限；确认已发布迁移校验和未变化。
2. 部署新的 API 二进制。旧实例使用的点分权限和默认拒绝占位不会产生新授权，滚动窗口内保持 fail-closed；新实例在完成 seed 前所有具名权限拒绝。
3. 使用独立 Snowflake worker 执行 `api-server seed`，幂等同步目录、`platform_admin`/各现有租户的 `tenant_admin` 系统角色；由本地可信操作用 `--platform-admin-user-id` 指定首个 active 用户获得平台角色。
4. 平台管理员通过带显式 `tenant_id` 的平台角色分配端点给目标租户的 active 成员分配 `tenant_admin`；之后租户管理员通过租户域角色端点创建自定义角色、授权和分配成员。新建租户后再次运行显式 seed 创建其系统角色模板。
5. 运行完整测试、SQLx offline、OpenAPI 与迁移 up/status/down/up 验证。回退应用时先停止服务并保留备份；新迁移只新增授权数据结构及一个等价唯一约束，down 会删除授权数据但保留历史审计，不得作为常规清理手段。回滚到点分权限版本会重新默认拒绝，不会产生越权。
