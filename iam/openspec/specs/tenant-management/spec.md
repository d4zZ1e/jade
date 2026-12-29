# tenant-management Specification

## Purpose

为平台提供共享 Schema 下的租户目录与启停生命周期，以稳定标识、全局唯一编码和保留式状态变更承载后续成员及租户隔离能力。

## Requirements

### Requirement: 共享 Schema 租户模型
租户 MUST 存放在共享 PostgreSQL Schema 的 `tenants` 表中，以正 Snowflake `id` 作为租户标识，并包含规范化唯一 `code`、`name`、`active`/`disabled` 状态及 UTC `created_at`/`updated_at`。租户不能通过独立 Schema 或物理数据库隔离，且不得用 `0` 或负数表示平台租户。

#### Scenario: 创建租户
- **WHEN** 具备平台租户创建权限的主体提交合法 `code` 和 `name`
- **THEN** 系统在共享 Schema 创建状态为 `active` 的租户，返回 201、`Location`、十进制字符串 ID 与 RFC3339 时间

#### Scenario: 直接写入非法租户
- **WHEN** 直接向 `tenants` 写入非正 ID、非规范化或重复 `code`、空名称或未知状态
- **THEN** 数据库 CHECK 或唯一约束拒绝写入，不留下部分记录

### Requirement: 租户字段规范化与唯一性
租户 `code` MUST 去除首尾空白并转为 ASCII 小写，创建后不可修改；`tenants` 表 MUST 全局唯一保存规范化 `code`。重复 `code` MUST 返回稳定冲突错误，非法 `code` 或 `name` MUST 在写入前返回字段校验错误。

#### Scenario: 重复编码
- **WHEN** 创建或更新租户时提供的 `code` 与已有租户仅大小写或首尾空白不同
- **THEN** 返回 409 `TENANT.CODE_CONFLICT`，原租户与请求均不产生部分变更

#### Scenario: 编码不可变
- **WHEN** 平台 PATCH 请求尝试修改 `code` 或提交未知字段
- **THEN** 请求被拒绝且租户保持原值

### Requirement: 租户启停与保留
租户状态 MUST 仅为 `active` 或 `disabled`；租户创建时为 `active`，平台可更新 `name` 并在两种状态间切换。系统 MUST NOT 提供租户硬删除，停用 MUST 保留租户、成员关系和审计记录，且不得隐式改写成员状态。

#### Scenario: 停用与恢复租户
- **WHEN** 平台将 active 租户改为 disabled 后又改回 active，或对租户资源发送 DELETE
- **THEN** 状态变更成功并保留全部成员记录，DELETE 返回 405 且不删除任何数据

#### Scenario: 停用不修改成员
- **WHEN** 租户被停用
- **THEN** 原有 `tenant_members` 行的 `status` 与成员 ID 保持不变，只是后续租户上下文解析拒绝该租户

### Requirement: 平台租户查询与分页
平台 MUST 提供 `GET /api/v1/tenants`、`POST /api/v1/tenants`、`GET /api/v1/tenants/{tenant_id}` 和 `PATCH /api/v1/tenants/{tenant_id}`。列表 MUST 支持白名单分页与排序，默认按 `id` 排序并始终追加 `id` 作为稳定次序，响应仅包含租户白名单字段。

#### Scenario: 列表与过滤
- **WHEN** 平台以合法分页、status 过滤或白名单排序查询租户
- **THEN** 返回稳定顺序及一致的 `total`、`total_pages`、`has_next`，非法分页或排序在查询前返回 422

#### Scenario: 租户不存在
- **WHEN** 平台查询或更新不存在的租户 ID
- **THEN** 返回带可信 `request_id` 的 404 `TENANT.NOT_FOUND`

### Requirement: 租户管理权限与审计
全部租户管理路由 MUST 显式声明 `Platform` 策略，并通过 allow-only 平台域授权：读取 MUST 校验 `platform:tenant:read`，创建 MUST 校验 `platform:tenant:create`，更新 MUST 校验 `platform:tenant:update`，缺失显式授权即拒绝。租户创建和成功更新 MUST 与成功审计在同一事务提交，失败时回滚业务并独立记录脱敏失败审计。

#### Scenario: 未授权请求无副作用
- **WHEN** 未认证主体、缺少所需权限的平台主体或仅持普通登录 Token 的用户访问租户管理端点
- **THEN** 分别返回 401 或 403，Handler 与数据库写入不执行，伪造身份或 `X-Tenant-ID` Header 不改变结果

#### Scenario: 审计失败回滚
- **WHEN** 租户写入已执行但同事务成功审计持久化失败
- **THEN** 事务回滚，租户保持不存在或原值，响应不泄露数据库错误，失败审计仅含白名单状态与 ID
