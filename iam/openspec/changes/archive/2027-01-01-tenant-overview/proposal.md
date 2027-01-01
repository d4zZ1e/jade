# Proposal

## Why

租户工作台需要在一个只读视图中查看当前租户的成员数量、运行时长、角色数量及权限与分配统计，但现有租户域没有统一的聚合总览接口，权限目录也缺少对应的只读权限条目，无法对总览访问实施最小权限授权。

## What Changes

- 新增 `GET /api/v1/tenant/overview`，声明 `Tenant` 策略与 `iam:overview:read` 权限，租户作用域只能来自可信 `TenantContext.tenant_id`，不接受请求参数、请求体或 `X-Tenant-ID` 覆盖。
- 以单条 SQL 聚合当前租户的 19 个字段：租户资料、整数秒运行时长 `runtime_seconds`、成员总数及状态分项、角色总数及状态/类型分项、可用租户权限数、成员角色分配数与角色权限授予数。
- 权限目录新增 `iam:overview` 资源与 `iam:overview:read` 权限，`tenant_admin` 系统角色模板加入该权限；新增 up-only 迁移 `202701010001`，为所有既有 `tenant_admin` 系统角色补授权限并写入 system 审计。
- 同步 `api/openapi.yaml`、相关文档、集成/迁移/OpenAPI 测试与 OpenSpec 主规格；不改写已发布的初始化 SQL。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `api-contracts`: 开放租户总览只读端点，并定义统一成功/错误信封与 19 字段白名单契约。
- `authorization-catalog`: 可信目录扩展到 10 个资源/28 个权限，明确后续目录变更通过新迁移或显式 seed 交付，并保留 `iam:overview:read` 的冻结 ID。
- `database-migrations`: 增加不可逆数据迁移 `202701010001`，明确既有数据库升级后的目录、模板授权与审计口径。
- `iam-initialization`: 明确完整迁移后的初始目录/系统角色模板规模以及预发布旧库原地升级后的结果。
- `observability-audit`: 增加租户总览权限迁移的 system 审计契约与完整迁移 74 条审计基线。
- `tenant-management`: 增加租户总览接口、权限与租户作用域门禁，以及总览权限目录与升级要求。

## Impact

影响 `api/src/overview/`、`api/src/router.rs`、`api/src/state.rs`、`api/src/lib.rs`、`api/src/resource/catalog.rs`、`api/src/role/system.rs`、`api/src/application/role.rs`、`api/src/resource/service.rs`、`api/openapi.yaml`、`crates/database/src/lib.rs`、`migrations/202701010001_tenant_overview_permission.sql`、测试、文档与 OpenSpec 主规格。不新增第三方依赖，不改写已发布迁移 SQL，不修改前端 `website` 代码。
