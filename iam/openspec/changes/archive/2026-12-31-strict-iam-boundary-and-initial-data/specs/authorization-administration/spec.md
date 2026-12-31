# Spec Delta

## MODIFIED Requirements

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
