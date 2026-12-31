# authorization-administration Specification

## Purpose

定义角色、角色权限和成员角色分配的可审计管理生命期，使租户管理员能够维护本租户权限，同时保护系统角色并隔离平台角色域。

## Requirements

### Requirement: 角色模型与作用域
Role MUST 包含 `id`、`tenant_id`、`code`、`name`、`description`、`status`、`is_system`、`created_at`、`updated_at` 与正 `version`。租户角色 MUST 具有非空 `tenant_id` 且 `code` 在租户内唯一；平台角色 MUST 使用空 `tenant_id` 且 `code` 在平台域唯一；角色作用域、`tenant_id` 与 `code` 创建后 MUST NOT 修改。

#### Scenario: 租户内编码唯一与跨租户可重名
- **WHEN** 租户 A 创建 `admin` 角色后，租户 B 也创建 `admin`，或租户 A 再创建大小写等价的 `ADMIN`
- **THEN** 前两者分别成功且角色 ID 与租户不同；租户 A 的重复编码返回 409 `ROLE.CODE_CONFLICT`

#### Scenario: 禁止作用域漂移
- **WHEN** PATCH 请求试图修改角色 `tenant_id`、`code`、`is_system`、`id` 或创建时间，或把租户角色改为平台角色
- **THEN** 请求在写入前被拒绝，角色保持原作用域和标识

### Requirement: 角色状态与并发版本
角色状态 MUST 仅为 `active` 或 `disabled`。读取响应 MUST 返回当前 `version`；修改与删除 MUST 校验调用方读取时的 `version`，在同一事务内原子递增。过期版本 MUST 返回 412 `ROLE.VERSION_CONFLICT`，且不覆盖其他管理员的更新。

#### Scenario: 并发修改同一角色
- **WHEN** 两个管理员以相同旧版本并发 PATCH 同一角色
- **THEN** 至多一个更新成功并把版本递增一次，另一个返回 412，最终数据对应成功请求

#### Scenario: 出错不消耗版本或产生审计成功
- **WHEN** 角色 PATCH 因字段非法、角色不存在或权限不足失败
- **THEN** 角色名称、状态与版本均保持不变，也不写入成功审计

### Requirement: 系统角色保护
系统角色的定义、状态、权限授予和删除 MUST 仅由可信初始化或可信同步流程维护。普通租户或平台管理接口 MAY 将 active 系统角色分配给主体，但 MUST NOT 修改其名称、描述、状态、权限、`is_system`、作用域或删除该角色。

#### Scenario: 尝试修改或删除系统角色
- **WHEN** 管理员通过角色 PATCH、角色 DELETE、权限授予或权限撤销接口操作 `is_system = true` 的角色
- **THEN** 返回稳定 403/409 保护错误，角色定义、授权与主体分配保持不变

#### Scenario: 系统角色仍可显式分配
- **WHEN** 具有 `iam:role:assign` 的租户管理员把 active 系统角色分配给同租户 active 成员
- **THEN** 分配按普通规则成功；它只增加该成员的允许权限，不改变角色定义或跨租户生效

### Requirement: 角色权限授予与撤销
管理员 MUST 只能向角色授予或撤销目录中已注册、active 且作用域匹配的权限。角色权限授予接口 MUST 接收权限码列表并整批原子处理：按首次出现去重，任一权限缺失、disabled、跨作用域、写入或审计失败 MUST 拒绝整批并回滚，不得部分生效。重复授予或撤销同一关系 MUST 幂等；授予 MUST 不创建新权限、不修改目录、不支持通配符。撤销 MUST 使该权限在后续请求中立即失效。

#### Scenario: 授予与撤销生命周期
- **WHEN** 已授权管理员向租户角色授予 `iam:role:read`，随后撤销，再重复撤销同一权限
- **THEN** 首次授予后关系存在且可授权；首次撤销后关系消失、后续请求拒绝；重复撤销保持幂等且不产生第二次成功审计

#### Scenario: 跨域或未知权限
- **WHEN** 租户管理员提交的权限码列表中包含 `platform:tenant:update`、未注册编码、disabled 权限或属于其他资源的拼装编码
- **THEN** 整批请求被拒绝，不持久化该批次中的任何角色权限关系

