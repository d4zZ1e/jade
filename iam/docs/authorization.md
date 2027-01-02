# 统一授权体系

IAM 采用 `casbin-rs` 的 RBAC with Domains（allow-only）作为统一授权模型。角色、权限目录、角色权限授予和主体角色分配由 IAM 业务表维护；`casbin-rs` 只负责域内 RBAC 匹配与有效权限并集求值。Token 有效性、全局 User 状态、Tenant 状态、唯一 active 成员、平台资格与资源归属属于独立强制门禁，任何角色权限并集都不能放宽或跳过这些约束。

## 域模型与请求级快照

模型内嵌于 `api/src/permission/domain/mod.rs`，请求定义为 `(sub, dom, obj, act)`，策略只允许 `allow`，没有 deny、通配符、角色继承或自定义匹配器：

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

- 平台域为 `platform`；租户域为 `tenant:<tenant_id>`。
- subject 为 `user:<user_id>` 或 `role:<role_id>`；`g` 仅装载 active 角色分配，不写入角色到角色的 `g`，因此没有隐式继承。
- `obj` 为资源码（例如 `iam:role`），`act` 为动作（例如 `read`）。`p` 仅装载 active 角色、active 权限、active Resource 且 scope 匹配的授予。
- 每个授权请求在 `REPEATABLE READ READ ONLY` 事务中由 `permission` 模块自己的只读授权查询模型读取一致快照（active 权限定义、当前域 active 角色分配与 `role_permissions`），不调用其他模块 Service 或跨模块事务接口；随后构造请求局部 `casbin::Enforcer` + `MemoryAdapter` 并调用 `enforce`。允许决定只来自 `casbin-rs` 返回值，加载失败、未注册权限、停用权限、域不匹配或没有显式 allow 均失败关闭。
- 不做进程内策略缓存；角色禁用、权限撤销、目录停用或主体状态变化在后续请求立即生效，不存在跨实例旧副本，也不承诺中断已经执行中的并发请求。
- 同一 active 口径也用于 `/api/v1/auth/login` 与 `/api/v1/auth/switch-tenant` 响应的 `permissions` 权限码快照（平台域或租户域，按权限码字典序去重），供客户端展示菜单；快照只是响应时点提示，不参与也不替代上述逐请求授权。

## 强制门禁顺序

受保护请求固定按以下顺序执行，任一前置门禁失败都不会构造 `TenantContext`、执行 Handler 或产生租户业务 SQL：

1. 验证固定 HS256 Access Token（签名、issuer、Access 受众、过期时间与 `token_type: access`）。
2. 从数据库确认全局 User 存在且为 `active`。
3. 按路由策略建立主体：
   - `Platform`：调用 `SecurityBackend::platform_access`，仅当存在 active 平台角色分配时构造平台主体；不要求令牌携带租户作用域，不构造 `TenantContext`。
   - `Tenant`：要求令牌携带租户作用域，缺失时在成员查询之前返回 401；作用域存在时要求目标 Tenant 为 `active` 且存在唯一 `active` 成员，再构造含可信 `user_id`、`tenant_id`、`member_id` 的 `TenantContext`。
   - `Authenticated` / `Internal`：按自身策略校验，不构造 `TenantContext`。
4. 执行主体限流。
5. 按路由声明的精确权限码调用 `AuthorizationService`，在对应域执行 Casbin allow-only 决策。
6. 进入 Handler；单资源与批量操作在业务效果前从可信数据库行检查归属，列表、搜索、统计、计数、导出与批量操作在 SQL 层绑定可信作用域。

`JwtSecurityBackend::authorize` 对普通 `Authenticated` 空权限保持既有语义，其余权限全部委托 `AuthorizationService`。平台资格、平台权限、普通登录 Token 或客户端提供的租户输入都不能替代租户成员关系；平台管理员不会因平台角色自动成为任何租户的管理员。可信初始 SQL 显式将 `platform.admin` 加入 `default` 并授予 `tenant_admin`，这是初始化数据而非平台角色推导；该用户对其他租户没有成员资格或租户域授权。访问 `/api/v1/tenant/*` 必须通过 active 成员门禁，并只在当前租户域内使用该租户角色授权。

