# Spec Delta

## MODIFIED Requirements

### Requirement: 全操作租户隔离
租户作用域业务 SQL MUST 仅在 Authentication、User 状态、Tenant/Member 门禁及授权通过后执行；平台域业务 SQL MUST 仅在 Authentication、User 状态、`Platform` 策略及具名权限通过后执行，且 MUST 只操作平台域表（全局用户与凭据、租户生命周期、平台角色与平台用户角色、资源/权限目录），MUST NOT 查询或写入租户内部成员、租户角色或成员角色关系。任一前置门禁失败 MUST 不调用 Handler 或执行相应业务读写。租户 Repository MUST 接收可信 `TenantContext` 并在读取、写入、删除、关联、聚合和批量操作中限定租户；缺少上下文 MUST 拒绝，请求 `tenant_id` 只可作为经校验的选择输入。平台不提供跨租户的租户内部入口，禁止以 0、负 ID、路径参数或请求体字段代表租户内部目标。

#### Scenario: 跨租户操作矩阵
- **WHEN** 租户 A 主体尝试读取、更新、删除、恢复、列出或统计租户 B 的成员或其他租户记录，或关联 B 的角色、成员
- **THEN** B 数据不返回、不修改、不被关联或计入统计；不可见单资源按 404 处理，批量越界不产生部分越权写入

#### Scenario: 租户作用域不来自请求
- **WHEN** 租户 A 主体在查询、请求体或 Header 中提交租户 B 的 `tenant_id`
- **THEN** 租户内仓储仍只绑定可信 `TenantContext` 的 `tenant_id`，B 数据不参与查询或写入

#### Scenario: 前置门禁阻断业务 SQL
- **WHEN** Token 无效、全局 User 非 active、租户选择非法或缺失、Tenant/Member 非 active，或授权拒绝
- **THEN** 不构造可信租户作用域、不进入 Handler、不执行租户业务 SQL；认证与状态校验允许执行必要的控制数据读取，但不得返回或修改租户业务数据

#### Scenario: 平台不提供跨租户租户内部入口
- **WHEN** 平台请求访问 `/api/v1/tenants/{tenant_id}/members...` 或 `/api/v1/platform/tenants/{tenant_id}/...`
- **THEN** 路由不注册并返回 404，不执行任何租户成员或角色 SQL；平台域 SQL 只作用于平台域资源，租户内部数据只能经可信 `TenantContext` 访问
