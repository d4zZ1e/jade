# Design

## Context

租户成员与角色管理已分别提供列表与分页接口，但工作台总览缺少聚合视图。租户域使用共享 PostgreSQL Schema，成员、角色与关系表均带 `tenant_id`；运行期通过可信 `TenantContext` 提供租户作用域并由 Casbin 执行 allow-only 权限门禁。权限目录由版本化代码声明与迁移 SQL 共同维护，已发布迁移 SQL 不可改写；系统角色模板由代码、迁移与显式 seed 同步。

## Goals / Non-Goals

**Goals:** 提供一个只读租户总览接口，在 SQL 中按可信租户作用域聚合租户资料、运行时长、成员/角色/权限与关系统计；新增 `iam:overview` 资源与 `iam:overview:read` 权限，并让既有租户的 `tenant_admin` 在升级后获得该权限；保持统一信封、错误语义、跨租户隔离与审计契约。

**Non-Goals:** 不返回成员或角色明细数组，不提供写操作或新表/新列，不新增平台跨租户接口，不修改已发布初始化 SQL，不修改前端 `website`，不改变 Casbin 授权模型。

## Decisions

- 新增 `api/src/overview/` 模块并按职责拆分 `domain.rs`、`dto.rs`、`error.rs`、`handler.rs`、`repository.rs`、`router.rs`、`service.rs`。`OverviewService::get_for_tenant(&TenantContext)` 仅从 `TenantContext::tenant_id()` 读取租户作用域，Handler 不解析查询参数或请求体；路由通过 `policy_route(get(handler::overview), security, RoutePolicy::Tenant, "iam:overview:read")` 注册，并同步 `ROUTE_PERMISSIONS` 路由权限测试清单。
- `repository::find_by_tenant` 使用单条动态 `sqlx::query_as::<_, OverviewRow>`，从 `tenants t` 出发以 `CROSS JOIN LATERAL` 聚合 `tenant_members`、`roles`、active 租户权限与 active 资源的连接、`tenant_member_roles` 与 `role_permissions`，全部附加 `tenant_id = t.id` 条件；`runtime_seconds` 使用 `GREATEST(FLOOR(EXTRACT(EPOCH FROM (NOW() - t.created_at)))::bigint, 0)`。不使用 `sqlx::query!` 宏，因此不改变 `.sqlx` 离线缓存；数据库行转换为领域对象时校验正 Snowflake ID、租户状态与 `u64` 计数，非法值映射为内部错误。
- `TenantOverviewResponse` 仅序列化 19 个白名单字段，不包含成员/角色明细；`available_permission_count` 统计目录中 `scope = tenant` 且权限与资源均为 `active` 的可用权限数。数据库错误经 `crate::error::sql_error` 记录脱敏日志并返回 `COMMON.INTERNAL_ERROR`；租户不存在返回 404 `TENANT.NOT_FOUND`，未认证/无权限由统一安全中间件返回 401/403。
- `api/src/resource/catalog.rs` 新增 `iam:overview` 资源（`tenant` scope）与 `iam:overview:read` 权限；`api/src/role/system.rs` 的 `TENANT_ADMIN` 模板加入该权限。目录与系统角色模板计数断言同步为 10 个资源/28 个权限与 17/11 项模板授权。
- 新增 `migrations/202701010001_tenant_overview_permission.sql` 并在 `crates/database/src/lib.rs` 以 up-only `Simple` 迁移注册：取得目录与角色锁后校验目录与跨表 ID 无冲突，写入冻结 Snowflake ID 的 `iam:overview`、`iam:overview:read` 与 2 条目录审计，按 `tenant_admin` 角色 ID 顺序用 worker 1022 的确定性 Snowflake 序列为每个既有 `tenant_admin` 写入 `role_permissions` 与带目标 `tenant_id`、`role_id` 的 `role.permission.grant` system 审计；整个迁移在事务中执行，失败整体回滚。

## Risks / Trade-offs

- [统计聚合随租户数据量增长] → 各子查询均按 `tenant_id` 过滤并利用既有索引，单次请求只执行一条 SQL；必要时可后续评估针对性索引。
- [`available_permission_count` 是全局目录口径而非租户授权数] → 契约明确其为当前可分配的 active 租户域权限数量，和 `role_permission_grant_count` 区分。
- [迁移仅覆盖迁移时已存在的 `tenant_admin`] → 后续新建租户与系统角色由代码模板和显式 seed 同步获得该权限；迁移不改写 `initial_data.sql`。
- [运行时长为查询时计算] → 使用数据库 `NOW()` 并以 0 为下限，避免客户端时钟或负值影响。
- [新增权限与路由权限码必须一致] → `router::tests::route_permissions_are_registered_with_matching_scope`、OpenAPI 契约测试与迁移/集成测试共同校验，缺失授权时默认拒绝。

## Migration Plan

`202701010001` 为不可逆 up-only 数据迁移，随 `migrate up` 在结构迁移与初始化数据之后执行；部署仍应先完成迁移再启动服务。升级前保留数据库备份，回退通过恢复迁移前备份或经评审的前向修复完成，不提供 down 脚本。无需新增环境变量或部署配置。