平台与租户管理边界严格分离：平台只管平台域资源（全局用户与凭据、租户生命周期、平台角色与平台用户角色分配、资源/权限目录），租户内部完全自治（租户成员、租户角色、租户内权限授予/撤销、租户成员角色分配）。平台 HTTP 接口不提供任何管理租户内部成员或角色的跨租户端点：不存在 `/api/v1/platform/tenants/{tenant_id}/...` 或 `/api/v1/tenants/{tenant_id}/members...` 路由，平台权限不能转换为租户域权限。平台管理员访问租户内部必须与普通用户一样通过 active 成员门禁并在 `tenant:<tenant_id>` 域持有显式角色授权。新租户的首个 active 成员与 `tenant_admin` 由本地可信 `seed --tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 引导，这属于初始化路径而非平台管理权限，也不能经 HTTP 调用。

## 资源与权限目录

Resource 表示资源类型而非业务记录；Permission 表示 Resource 与 Action 的组合。目录声明位于 `api/src/resource/domain/catalog.rs`，当前登记 10 种 Resource、28 个 Permission：

- 资源码使用稳定两段式 `<namespace>:<resource>`；权限码使用三段式 `<namespace>:<resource>:<action>`，例如 `iam:role:read`、`iam:role:create`、`iam:role:assign`、`iam:permission:grant`、`iam:permission:revoke`。
- 平台权限使用独立 `platform:` 命名空间，例如 `platform:tenant:update`；租户 IAM 权限使用 `iam:` 命名空间。
- 权限码全局唯一、稳定、不可复用为不同语义；拒绝 URL、菜单 ID、按钮 ID、展示文案、通配符和非法 scope。资源实例仍由各业务表维护，不要求同步每条记录。
- 目录由版本化代码声明和可信 `api-server seed` 同步：校验声明唯一性与 scope，按 code upsert 资源与权限并保留已有 ID，更新名称/说明/状态，将代码中已移除的定义标记为 `disabled` 而非删除；scope 漂移会导致同步整体失败。
- 租户权限目录接口固定返回 active 且 `scope = tenant` 的定义，不接受客户端覆盖 `scope`、`status` 或 `tenant_id`。租户角色只能授予 active 且 `scope = tenant` 的权限；平台角色只能授予 active 且 `scope = platform` 的权限。运行期没有目录写接口。
- 菜单、按钮、页面路由和其他展示层配置只能映射已注册权限用于展示，不是权限来源或免鉴权依据。每个后端端点独立声明所需权限。

## 系统角色与角色生命周期

可信系统角色模板由 `api/src/role/domain/system.rs` 声明，并由 `seed` 逐条同步明确权限码，不使用通配符：

- 平台域 `platform_admin`：包含全部 17 个平台权限（用户、凭据、租户生命周期、资源/权限目录、平台权限、平台角色及平台用户角色分配）；不包含任何租户成员或租户角色管理权限。
- 每个已存在租户的 `tenant_admin`：包含 11 个租户 IAM 权限（租户总览读取、成员读写、权限目录读取与授权/撤销、角色读取/创建/更新/删除/分配）。
- 系统角色由可信初始化/同步维护。普通角色管理接口尝试 PATCH、DELETE、授予或撤销系统角色权限均返回 409 `ROLE.SYSTEM_PROTECTED`；系统角色可按普通规则分配给 active 主体，分配只增加该主体的允许权限，不改变角色定义或跨租户生效。数据库另有 BEFORE DELETE trigger 拒绝删除 `is_system = true` 的角色。
- 新租户创建后不会自动生成 `tenant_admin` 或任何成员，在显式重跑可信 `seed` 前保持默认拒绝；首个 active 成员与 `tenant_admin` 只能由 `seed --tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 初始化（租户与用户须为 active，幂等且不恢复 disabled/removed 成员），平台 HTTP 接口不能替租户添加成员或分配角色。

