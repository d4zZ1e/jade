# tenant-membership Specification

## Purpose

以共享 Schema 的独立成员关系表记录全局用户与租户的归属及生命周期，在不使用数据库外键的前提下保证唯一性、历史保留、显式恢复和租户隔离。

## Requirements

### Requirement: 无外键成员关系模型
`tenant_members` MUST 是独立的中间关系表，包含正 Snowflake `id`、非空正 `tenant_id` 与 `user_id`、`active`/`disabled`/`removed` 状态及 UTC 时间戳。该表 MUST NOT 定义指向 `tenants` 或 `users` 的外键，也不得复制用户名、邮箱或展示资料；创建关系前 MUST 由同一应用事务验证租户和全局用户存在。

#### Scenario: 创建合法成员关系
- **WHEN** 可信初始 SQL、本地可信 seed 或已授权租户为存在的租户与全局用户创建成员关系
- **THEN** 系统创建状态为 `active` 的成员记录，成员 ID 为正 Snowflake，全局用户与租户记录均不被修改

#### Scenario: 不产生孤儿关系
- **WHEN** 创建关系时目标租户或用户不存在，或底层数据库出现失败
- **THEN** 应用事务回滚并返回稳定 404 或内部错误，不插入无主成员记录，且不泄露另一个全局对象的存在细节

### Requirement: 成员唯一性
数据库 MUST 以 `(tenant_id, user_id)` 唯一约束保证同一用户在同一租户最多一条成员记录。再次创建已有关系 MUST 返回 409 `MEMBER.ALREADY_EXISTS`，不得插入新 ID，也不得隐式恢复 `disabled` 或 `removed` 记录。

#### Scenario: 重复添加与移除后重加
- **WHEN** 对 active、disabled 或 removed 的同一 `(tenant_id, user_id)` 再次执行成员创建
- **THEN** 均返回 409，原成员 ID 和状态不变，表中仍只有一行

#### Scenario: 不同租户与不同用户
- **WHEN** 同一用户在另一租户建立关系，或同一租户加入另一用户
- **THEN** 唯一约束允许创建独立成员 ID，租户内现有关系不受影响

### Requirement: 成员状态机
成员 PATCH MUST 仅允许 `active` 与 `disabled` 相互切换，以及从 `active` 或 `disabled` 变为 `removed`；设为相同状态 MUST 幂等返回且不产生状态变化。`removed` MUST NOT 通过普通 PATCH 变为 `active` 或 `disabled`，非法转换 MUST 返回 409 `MEMBER.INVALID_TRANSITION`。

#### Scenario: 禁用与移除
- **WHEN** 已授权操作者禁用 active 成员，随后移除该 disabled 成员
- **THEN** 状态依次变为 `disabled`、`removed`，成员 ID 和关系均保留

#### Scenario: 禁止绕过显式恢复
- **WHEN** 对 removed 成员提交 `status: active` 或 `status: disabled`
- **THEN** 返回 409，成员保持 `removed` 且不发生审计成功记录

### Requirement: 显式恢复与成员 ID 复用
系统 MUST 提供 `POST .../members/{member_id}/restore`，仅允许将 `removed` 成员恢复为 `active`。恢复 MUST 沿用原成员 ID、`tenant_id`、`user_id` 和 `created_at`，只更新状态与 `updated_at`；重新加入 MUST NOT 创建第二条记录，且系统不得提供成员硬删除，DELETE 方法 MUST 返回 405。

#### Scenario: 恢复已移除成员
- **WHEN** 已授权操作者对 removed 成员调用 restore
- **THEN** 返回 200，成员 ID 与创建时间保持原值，状态恢复为 `active`，并形成一条状态从 `removed` 到 `active` 的成功审计

#### Scenario: 非移除状态或硬删除
- **WHEN** 对 active 或 disabled 成员调用 restore，或对成员资源发送 DELETE
- **THEN** restore 返回 409 且状态不变，DELETE 返回 405 并保留关系

### Requirement: 租户单入口与平台边界
系统 MUST 只提供 `/api/v1/tenant/members` 及其 `/{member_id}`、`/{member_id}/restore` 租户内成员端点，并声明 `Tenant` 策略及 `iam:member:read`/`iam:member:write`；租户入口 MUST 只从可信 `TenantContext` 获取 `tenant_id`，该 `tenant_id` MUST 来自 Access Token 声明并通过租户与成员门禁，具名权限缺失显式 allow 即拒绝。平台管理接口 MUST NOT 提供跨租户成员管理端点：`/api/v1/tenants/{tenant_id}/members` 及其子路径 MUST 不注册并返回 404，`platform:member:*` 权限 MUST 不出现在当前目录与系统角色模板中；平台权限 MUST NOT 授予任意租户内部成员的任何管理能力。

