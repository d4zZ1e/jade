# 审计接口

AuditEvent 由 api/audit 维护，与运行日志独立，不接受外部请求直接提交事件。事件 id、租户、actor 与资源等实体 ID 使用统一 Snowflake 生成器；`request_id` 是服务端 RFC 9562 UUID v7 关联标识，入库到 `audit_events.request_id UUID`，与实体主键相互独立；时间为 UTC。平台/系统事件可无 tenant_id；租户事件必须包含 tenant_id 和 actor_id。

成功关键操作在同一 SQLx 事务内调用 AuditService::record_success，传入同一个事务连接，然后一起 commit。审计失败必须使业务事务失败；禁止吞掉错误或记录一条普通成功日志替代。

失败业务操作先 rollback，再调用 record_failure 独立事务持久化。记录失败原因使用固定 FailureReason，不接收原始异常字符串。持久化失败显式返回错误并发出 audit.persistence_failed 脱敏告警；本阶段不宣称具备可靠队列。

before_data/after_data 在入库前只保留 code/name/status/version 白名单标量，嵌套对象和数组不被信任，其他字段剔除。事件不受 EnvFilter、运行日志级别或后续采样策略影响。

## 租户与成员审计

租户创建与更新使用平台 actor：`actor_type` 为 `platform`，`actor_id` 来自已验证平台主体，动作为 `tenant.create`、`tenant.update`。成员创建、状态更新与显式恢复使用动作 `member.create`、`member.update`、`member.restore`，成功事件与业务写入处于同一事务，审计失败必须回滚业务。

- 租户内成员入口：`actor_type` 为 `tenant`，`tenant_id` 来自可信 `TenantContext`，`actor_id` 为已验证用户身份；不接受请求体或 Header 覆盖。平台 HTTP 接口不存在跨租户成员管理入口，因此不会产生 `actor_type = 'platform'` 的成员管理事件。
- 本地 `seed --tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 初始化首个租户管理员：`actor_type = 'system'`、`actor_id IS NULL`、`tenant_id` 为目标租户；实际新增成员时记录 `member.create`，实际新增 `tenant_admin` 角色分配时记录 `role.assign`，幂等重复不重复写成功事件，失败记录 `tenant.bootstrap` 固定失败原因。

租户与成员事件的 `before_data`/`after_data` 仅写入白名单标量 `status`，不记录租户 `code`、`name`、username、email、原始 SQL 错误或约束文本。同步幂等的成员 PATCH 不产生成功审计；非法转换与冲突在回滚后独立写入脱敏失败审计，`failure_reason` 仅使用固定枚举。`resolve_active` 的拒绝不产生成员审计或额外泄露原因。

## 授权管理与目录审计

授权管理的成功事件与对应的角色、角色权限或角色分配写入共享同一事务，任一写入失败都会回滚整个业务事务；失败路径在业务事务回滚后通过独立事务写入 `result = 'failure'`，并使用固定 `failure_reason`（`conflict`、`validation`、`internal` 等），不记录数据库错误文本。

固定动作与宿主语义如下：

- `catalog.resource.sync`、`catalog.permission.sync`：由可信 `seed` 或版本化 SQL 数据初始化触发，`actor_type = 'system'`、`actor_id IS NULL`、`tenant_id IS NULL`；无实际变更时不写事件。
- `role.create`、`role.update`、`role.delete`：租户入口使用 `actor_type = 'tenant'`、可信 `TenantContext.tenant_id` 与已验证用户 `actor_id`；平台角色入口使用 `actor_type = 'platform'`、`tenant_id IS NULL` 与已验证平台用户 `actor_id`。
- `role.permission.grant`、`role.permission.revoke`：归属规则与角色入口一致；仅当角色权限关系实际插入或删除时写成功事件，重复 grant/revoke 保持幂等且不重复审计。
- `role.assign`、`role.unassign`：租户内成员角色分配使用租户 actor 和可信租户；平台用户分配使用 `actor_type = 'platform'` 且 `tenant_id IS NULL`。平台不存在跨租户成员角色管理入口。仅实际新增或删除关系时写成功事件。
- `role.assign` 也用于本地可信 `api-server seed --platform-admin-user-id` 的平台管理员引导（`actor_type = 'system'`、`actor_id IS NULL`、`tenant_id IS NULL`）以及 `seed --tenant-admin-tenant-id ... --tenant-admin-user-id ...` 的租户管理员引导（`actor_type = 'system'`、`actor_id IS NULL`、`tenant_id` 为目标租户）。

授权成功与失败事件均以受影响角色作为 `resource_type = 'role'`，`resource_id` 为角色 ID。`before_data`/`after_data` 经 `audit.redacted` 二次约束，只允许 `code`、`name`、`status`、`version` 四个标量键：角色快照记录角色 `code`/`name`/`status`/`version`；角色权限 grant/revoke 记录权限 `code`、角色 `name`、权限 `status` 与角色 `version`。描述文本、完整请求体、成员/用户扩展属性、审计哨兵、Token、Cookie、原始 SQL 与约束错误均不会入库。失败快照同样只来自可信角色行或固定枚举，不复制请求中的自由文本。

## SQL 首次数据及 seed 凭据审计

`202612310001`（数据源 `migrations/initial_data.sql`）在新库只对实际 INSERT RETURNING 的新增数据写 system 成功事件：tenant.create、user.create、catalog.resource.sync（9）、catalog.permission.sync（27）、role.create（2）、role.permission.grant（27）、平台域 role.assign（1）、default 租户 member.create（1）与租户域 role.assign（1），并以 iam.initialize 标记本版本成功，共 71 条。未变更的兼容旧对象不产生变更审计。已应用预发布 `202612290002` 的旧卷仅追加实际新增的 member.create、租户域 role.assign 与新的 iam.initialize，共 3 条，保留旧审计与凭据。使用冻结正 Snowflake ID 和 UUID v7、实际执行时间，目标 ID 与域准确；payload 只包含 code/name/status/version，不含占位邮箱、SQL、描述、密码或 PHC。

`202701010001`（`migrations/202701010001_tenant_overview_permission.sql`）继续对实际新增数据写入 system 成功事件：`catalog.resource.sync`（`iam:overview`）、`catalog.permission.sync`（`iam:overview:read`）各 1 条且 `tenant_id IS NULL`；对迁移时每个既有的 `tenant_admin` 系统角色写入 1 条 `role.permission.grant`，带目标 `tenant_id`、`resource_id` 为角色 ID，`after_data` 为 `{"code":"iam:overview:read","name":"Tenant Administrator","status":"active","version":1}`。新库默认租户因此新增 3 条审计（完整迁移共 74 条）；多租户既有库按实际租户数每条租户管理员新增一条授权审计。所有事件使用冻结或按既有分配规则推导的正 Snowflake ID、UUID v7 Request ID、`actor_type = 'system'`、`actor_id IS NULL`、`result = 'success'`，不包含描述、SQL 或操作者凭据。

数据与成功审计由 SQLx 同事务提交，故障整体回滚。SQL 失败通过迁移任务非零退出及固定脱敏部署错误记录，不在已回滚 SQL 事务外伪造独立失败审计。该例外仅限版本化 SQL，不改变服务/API/seed 的失败审计。

显式带密码调用 seed 的 credential.set 使用 actor_type=system、actor_id=NULL；新增时成功审计与凭据同连接同事务，已有跳过时无成功事件，失败回滚后独立记录固定失败原因。独立审计也不可写时非零退出并发出脱敏 audit.persistence_failed，不能将日志当作已持久化审计。目录同步、角色同步与凭据阶段分别提交。