角色字段为 `id`、`tenant_id`、`code`、`name`、`description`、`status`、`is_system`、`created_at`、`updated_at` 与正 `version`：

- 租户角色必须带非空 `tenant_id`，`code` 在租户内唯一；平台角色 `tenant_id` 为空且在平台域唯一。`code` 规范化并转为 ASCII 小写，创建后不可修改；作用域、`is_system`、创建时间等受保护字段不出现在写 schema，未知字段返回 400。
- 角色状态仅允许 `active` 或 `disabled`；创建固定 `is_system = false`、`status = active`、`version = 1`。
- PATCH 使用三态 `description`（缺失保持、`null` 清空、字符串替换）并必须提交当前 `version`；DELETE 通过查询参数提交当前 `version`。版本不匹配返回 412 `ROLE.VERSION_CONFLICT`，不覆盖其他管理员更新，不消耗版本或写成功审计。
- DELETE 仅允许删除非系统且没有任何成员/平台用户分配的角色，并同事务清理角色权限关系；仍有分配返回 409 `ROLE.IN_USE`。
- 角色权限授予/撤销由 `api/src/role/service/mod.rs` 的 `RoleService` 编排：授予请求以 `permission_codes` 列表提交，服务先按首次出现去重并拒绝空列表，再通过 `RoleRepository` 锁定角色并校验系统保护，通过 `resource::tx` 整批读取并校验全部权限为 active 且 scope 匹配后，才在同一事务内逐条 `INSERT ... ON CONFLICT DO NOTHING` 并写入成功审计；任一权限无效、写入或审计失败都整批回滚。撤销仍按具体权限 ID 执行，按实际影响行数判断是否写成功审计；重复授予或撤销幂等且不重复写成功审计。
- 租户成员角色分配先验证成员属于可信租户且为 active，再验证角色属于同一租户；平台用户角色分配验证全局用户 active 且角色为平台域。重复分配/取消幂等；成员 disabled/removed 或用户 disabled 时关系可以保留，但不会产生有效授权。

## 资源归属与 SQL 作用域

`AuthorizationService::ensure_ownership(principal, target_tenant_id, owner_id, rule)` 提供同步归属硬约束：

- `OwnershipRule::TenantWide`：仅 Tenant 主体可用，且要求可信 `TenantContext.tenant_id` 与目标租户一致；Platform、Authenticated、Internal 主体一律拒绝。
- `OwnershipRule::OwnerOnly`：在 TenantWide 基础上还要求从可信数据库行读取的 `owner_id` 等于主体 `user_id`；Platform 主体同样拒绝，不能以平台角色绕过所有者或租户约束。
- 单资源读取、更新、删除或恢复必须在同一事务中按可信租户作用域与 ID 查询并锁定行，再将行中的 `tenant_id` / `owner_id` 交给归属约束，通过后才返回数据或写回。跨租户或不满足 owner 约束的记录统一返回 404，不泄露存在性。
- 列表、搜索、统计、计数、聚合与导出共享同一 SQL 作用域谓词；在构造 count、page、聚合或导出前绑定可信 `tenant_id` 与必要 `owner_id`，过滤、搜索、排序和分页都使用该谓词。禁止先查询全量再在 Rust 内存中过滤。
- 批量更新、删除、恢复或分配在同一事务中锁定并验证全部目标；任一目标缺失、跨租户或不属于允许范围时整个批次回滚，不产生部分成功。
- 请求体、查询参数、Header 或客户端属性中的 `tenant_id` / `owner_id` 不能覆盖服务端作用域。生产 IAM 资源（角色、角色权限、成员）按 `TenantWide` 处理；测试专用 `OwnerOnly` fixture 位于 `api/tests/ownership.rs` 与 `api/tests/fixtures/owner_only.sql`。

