# Spec Delta

## ADDED Requirements

### Requirement: 授权配置审计
角色创建、更新、删除、角色权限授予/撤销以及成员或平台用户角色分配/取消 MUST 记录稳定审计动作。成功事件 MUST 与业务写入同事务提交；授权失败或事务回滚后 MUST 独立记录脱敏失败事件。审计 MUST 包含可信 actor、所属平台或租户域及受影响角色/授权资源标识。

#### Scenario: 平台与租户 actor 归属
- **WHEN** 平台管理员修改平台角色，或租户管理员修改本租户角色与成员角色分配
- **THEN** 平台事件使用 `actor_type = platform` 且不伪造租户上下文；租户事件使用 `actor_type = tenant`、可信 `tenant_id` 和已验证用户 `actor_id`，不接受请求覆盖

#### Scenario: 成功与失败事务路径
- **WHEN** 角色授权成功提交，或业务写入后成功审计失败，或角色冲突在事务前被拒绝
- **THEN** 成功时业务与审计同时存在；审计失败时业务完全回滚；冲突失败事件在回滚后独立存在，三者均不产生伪报成功记录

### Requirement: 授权审计白名单
授权审计的 `before_data`/`after_data` MUST 仅保留经批准的标量快照，例如 `code`、`name`、`status`、`version` 和权限编码；MUST NOT 保存完整请求体、扩展属性、权限目录备注中的自由文本、凭据、Token、Cookie 或原始 SQL 与约束错误。

#### Scenario: 未知字段与敏感哨兵
- **WHEN** 角色或授权请求携带未知字段、超长自由文本或唯一敏感哨兵并进入成功或失败审计路径
- **THEN** 审计中不出现哨兵或自由文本，只保留白名单标量与固定失败原因，仍可通过 request_id、actor 与资源 ID 关联事件
