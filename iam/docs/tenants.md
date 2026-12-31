# 租户模型与平台管理

租户与用户位于同一个共享 PostgreSQL Schema。`tenants` 表以正 Snowflake `id` 标识租户，不做独立 Schema 或物理分库；后续租户数据通过显式 `tenant_id` 区分。`tenants` 不保存用户名、凭据或成员资料副本。

## 数据与规范化

- `id`：正 Snowflake `BIGINT` 主键，API 使用十进制字符串。
- `code`：去除首尾空白并转为 ASCII 小写后全局唯一；长度 3～64，必须匹配 `^[a-z0-9][a-z0-9._-]{2,63}$`。创建后不可修改。
- `name`：去除首尾空白后长度 1～128 字符。
- `status`：仅允许 `active` 或 `disabled`，创建时为 `active`。
- `created_at`/`updated_at`：UTC `TIMESTAMPTZ`；更新明确写入新的 `updated_at`。

数据库以 `tenants_code_key` 保证规范化 `code` 全局唯一，以 `tenants_id_positive`、`tenants_code_format`、`tenants_name_format`、`tenants_status_valid` 约束直接写入。`iam_runtime` 对表只有 SELECT/INSERT 及 `name`、`status`、`updated_at` 的 UPDATE 权限，没有 DELETE、TRUNCATE 或 DDL 权限。

租户不提供物理删除。停用只把 `status` 改为 `disabled` 并保留租户及全部成员关系，也不隐式修改成员状态；后续请求的租户上下文解析会因租户非 active 而被拒绝。

## 服务接口

`iam_api::TenantService` 公开以下应用接口，repository 始终模块私有：

- `create(NewTenant, AuditActor) -> Result<Tenant, TenantError>`
- `list(TenantFilter, PageRequest) -> Result<(Vec<Tenant>, Pagination), TenantError>`
- `get(SnowflakeId) -> Result<Tenant, TenantError>`
- `update(SnowflakeId, TenantChanges, AuditActor) -> Result<Tenant, TenantError>`

`TenantChanges.name` 为 `Option<String>`，`status` 为 `Option<TenantStatus>`。`code` 不在更新输入中。列表状态过滤为 `active` 或 `disabled`，排序白名单为 `code`、`name`、`status`、`created_at`、`updated_at`、`id`，默认按 `id`，并始终追加 `id` 保证稳定分页；非法分页、过滤或排序在查询前返回 422。

跨模块事务操作不通过 `TenantService` 暴露：`tenant::tx` 仅向 crate 内 application 提供 `lock_existing`（`FOR UPDATE`）、存在性与租户 ID 列表查询，供成员、角色与系统角色同步编排使用，不自行开启或提交事务。

## 事务与审计

创建和更新在同一个数据库事务中完成业务写入与 `AuditService::record_success`，成功审计失败会回滚业务。失败操作在回滚后通过独立事务写入失败审计，失败原因只使用固定枚举。成功与失败审计 payload 仅携带白名单 `status`，不记录租户 `code` 或 `name`。

租户操作使用平台 actor：`actor_type` 为 `platform`，`actor_id` 来自已验证平台主体，动作为 `tenant.create` 或 `tenant.update`。Handler 只从中间件构造的 `RequestContext` 提取 actor，不接受客户端 Header 或请求体声明身份。

## HTTP 边界

全部端点使用 `/api/v1/tenants`，显式声明 `Platform` 策略：

| 方法 | 路径 | 权限 | 成功响应 |
|---|---|---|---|
| GET | `/api/v1/tenants` | `platform:tenant:read` | 200 分页列表 |
| POST | `/api/v1/tenants` | `platform:tenant:create` | 200、`Location` 与租户数据 |
| GET | `/api/v1/tenants/{tenant_id}` | `platform:tenant:read` | 200 租户数据 |
| PATCH | `/api/v1/tenants/{tenant_id}` | `platform:tenant:update` | 200 更新后的租户 |

创建仅接受 `code`、`name`；PATCH 仅接受 `name`、`status`。未知 JSON 字段返回 400 `COMMON.BAD_REQUEST`，显式 `null` 或不合法字段值返回 422 `TENANT.VALIDATION_FAILED`。重复规范化编码返回 409 `TENANT.CODE_CONFLICT`，不存在租户返回 404 `TENANT.NOT_FOUND`，未认证返回 401，缺少权限或非平台主体返回 403。对租户资源发送 `DELETE` 返回 405 且不删除数据。

生产 `JwtSecurityBackend` 要求 active 平台角色资格，并由 `casbin-rs` 在 `platform` 域以 active 角色的显式权限并集执行 allow-only 决策；普通登录 Access Token 不会自动获得 `Platform` 资格或具名权限，缺少显式授权即拒绝。平台管理员身份也不会自动成为租户成员或在 `/api/v1/tenant/*` 获得租户域权限。实际路由契约与错误语义由 `api/tests/tenants.rs` 验证；完整 OpenAPI 见 `api/openapi.yaml`。

平台路由只治理租户生命周期（列表、创建、查询、更新/启停），不提供租户成员、租户角色或成员角色分配的跨租户管理端点。租户成员、租户角色、租户权限目录与成员角色管理只在 `/api/v1/tenant/{members,roles,permissions,members/{member_id}/roles}` 下（`Tenant` 策略），租户内部由本租户 active 成员及其租户域角色自治。新建租户后需运行可信 `seed` 同步其 `tenant_admin` 系统角色，空窗期保持默认拒绝；首个 active 成员和 `tenant_admin` 由本地 `seed --tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 初始化（租户与用户均须 active，系统审计，幂等且不恢复 disabled/removed 成员），不存在通过平台 HTTP 权限替租户添加成员或分配角色的路径。权限码与错误语义见 [统一授权体系](authorization.md)。

相关约束与实现边界见 [统一授权体系](authorization.md)、[数据库与迁移](database.md)、[HTTP 安全机制](http-security.md)、[审计事件](audit.md) 与 [工程边界](architecture.md)。