#### Scenario: 批量授予、去重与幂等
- **WHEN** 管理员一次提交包含多个有效权限码（可含重复项）的列表，随后以相同列表重试
- **THEN** 首次请求按首次出现顺序去重并写入全部缺失关系，响应返回对应权限数组；重复项与重复请求不产生额外关系或成功审计

### Requirement: 成员与平台用户角色分配
租户角色 MUST 仅分配给同一可信租户的成员；平台角色 MUST 仅分配给活跃全局用户且 MUST NOT 产生成员关系或 `TenantContext`。平台 HTTP 权限 MUST NOT 管理租户成员、租户角色或租户成员角色分配，`/api/v1/platform/tenants/{tenant_id}/...` 端点 MUST 不注册；新租户首个 active 成员与 `tenant_admin` 分配 MUST 只能由本地可信 `seed --tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 以 system 审计建立，不构成平台权限例外。重复分配或取消 MUST 幂等；跨租户的角色或成员标识 MUST 按不可见资源返回 404。

#### Scenario: 租户角色隔离
- **WHEN** 租户 A 管理员使用租户 B 的角色 ID 或成员 ID 为本租户成员分配角色
- **THEN** 返回 404，A 与 B 的分配关系均不变，目标 B 数据不泄露

#### Scenario: 平台角色不授予租户权限
- **WHEN** 用户只被分配平台角色并访问普通租户路由
- **THEN** 仍必须通过 active 成员门禁；即使成员门禁通过，也只按 `tenant:<id>` 域内的独立角色授权

#### Scenario: 平台不能管理租户角色与成员角色
- **WHEN** 平台主体访问 `/api/v1/platform/tenants/{tenant_id}/roles` 或 `/api/v1/platform/tenants/{tenant_id}/members/{member_id}/roles...`
- **THEN** 返回 404 且不读写任何租户角色、成员或分配关系；平台域角色管理只覆盖 `/api/v1/platform/roles` 与 `/api/v1/platform/users/{user_id}/roles`

#### Scenario: 新租户管理员由本地可信 seed 建立
- **WHEN** 运维需要为新租户建立首个 active 成员并授予 `tenant_admin`
- **THEN** 仅能通过成对的 `--tenant-admin-tenant-id`/`--tenant-admin-user-id` 本地可信 bootstrap 完成，并在实际新增时写 system 审计；平台角色、平台权限与 HTTP 管理接口均不能代为建立

#### Scenario: 非 active 主体不产生有效授权
- **WHEN** 成员已 disabled/removed 或全局用户已 disabled，即使仍存在角色分配记录
- **THEN** 后续请求被主体或成员门禁拒绝，角色分配不参与允许决定

### Requirement: 授权变更审计与事务
角色创建、更新、删除、权限授予/撤销和主体角色分配/取消 MUST 在单一事务内写入业务数据及成功审计，失败 MUST 整体回滚；应用服务回滚后的失败审计 MUST 独立持久化。版本化 SQL 初始化授权的失败 MUST 通过迁移任务非零退出和脱敏部署日志记录，成功审计仍 MUST 与 SQL 数据变更同事务。审计 payload MUST 仅含角色/权限/主体的白名单标识、code、status 与 version，不得包含凭据、Token 或原始请求体。

#### Scenario: 审计失败回滚授权
- **WHEN** 角色权限已插入或撤销但同事务成功审计写入失败
- **THEN** 授权关系保持操作前状态，响应不泄露数据库细节

#### Scenario: 失败审计不泄露输入
- **WHEN** 授权请求包含非法字段、未知扩展属性或敏感哨兵并触发失败审计
- **THEN** 失败事件只记录稳定动作、结果、固定失败原因和白名单标量，不包含哨兵值或原始异常文本

#### Scenario: SQL 初始化授权失败
- **WHEN** 初始化数据迁移在写入初始平台/租户角色分配、初始成员关系或其成功审计时失败
- **THEN** 本数据版本的目录、主体、角色、授权、成员关系和成功审计全部回滚，迁移任务报告脱敏失败，管理 API 的独立失败审计规则不受影响
