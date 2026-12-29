# Proposal

## Why

当前 IAM 已完成认证、active 用户校验、租户与成员门禁，但生产 `SecurityBackend::authorize` 仍默认拒绝全部具名权限，`role`、`permission`、`resource` 模块也只有占位文件。每个管理接口只能依赖测试注入的后端验证授权，无法安全地授予、撤销、审计或复用权限。

在更多租户业务模块接入前，需要建立一套默认拒绝的统一授权体系：由 `casbin-rs` 执行 RBAC with Domains 允许规则，同时把主体状态、租户隔离和资源归属保留为独立强制约束，避免角色权限并集被误用为跨租户或越权的依据。

## What Changes

- 引入 `casbin-rs` 的 RBAC with Domains allow-only 模型：租户域为 `tenant:<tenant_id>`，平台域为 `platform`；仅 active 用户、active 角色与有效权限授权的并集可产生允许决定，无显式授权即拒绝。
- 保留并强化授权前硬门禁：Access Token、全局用户 active、租户 active、唯一 active 成员、平台独立资格和明确目标租户必须分别通过；平台身份、租户身份与资源归属互不推导。
- 新增资源与权限目录：Resource 表示资源类型，code 使用 `<namespace>:<resource>`；Permission 表示 Resource + Action，code 使用全局唯一且稳定的 `<namespace>:<resource>:<action>`。目录由代码声明和可信 `seed` 同步，运行期管理接口只读，租户管理员不得创建或改变安全语义。
- 新增租户与平台域角色管理：实现角色字段、租户内编码唯一、状态、`is_system`、`version`、成员角色分配、角色权限授予与撤销、系统角色保护、并发冲突和事务审计。
- **BREAKING** 将现有路由声明的点分权限（如 `platform.tenants.read`、`tenant.members.read`）替换为冒号权限码（如 `platform:tenant:read`、`iam:member:read`）；这些旧代码此前未在生产授权模型中生效，本次不保留别名或宽松回退。
- 增加资源约束执行契约：单资源、列表、搜索、统计、导出和批量操作必须从可信数据库读取归属或直接在 SQL 中使用可信作用域与归属条件；禁止信任请求提交的 `tenant_id`、`owner_id` 或属性，禁止先取全量再在内存过滤。
- 将新权限模型接入生产 `JwtSecurityBackend`、路由策略、OpenAPI、审计、数据库约束、SQLx 离线元数据和验证测试；菜单与按钮只可映射权限用于展示，不能代替后端鉴权。

## Capabilities

### New Capabilities

- `authorization-model`: Casbin 域内 RBAC 允许模型、有效权限并集、默认拒绝、授权快照一致性，以及平台/租户/主体/归属强制门禁与不可绕过的边界。
- `authorization-catalog`: Resource 与 Permission 的类型模型、稳定编码、可信代码/seed 同步、租户可分配范围，以及展示层资源与后端鉴权的分离。
- `authorization-administration`: 角色生命周期、系统角色保护、角色权限授予/撤销、成员角色分配、平台显式跨租户管理、version 并发控制、API 契约和审计。
- `resource-authorization`: 单资源、列表、搜索、统计、导出与批量操作的归属约束、可信数据库读取、SQL 作用域绑定、原子拒绝和无内存过滤要求。

### Modified Capabilities

- `request-security`: 用真实 Casbin 授权替换默认拒绝占位；平台资格、权限码、目标租户与平台/租户路由隔离要求发生变化。
- `database-isolation`: 新增授权表约束、复合归属外键、平台/租户域约束、运行账号最小权限和数据作用域 SQL 要求。
- `api-contracts`: 新增角色、权限目录和角色分配/授权 API；现有路由的权限元数据、错误码和 version/条件更新契约发生变化。
- `observability-audit`: 角色、角色授权和成员角色分配的成功/失败审计及敏感字段白名单发生变化。
- `tenant-management`: 租户管理权限码改为 `platform:tenant:read`、`platform:tenant:create` 与 `platform:tenant:update`，并明确平台跨租户操作必须携带目标租户。
- `tenant-membership`: 成员管理权限码改为平台/租户独立命名空间，并关联成员角色分配与 active 成员约束。
- `user-management`: 用户管理的平台权限码改为 `platform:user:read`、`platform:user:create` 与 `platform:user:update`，并明确平台角色不产生租户成员权限。
- `user-credentials`: 凭据管理的平台权限码改为 `platform:credential:read` 与 `platform:credential:write`，并接入统一授权决定。

## Impact

- Rust 代码：`api/src/role/`、`api/src/permission/`、`api/src/resource/` 从占位模块变为完整垂直模块；调整 `api/src/auth/security.rs`、`api/src/state.rs`、`api/src/router.rs`、现有用户/凭据/租户/成员路由及服务调用点；按需扩展 `iam-core` 的 `SecurityBackend` 平台资格入口和 `iam-http` 的授权错误映射，不在基础设施 crate 写入 IAM 规则。
- 数据库：新增可逆迁移，创建 resources、permissions、roles、角色权限、租户成员角色分配和平台用户角色分配表，落实 CHECK、唯一约束、同域复合外键、索引与 `iam_runtime` 最小 DML 授权；不修改已发布迁移。
- 依赖：工作区新增 `casbin-rs` 依赖并锁定版本，仅由授权模块使用，不自行实现 RBAC 角色匹配或权限并集算法。
- 配置与运维：`seed` 从 no-op 改为幂等同步可信资源/权限目录与保护角色定义，使用显式 seed worker；`serve` 不自动迁移或修改目录。记录迁移、回退和重新同步边界。
- API 与客户端：`api/openapi.yaml` 新增租户与平台角色/权限端点，更新全部既有操作的 `x-permission`；权限字符串变化属于客户端可见的破坏性契约变化。
- 测试与文档：增加真实 PostgreSQL 约束/并发/最小权限测试、Casbin 行为与撤销即时生效测试、平台与租户隔离矩阵、资源归属和批量原子性测试，以及 OpenAPI、SQLx offline、fmt/clippy/workspace tests；同步架构、数据库、HTTP 安全、审计和验证文档。
