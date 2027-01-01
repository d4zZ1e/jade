# tenant-management Specification

## Purpose

为平台提供共享 Schema 下的租户目录与启停生命周期，以稳定标识、全局唯一编码和保留式状态变更承载后续成员及租户隔离能力。

## Requirements

### Requirement: 共享 Schema 租户模型
租户 MUST 存放在共享 PostgreSQL Schema 的 `tenants` 表中，以正 Snowflake `id` 作为租户标识，并包含规范化唯一 `code`、`name`、`active`/`disabled` 状态及 UTC `created_at`/`updated_at`。租户不能通过独立 Schema 或物理数据库隔离，且不得用 `0` 或负数表示平台租户。

#### Scenario: 创建租户
- **WHEN** 具备平台租户创建权限的主体提交合法 `code` 和 `name`
- **THEN** 系统在共享 Schema 创建状态为 `active` 的租户，返回 HTTP 200、`Location` 与统一成功信封 `{"code":200,"message":"success","data":...,"request_id":"<uuid-v7>"}`；`data` 包含十进制字符串 ID、规范化 `code`、`name`、`status` 与 RFC3339 UTC 时间，不再返回 201

#### Scenario: 直接写入非法租户
- **WHEN** 直接向 `tenants` 写入非正 ID、非规范化或重复 `code`、空名称或未知状态
- **THEN** 数据库 CHECK 或唯一约束拒绝写入，不留下部分记录

### Requirement: 租户字段规范化与唯一性
租户 `code` MUST 去除首尾空白并转为 ASCII 小写，创建后不可修改；`tenants` 表 MUST 全局唯一保存规范化 `code`。重复 `code` MUST 返回 409 `TENANT.CODE_CONFLICT` 的统一错误信封且不修改原数据；非法 `code` 或 `name` MUST 在写入前返回 422 `TENANT.VALIDATION_FAILED` 的统一错误信封，字段校验明细仅写入日志而不出现在响应中。

#### Scenario: 重复编码
- **WHEN** 创建租户时提供的 `code` 与已有租户仅大小写或首尾空白不同
- **THEN** 返回 409 统一错误信封，`code` 为 `TENANT.CODE_CONFLICT`、`message` 为简短英文描述、`data` 为 `null`、`request_id` 与 `x-request-id` 一致，原租户与请求均不产生部分变更

#### Scenario: 非法字段仅返回简短错误
- **WHEN** 创建或更新租户时提交非法 `code` 或 `name`
- **THEN** 返回 422 统一错误信封（`TENANT.VALIDATION_FAILED`、简短 `message`、`data: null`、可信 `request_id`），响应不包含 `errors` 字段或字段值，字段级明细记录到带同一 `request_id` 的日志

#### Scenario: 编码不可变
- **WHEN** 平台 PATCH 请求尝试修改 `code` 或提交未知字段
- **THEN** 请求被拒绝并返回统一错误信封，租户保持原值

### Requirement: 租户启停与保留
租户状态 MUST 仅为 `active` 或 `disabled`；租户创建时为 `active`，平台可更新 `name` 并在两种状态间切换。系统 MUST NOT 提供租户硬删除，停用 MUST 保留租户、成员关系和审计记录，且不得隐式改写成员状态；成功状态变更 MUST 返回 HTTP 200 统一成功信封，DELETE 请求 MUST 返回保留 `Allow` 的 405 统一错误信封。

#### Scenario: 停用与恢复租户
- **WHEN** 平台将 active 租户改为 disabled 后又改回 active，或对租户资源发送 DELETE
- **THEN** 状态变更返回 200 统一成功信封并保留全部成员记录；DELETE 返回带 `Allow` 的 405 统一错误信封且不删除任何数据

#### Scenario: 停用不修改成员
- **WHEN** 租户被停用
- **THEN** 原有 `tenant_members` 行的 `status` 与成员 ID 保持不变，只是后续租户上下文解析拒绝该租户

### Requirement: 平台租户查询与分页
平台 MUST 提供 `GET /api/v1/tenants`、`POST /api/v1/tenants`、`GET /api/v1/tenants/{tenant_id}` 和 `PATCH /api/v1/tenants/{tenant_id}`。列表 MUST 支持白名单分页与排序，默认按 `id` 排序并始终追加 `id` 作为稳定次序；列表响应 MUST 使用统一分页成功信封并仅包含租户白名单字段，单资源成功响应 MUST 使用 HTTP 200 统一成功信封。平台租户路由 MUST 只治理租户生命周期，MUST NOT 注册 `/api/v1/tenants/{tenant_id}/members...` 或任何跨租户的租户成员、租户角色管理端点；新建租户的首个 active 成员与 `tenant_admin` 由本地可信 `seed --tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 初始化。

#### Scenario: 列表与过滤
- **WHEN** 平台以合法分页、status 过滤或白名单排序查询租户
- **THEN** 返回 200 统一分页成功信封，`code` 为 200、`message` 为 `success`、`data` 为租户数组且顶层包含一致的 `pagination`（`page`、`page_size`、`total`、`total_pages`、`has_next`），顺序稳定；非法分页或排序在查询前返回 422 统一错误信封并将字段校验明细写入日志

#### Scenario: 查询与更新成功
- **WHEN** 平台查询或更新已有合法租户
- **THEN** 均返回 200 统一成功信封与租户白名单数据，`request_id` 与 `x-request-id` 一致，`code` 保持不变而 `name`/`status` 按请求更新

#### Scenario: 租户不存在
- **WHEN** 平台查询或更新不存在的租户 ID
- **THEN** 返回 404 统一错误信封，`code` 为 `TENANT.NOT_FOUND`、`message` 为简短英文描述、`data` 为 `null`、`request_id` 与 `x-request-id` 一致

### Requirement: 租户管理权限与审计
全部租户管理路由 MUST 显式声明 `Platform` 策略，并通过 allow-only 平台域授权：读取 MUST 校验 `platform:tenant:read`，创建 MUST 校验 `platform:tenant:create`，更新 MUST 校验 `platform:tenant:update`，缺失显式授权即拒绝。租户创建和成功更新 MUST 与成功审计在同一事务提交，失败时回滚业务并独立记录脱敏失败审计；拒绝与失败响应 MUST 使用统一错误信封且不泄露内部详情。

#### Scenario: 未授权请求无副作用
- **WHEN** 未认证主体、缺少所需权限的平台主体或仅持普通登录 Token 的用户访问租户管理端点
- **THEN** 分别返回 401 或 403 统一错误信封，Handler 与数据库写入不执行，伪造身份或 `X-Tenant-ID` Header 不改变结果

#### Scenario: 平台租户管理不包含内部成员与角色
- **WHEN** 平台主体访问 `/api/v1/tenants/{tenant_id}/members...` 或 `/api/v1/platform/tenants/{tenant_id}/...`
- **THEN** 返回 404，不创建、修改或读取任何租户成员与角色；平台 HTTP 权限无法替租户建立首个管理员

#### Scenario: 审计失败回滚
- **WHEN** 租户写入已执行但同事务成功审计持久化失败
- **THEN** 事务回滚，租户保持不存在或原值，返回 500 `COMMON.INTERNAL_ERROR` 统一错误信封且不泄露数据库错误，详细失败原因仅记录到带 `request_id` 的日志；失败审计仅含白名单状态与 ID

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
