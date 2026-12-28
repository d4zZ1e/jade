# database-isolation Specification

## Purpose

为多租户数据访问提供明确的连接、事务和隔离契约，使查询与写入都受服务端可信租户边界约束。通过真实数据库约束和最小权限验证，避免仅依赖 Handler 过滤造成的越权及不一致。

## Requirements

### Requirement: 有界连接与查询
系统 MUST 配置连接池最大/最小连接数、获取超时、空闲超时和生命周期，结合数据库 statement_timeout 与应用超时限制查询。生产运行账号 MUST 无 DDL 权限，迁移使用独立账号，连接 MUST 校验 TLS 证书及目标主机。

#### Scenario: 耗尽与超时
- **WHEN** 池耗尽或查询超出 statement_timeout
- **THEN** 请求在配置期限内失败并转换为脱敏错误，连接能够恢复使用，不无限等待

#### Scenario: 最小权限
- **WHEN** 使用生产等价运行账号尝试 CREATE、ALTER 或 DROP
- **THEN** PostgreSQL 拒绝操作，正常 DML 仍可执行

### Requirement: 参数化与安全动态查询
所有用户输入 MUST 参数绑定，动态列名与方向 MUST 映射到静态白名单；固定查询使用可校验 SQL，提交与迁移后 schema 一致的离线元数据。不得通过字符串插值拼接用户输入。

#### Scenario: 注入与白名单
- **WHEN** sort 包含 SQL 片段、未知列或方向
- **THEN** 非法排序被拒绝，不执行附加 SQL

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

### Requirement: 显式事务和错误边界
应用服务 MUST 显式管理事务，事务内 Repository 及成功关键操作审计共享同一连接；错误 MUST 回滚，不进行长时间外部网络调用。更新 MUST 检查受影响行数；已知 SQLSTATE 和约束映射为稳定业务错误，未知错误不得泄露数据库原文。

#### Scenario: 提交与失败回滚
- **WHEN** 在真实 PostgreSQL 中执行含数据写入及审计的事务，并在第二次写入故意失败
- **THEN** 成功路径二者同时提交，失败路径二者均不存在，连接后续仍可用

#### Scenario: 更新不可见记录
- **WHEN** 带正确租户条件的更新影响零行
- **THEN** 返回 404 而不是虚假的成功或其他租户记录的存在信息