#### Scenario: 租户入口忽略客户端租户输入
- **WHEN** 已验证租户主体访问 `/api/v1/tenant/members` 并在查询、请求体或 Header 中提供另一租户 ID
- **THEN** 服务仍只使用 `TenantContext.tenant_id`，未知字段或越界目标不改变作用域

#### Scenario: 平台成员入口不存在
- **WHEN** 平台主体访问 `/api/v1/tenants/{tenant_id}/members` 或其 `/{member_id}`、`/{member_id}/restore` 子路径
- **THEN** 返回 404，不构造 `TenantContext`、不执行成员 Handler，也不读写任何租户成员数据；平台域权限不产生租户域成员管理能力

#### Scenario: 令牌租户作用域决定租户入口目标
- **WHEN** 主体携带租户 A 作用域的令牌访问租户入口
- **THEN** 服务只针对租户 A 解析成员关系并限定作用域，不因平台身份或客户端输入转向其他租户

### Requirement: 成员查询与隔离
成员读取、列表、计数、更新和恢复 MUST 同时限定可信作用域的 `tenant_id` 与目标 `member_id`。不存在的成员或属于其他租户的成员 ID MUST 一律返回 404 `MEMBER.NOT_FOUND`；列表分页 MUST 只统计当前租户，批量或其他越界操作不得产生部分跨租户写入。

#### Scenario: 跨租户不可见
- **WHEN** 租户 A 主体读取、禁用、移除或恢复租户 B 的成员 ID，或查询成员列表
- **THEN** 单资源操作返回 404，列表中不出现 B 的成员，计数不包含 B，且 B 的记录完全不变

#### Scenario: 稳定分页
- **WHEN** 在同一租户内按状态过滤并请求合法或非法分页、排序
- **THEN** 合法请求以 ID 作为最终稳定排序键且总数仅限当前租户，非法参数在查询前返回 422

### Requirement: 成员管理审计与并发
成员创建、禁用、移除和恢复 MUST 在同一事务中写入业务数据与成功审计；任何写入失败 MUST 整体回滚。并发创建 MUST 由唯一约束收敛为单一成功，并发状态转换 MUST 串行化并重新检查当前状态，失败审计 MUST 在回滚后独立持久化且只含白名单 ID 与状态。

#### Scenario: 并发重复创建
- **WHEN** 两个并发请求为同一租户和用户创建成员
- **THEN** 最多一个请求创建 active 成员，另一个返回 409，不出现重复成员或部分成功

#### Scenario: 审计失败回滚
- **WHEN** 成员状态已更新但成功审计写入失败
- **THEN** 状态转换回滚，数据库保持原状态，响应不泄露 SQL 或约束原文

### Requirement: 本地可信租户管理员引导
初始数据 SQL MUST 为 `default` 显式建立 active 成员并分配 `tenant_admin`。除该可信初始化数据外，新租户首个 active 成员及 `tenant_admin` 分配 MUST 只能由本地可信 `seed --tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 初始化；两个参数 MUST 成对提供，目标租户与目标用户 MUST 为 active，租户 MUST 已有 active 的 `tenant_admin` 系统角色。该路径 MUST 幂等：已存在 active 成员时复用并补齐角色关系，已存在 disabled/removed 成员时 MUST 拒绝而不自动恢复；实际新增 MUST 使用 `actor_type = system` 审计，且 MUST NOT 通过 HTTP 平台权限暴露或由平台角色权限推导。

#### Scenario: 可信 seed 幂等初始化
- **WHEN** 本地运维对没有 active 成员的新租户与 active 全局用户成对执行 `--tenant-admin-tenant-id` 与 `--tenant-admin-user-id` 两次
- **THEN** 首次创建 active 成员并授予 `tenant_admin`（各写一条 system 成功审计），第二次不重复写入成员或角色关系、不重复写成功审计

#### Scenario: 初始 default 成员后 seed 保持幂等
- **WHEN** 新库完成初始数据迁移后，对 SQL 已建立的 `default` 成员与 `platform.admin` 执行成对 bootstrap 参数
- **THEN** seed 复用既有 active 成员与 `tenant_admin` 关系，不新增成员、角色关系或成功审计；将其禁用或移除后，seed 拒绝恢复并写失败审计

#### Scenario: 不恢复 disabled 或 removed 成员
- **WHEN** 目标租户与用户对应的成员记录已为 `disabled` 或 `removed`
- **THEN** bootstrap 返回 `ROLE.ASSIGNMENT_TARGET_INVALID` 并记录 `tenant.bootstrap` system 失败审计，成员状态与既有角色关系不变
