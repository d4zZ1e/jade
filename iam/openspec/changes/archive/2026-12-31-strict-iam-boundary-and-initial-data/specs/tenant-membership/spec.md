# Spec Delta

## ADDED Requirements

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

## MODIFIED Requirements

### Requirement: 无外键成员关系模型
`tenant_members` MUST 是独立的中间关系表，包含正 Snowflake `id`、非空正 `tenant_id` 与 `user_id`、`active`/`disabled`/`removed` 状态及 UTC 时间戳。该表 MUST NOT 定义指向 `tenants` 或 `users` 的外键，也不得复制用户名、邮箱或展示资料；创建关系前 MUST 由同一应用事务验证租户和全局用户存在。

#### Scenario: 创建合法成员关系
- **WHEN** 可信初始 SQL、本地可信 seed 或已授权租户为存在的租户与全局用户创建成员关系
- **THEN** 系统创建状态为 `active` 的成员记录，成员 ID 为正 Snowflake，全局用户与租户记录均不被修改

#### Scenario: 不产生孤儿关系
- **WHEN** 创建关系时目标租户或用户不存在，或底层数据库出现失败
- **THEN** 应用事务回滚并返回稳定 404 或内部错误，不插入无主成员记录，且不泄露另一个全局对象的存在细节

## REMOVED Requirements

### Requirement: 平台与租户双入口