## HTTP 端点与权限码

### 租户域端点（`Tenant` 策略，需要令牌携带租户作用域与 active 成员）

| 方法 | 路径 | 权限码 |
|---|---|---|
| GET | `/api/v1/tenant/overview` | `iam:overview:read` |
| GET | `/api/v1/tenant/permissions` | `iam:permission:read` |
| GET | `/api/v1/tenant/roles` | `iam:role:read` |
| POST | `/api/v1/tenant/roles` | `iam:role:create` |
| GET | `/api/v1/tenant/roles/{role_id}` | `iam:role:read` |
| PATCH | `/api/v1/tenant/roles/{role_id}` | `iam:role:update` |
| DELETE | `/api/v1/tenant/roles/{role_id}` | `iam:role:delete` |
| GET | `/api/v1/tenant/roles/{role_id}/permissions` | `iam:permission:read` |
| POST | `/api/v1/tenant/roles/{role_id}/permissions` | `iam:permission:grant` |
| DELETE | `/api/v1/tenant/roles/{role_id}/permissions/{permission_id}` | `iam:permission:revoke` |
| GET | `/api/v1/tenant/members/{member_id}/roles` | `iam:role:read` |
| PUT | `/api/v1/tenant/members/{member_id}/roles/{role_id}` | `iam:role:assign` |
| DELETE | `/api/v1/tenant/members/{member_id}/roles/{role_id}` | `iam:role:assign` |

既有租户成员路由使用 `iam:member:read` 与 `iam:member:write`，详见 [成员管理](members.md)。

### 平台域端点（`Platform` 策略，不依赖令牌租户作用域、不构造 `TenantContext`）

| 方法 | 路径 | 权限码 |
|---|---|---|
| GET | `/api/v1/platform/resources` | `platform:resource:read` |
| GET | `/api/v1/platform/permissions` | `platform:permission:read` |
| GET | `/api/v1/platform/roles` | `platform:role:read` |
| POST | `/api/v1/platform/roles` | `platform:role:create` |
| GET | `/api/v1/platform/roles/{role_id}` | `platform:role:read` |
| PATCH | `/api/v1/platform/roles/{role_id}` | `platform:role:update` |
| DELETE | `/api/v1/platform/roles/{role_id}` | `platform:role:delete` |
| GET | `/api/v1/platform/roles/{role_id}/permissions` | `platform:permission:read` |
| POST | `/api/v1/platform/roles/{role_id}/permissions` | `platform:permission:grant` |
| DELETE | `/api/v1/platform/roles/{role_id}/permissions/{permission_id}` | `platform:permission:revoke` |
| GET | `/api/v1/platform/users/{user_id}/roles` | `platform:role:read` |
| PUT | `/api/v1/platform/users/{user_id}/roles/{role_id}` | `platform:role:assign` |
| DELETE | `/api/v1/platform/users/{user_id}/roles/{role_id}` | `platform:role:assign` |

平台不提供跨租户的租户成员或角色管理端点：平台域端点只覆盖上表的 `/api/v1/platform/...` 以及 [租户管理](tenants.md) 中的 `/api/v1/tenants` 生命周期路由；`/api/v1/platform/tenants/{tenant_id}/...` 与 `/api/v1/tenants/{tenant_id}/members...` 均未注册并返回 404。平台域权限码为 `platform:user:*`、`platform:credential:*`、`platform:tenant:*`、`platform:resource:read`、`platform:permission:*`、`platform:role:*`，不保留点分别名或宽松回退；`platform:member:*` 不在当前目录与 `platform_admin` 模板中。所有角色/分配写接口的 DTO 使用 `deny_unknown_fields`，拒绝未知字段与客户端 `tenant_id`；创建角色返回 200 与 `Location`，grant 接收 `{"permission_codes":["..."]}` 并返回 200 `PermissionArraySuccess`（按请求顺序去重返回全部有效权限，不返回 `Location`），DELETE/revoke/assign/unassign 成功返回 200 统一成功信封（data 为 null）。

