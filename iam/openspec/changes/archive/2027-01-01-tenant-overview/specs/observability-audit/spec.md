# Spec Delta

## MODIFIED Requirements

### Requirement: 授权配置审计
角色创建、更新、删除、角色权限授予/撤销以及成员或平台用户角色分配/取消 MUST 记录稳定审计动作。成功事件 MUST 与业务写入同事务提交；应用服务授权失败或事务回滚后 MUST 独立记录脱敏失败事件，版本化 SQL 迁移失败适用迁移任务的脱敏部署记录。审计 MUST 包含可信 actor、所属平台或租户域及受影响角色/授权资源标识；SQL 初始化成功事件 MUST 使用 system actor，不伪造已登录管理员，其中 `default` 的 `member.create` 与租户域 `role.assign` MUST 带目标 `tenant_id`。平台 HTTP 接口 MUST NOT 产生跨租户成员或租户角色管理事件；本地可信 `seed --tenant-admin-tenant-id ... --tenant-admin-user-id ...` 引导租户管理员时 MUST 使用 `actor_type = system`、`actor_id IS NULL` 与目标 `tenant_id`。

#### Scenario: 平台与租户 actor 归属
- **WHEN** 平台管理员修改平台角色，或租户管理员修改本租户角色与成员角色分配
- **THEN** 平台事件使用 actor_type = platform 且不伪造租户上下文；租户事件使用 actor_type = tenant、可信 tenant_id 和已验证用户 actor_id，不接受请求覆盖

#### Scenario: seed 租户管理员引导审计
- **WHEN** 本地可信 seed 为新租户建立首个 active 成员并授予 `tenant_admin`
- **THEN** 实际新增时分别以 `actor_type = system`、`actor_id IS NULL`、`tenant_id` 为目标租户记录 `member.create` 与 `role.assign` 成功事件；幂等重复不重复写成功审计，disabled/removed 成员被拒绝并记录 `tenant.bootstrap` 失败事件

#### Scenario: 成功与失败事务路径
- **WHEN** 角色授权成功提交，或业务写入后成功审计失败，或角色冲突在事务前被拒绝
- **THEN** 成功时业务与审计同时存在；审计失败时业务完全回滚；应用服务的冲突失败事件在回滚后独立存在，三者均不产生伪报成功记录

#### Scenario: 初始化授权系统审计
- **WHEN** SQL 数据迁移新增初始租户、用户、目录、系统角色、角色权限、初始平台管理员分配、`default` 成员及 `tenant_admin` 分配
- **THEN** 实际新增关系（`202612310001` 写入 71 条，含 `iam.initialize`）具有稳定动作、system actor、准确目标 ID 与相应域，`default` 成员和租户域角色事件带目标 `tenant_id`；快照仅含批准字段，不包含凭据、完整 SQL 或占位邮箱

#### Scenario: 租户总览权限迁移审计
- **WHEN** `202701010001` 新增 `iam:overview` 资源、`iam:overview:read` 权限并为既有 `tenant_admin` 系统角色补授该权限
- **THEN** 写入 1 条 `catalog.resource.sync`、1 条 `catalog.permission.sync`（`tenant_id IS NULL`），并为每个既有 `tenant_admin` 写入 1 条带目标 `tenant_id` 与角色 `resource_id` 的 `role.permission.grant` system 成功事件；新库默认租户完整迁移共 74 条审计，payload 仅含批准标量键且不含描述或 SQL
