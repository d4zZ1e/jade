# Spec Delta

## ADDED Requirements

### Requirement: 租户总览
租户域 MUST 提供 `GET /api/v1/tenant/overview`，显式声明 `Tenant` 策略与 `iam:overview:read` 权限；租户作用域只能来自可信 `TenantContext.tenant_id`，MUST NOT 接受请求参数、请求体或 `X-Tenant-ID` 覆盖。响应 MUST 使用统一成功信封，`data` 仅含白名单字段：租户资料（`tenant_id`、`code`、`name`、`status`、`created_at`、`updated_at`）、整数秒运行时长 `runtime_seconds`（自 `created_at` 起且不小于 0）、成员统计（总数及 `active`/`disabled`/`removed` 分项）、角色统计（总数、`active`/`disabled` 分项及系统/自定义分项）、可用租户权限数量、成员角色分配数量与角色权限授予数量。全部统计 MUST 在 SQL 中按当前租户作用域聚合，不返回成员或角色明细，不跨租户泄露数据。

#### Scenario: 查询当前租户总览
- **WHEN** 持有 `iam:overview:read` 的 active 租户成员请求 `GET /api/v1/tenant/overview`
- **THEN** 返回 200 统一成功信封与完整 19 字段统计，成员与角色各状态合计一致，`runtime_seconds` 不小于 0；即使请求携带其他 `X-Tenant-ID` 也仍只返回可信 `TenantContext` 所属租户

#### Scenario: 总览权限与作用域门禁
- **WHEN** 缺少 `iam:overview:read` 的租户成员、未认证请求或缺少租户作用域的平台请求访问总览
- **THEN** 分别返回 403 `AUTH.PERMISSION_DENIED` 或 401 `AUTH.AUTHENTICATION_REQUIRED`，不执行 Handler 业务 SQL，不泄露其他租户统计

### Requirement: 租户总览权限目录与升级
资源目录 MUST 注册 `iam:overview`（`scope = tenant`）与 `iam:overview:read` 权限；`tenant_admin` 系统角色模板 MUST 包含该权限。既有数据库 MUST 通过后续版本化 up-only 迁移补齐目录定义、为迁移时所有既有 `tenant_admin` 系统角色授予该权限并记录 system 成功审计，不改写已发布的数据版本；新库完整迁移后的 active 目录 MUST 为 10 个资源/28 个权限，`tenant_admin` MUST 为 11 项明确授权。

#### Scenario: 既有租户升级获得总览权限
- **WHEN** 已存在一个或多个租户及其 `tenant_admin` 系统角色的数据库执行完整 `migrate up`
- **THEN** 迁移新增 `iam:overview` 资源与 `iam:overview:read` 权限及 2 条目录审计，为每个既有 `tenant_admin` 写入 1 条租户域授权关系和 `role.permission.grant` 审计，ID 均为合规正 Snowflake 且互不冲突