## 错误码与事务审计

统一使用 统一错误信封 与稳定 code：

| HTTP | ErrorEnvelope.code | 语义 |
|---|---|---|
| 403 | `AUTH.PERMISSION_DENIED` | 缺少路由所需权限、域/scope 不匹配、平台资格缺失或归属拒绝 |
| 403 | `TENANT.ACCESS_DENIED` | 全局 User/Tenant 非 active、成员缺失/disabled/removed 或成员门禁失败 |
| 404 | `ROLE.NOT_FOUND` / `PERMISSION.NOT_FOUND` / `RESOURCE.NOT_FOUND` / `TENANT.NOT_FOUND` | 资源不存在或对当前作用域不可见 |
| 409 | `ROLE.CODE_CONFLICT` | 租户内或平台域角色编码重复 |
| 409 | `ROLE.SYSTEM_PROTECTED` | 尝试修改、删除、授予或撤销系统角色权限 |
| 409 | `ROLE.IN_USE` | 删除仍有成员或平台用户分配的角色 |
| 412 | `ROLE.VERSION_CONFLICT` | PATCH/DELETE 的 `version` 过期 |
| 422 | `ROLE.VALIDATION_FAILED` | 角色字段、枚举、排序/分页或 version 输入非法 |
| 422 | `PERMISSION.NOT_ASSIGNABLE` | 未知、disabled、scope/域不匹配的权限不可授予 |
| 422 | `ROLE.ASSIGNMENT_TARGET_INVALID` | 成员/用户非 active、角色域与目标域不匹配或目标不合法 |
| 409/422 | `CATALOG.CONFLICT` / `CATALOG.SCOPE_CONFLICT` / `CATALOG.VALIDATION_FAILED` | 目录同步冲突或声明校验失败，仅可信同步路径出现 |

其他租户或其他域的角色、成员与关系按不可见返回 404，不泄露存在性；跨租户分配或角色作用域冲突不会产生部分写入。

角色创建/更新/删除、权限 grant/revoke、成员与平台用户 assign/unassign 在单一数据库事务中写入业务数据、行锁/版本检查与成功审计；任何唯一冲突、版本冲突、系统保护或审计失败都回滚业务。回滚后的失败审计使用独立事务与固定 `failure_reason`，不保存原始 SQL、约束异常或自由文本。审计动作固定为 `role.create`、`role.update`、`role.delete`、`role.permission.grant`、`role.permission.revoke`、`role.assign`、`role.unassign`，目录同步使用 `catalog.resource.sync` / `catalog.permission.sync`；payload 仅保留白名单标量 `code`、`name`、`status`、`version`，不记录 description、完整请求体、Token 或凭据。租户操作使用可信 `actor_type = tenant` 与 `TenantContext.tenant_id`，平台操作使用 `actor_type = platform`（仅平台域资源），seed 使用 `actor_type = system`。

## Seed、部署与运维边界

`api-server seed` 是可信初始化入口，不启动 HTTP、不执行迁移，也不要求 `auth.jwt_secret`：

