# Spec Delta

## MODIFIED Requirements

### Requirement: 全操作租户隔离
租户作用域业务 SQL MUST 仅在 Authentication、User 状态、Tenant/Member 门禁及授权通过后执行；`Platform` 跨租户业务 SQL MUST 仅在 Authentication、User 状态、`Platform` 策略及具名权限通过后执行。任一前置门禁失败 MUST 不调用 Handler 或执行相应业务读写。租户 Repository MUST 接收可信 `TenantContext` 并在读取、写入、删除、关联、聚合和批量操作中限定租户；缺少上下文 MUST 拒绝，请求 `tenant_id` 只可作为经校验的选择输入。平台跨租户操作 MUST 使用独立 `Platform` 授权入口，禁止以 0 或负 ID 表示特权。

#### Scenario: 跨租户操作矩阵
- **WHEN** 租户 A 主体尝试读取、更新、删除、恢复、列出或统计租户 B 的成员或其他租户记录，或关联 B 的角色、成员
- **THEN** B 数据不返回、不修改、不被关联或计入统计；不可见单资源按 404 处理，批量越界不产生部分越权写入

#### Scenario: 租户作用域不来自请求
- **WHEN** 租户 A 主体在查询、请求体或 Header 中提交租户 B 的 `tenant_id`
- **THEN** 租户内仓储仍只绑定可信 `TenantContext` 的 `tenant_id`，B 数据不参与查询或写入

#### Scenario: 前置门禁阻断业务 SQL
- **WHEN** Token 无效、全局 User 非 active、租户选择非法或缺失、Tenant/Member 非 active，或授权拒绝
- **THEN** 不构造可信租户作用域、不进入 Handler、不执行租户业务 SQL；认证与状态校验允许执行必要的控制数据读取，但不得返回或修改租户业务数据

#### Scenario: 平台显式跨租户入口
- **WHEN** 已通过 `Platform` 策略及具名权限校验的平台请求操作路径中显式指定的目标租户
- **THEN** SQL 只能限定到该已验证目标 `tenant_id`，不构造或依赖租户主体的 `TenantContext`，且不得以 0、负 ID 或请求体字段扩大跨租户范围
