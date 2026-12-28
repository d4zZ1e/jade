# Spec Delta

## MODIFIED Requirements

### Requirement: 全操作租户隔离
租户 Repository MUST 接收可信 TenantContext 并在读取、写入、删除、关联、聚合和批量操作中限定租户。缺少上下文 MUST 拒绝；请求 tenant_id 只可作为经校验的选择输入。平台跨租户操作 MUST 使用独立授权入口，禁止以 0 或负 ID 表示特权。

#### Scenario: 跨租户操作矩阵
- **WHEN** 租户 A 主体尝试读取、更新、删除、恢复、列出或统计租户 B 的成员或其他租户记录，或关联 B 的角色、成员
- **THEN** B 数据不返回、不修改、不被关联或计入统计；不可见单资源按 404 处理，批量越界不产生部分越权写入

#### Scenario: 租户作用域不来自请求
- **WHEN** 租户 A 主体在查询、请求体或 Header 中提交租户 B 的 tenant_id
- **THEN** 租户内仓储仍只绑定可信 TenantContext 的 tenant_id，B 数据不参与查询或写入

### Requirement: 数据库归属约束
租户数据 MUST 使用非空 tenant_id、租户内唯一约束及正 Snowflake 标识，时间为 UTC TIMESTAMPTZ，更新 MUST 维护 updated_at。除明确设计为无外键的 `tenant_members` 外，带复合归属的关联表 MUST 使用同时包含 tenant_id 的复合外键；`tenant_members` MUST NOT 定义到 `tenants` 或 `users` 的外键，引用完整性 MUST 由同一应用事务验证。全局与平台表 MUST NOT 强制 tenant_id，且只能经独立平台授权访问。全局 `users` 与 `user_credentials` MUST 由生产迁移创建并以数据库约束验证 ID、唯一性、归属与外键，不得以测试 fixture 替代。

#### Scenario: 同名与跨租户关联
- **WHEN** 两个租户写入相同租户内业务编码、同租户写入重复值、直接 SQL 插入非法混合归属关系，或向 `tenant_members` 写入重复 `(tenant_id,user_id)`、非正 ID、空 scope 或未知状态
- **THEN** 唯一、CHECK 以及适用的复合外键拒绝非法写入，合法成员关系仍可正常写入

#### Scenario: 全局用户与凭据数据库约束
- **WHEN** 直接在真实 PostgreSQL 写入非正用户或凭据主键、重复规范化 username/email、重复 `(user_id, credential_type)`、缺失用户关联，或删除仍有凭据的用户
- **THEN** CHECK、唯一约束或外键拒绝非法写入，合法全局记录可正常 DML，且全局表不要求 tenant_id

#### Scenario: 无外键成员关系与运行权限
- **WHEN** 检查 `tenant_members` 约束及运行账号权限
- **THEN** 该表没有指向 `tenants` 或 `users` 的外键，运行账号仅能 SELECT/INSERT/UPDATE 允许列且无 DELETE 或 DDL 权限；成员关系仍保留 `(tenant_id,user_id)` 唯一约束