1. 连接已迁移数据库并校验迁移版本，失败时不修改目录。
2. 要求显式 `snowflake.worker_id`（`APP_SNOWFLAKE__WORKER_ID`，0-1023）；`serve` 与 `seed` 不得复用同一 worker，并发 seed 也必须使用不同 worker。
3. 幂等同步代码声明的 Resource/Permission 目录，按稳定 code 保留已有 ID，停用代码中已移除的定义。
4. 同步平台域 `platform_admin` 与每个现有租户的 `tenant_admin` 系统角色；模板变更会回收模板外授权，与已有非系统同名角色冲突时安全失败。
5. `--platform-admin-user-id <id>` 仅用于本地可信 bootstrap：同一事务锁定并校验用户为 active 后幂等分配 `platform_admin`，并以 system 审计记录；不接受 HTTP 调用，disabled/removed 或不存在用户被拒绝。
6. `--tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 是两个必须成对提供的本地可信 bootstrap 参数：同一事务锁定并校验租户与用户均为 active、取得该租户 active 的 `tenant_admin` 系统角色，幂等建立 active 成员并授予 `tenant_admin`；已存在 active 成员时复用，disabled/removed 成员直接拒绝而不恢复；实际新增时以 system 审计记录 `member.create` / `role.assign`，失败记录 `tenant.bootstrap` 固定失败原因。

`serve` 不自动迁移、不自动同步目录或创建系统角色。初始 `default` 租户及其首个 active 成员与 `tenant_admin` 已由可信初始 SQL 直接准备；对其他新建租户，应显式重跑 `seed` 同步其 `tenant_admin` 系统角色，并执行带成对 `--tenant-admin-tenant-id`/`--tenant-admin-user-id` 的本地可信 `seed` 建立首个 active 成员并授予 `tenant_admin`，在此之前该租户保持默认拒绝且没有其他 HTTP 路径代为引导。迁移、回退、最小运行权限与 `iam_runtime` 约束见 [数据库与迁移](database.md)，审计白名单见 [审计事件](audit.md)，请求门禁与限流顺序见 [HTTP 安全机制](http-security.md)，实际验证记录见 [验收记录](verification.md)。

## 可信 SQL 初始数据

`migrations/initial_data.sql`（迁移版本 `202612310001`）是可信初始数据源：它固化其发布基线的 9 个资源、27 个权限、`platform_admin` 17 项平台授权、`default` 租户 `tenant_admin` 10 项租户授权、初始平台角色分配，以及 `platform.admin` 在 `default` 的 active 成员关系与 `tenant_admin` 分配；不写凭据。已应用预发布 `202612290002` 的旧卷会校验旧迁移校验和与可信主体后清理旧版 `platform:member` 目录与模板授权并补齐初始租户成员关系，保留已有凭据和业务数据。初始成员关系仅属于 `default`，是独立初始化事实，不由平台角色推导，也不使平台管理员获得其他租户的成员资格、租户域授权或跨租户 HTTP 管理能力。后续迁移 `202701010001` 追加 `iam:overview` 资源与 `iam:overview:read` 权限，并为每个既有 `tenant_admin` 系统角色补授该权限，使完整迁移后的当前目录为 10 个资源/28 个权限、`tenant_admin` 为 11 项租户授权。

首次迁移复用语义一致的 active 目录/系统角色 ID 和资料，缺失则补齐；停用、安全语义冲突、普通角色占名或模板外授权均拒绝。已发布 SQL 不可随未来目录或模板修改而重写；后续变更通过运行可信 `seed` 同步交付（`CatalogService::sync` 停用已移除定义，`RoleService::sync_system_roles` 回收模板外授权），如需版本化 SQL 则只能新增后续迁移。新库完整迁移（含 `202701010001`）后 active 目录与两个系统角色模板已与当前代码一致，后续裸 `seed` 幂等且不追加成功审计；对 `default` 再执行租户管理员 bootstrap 也幂等。完整迁移测试同时核对目录、系统角色、默认成员和 74 条初始化审计；历史可逆 fixture 与完整迁移集成测试分开。

SQL 成功审计与实际写入原子提交，失败由迁移非零退出及脱敏部署日志记录；现有 API 与 seed 独立失败审计保持不变。重复 migrate 不修复运营状态，裸 seed 不写凭据，显式密码初始化不恢复平台角色分配或初始租户成员关系。
