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
跨聚合用例 MUST 由拥有该用例的模块 `service/` 显式管理事务：在同一事务内按固定顺序调用相关模块 Repository trait 或 crate 内 `tx` 片段获取行锁并执行本表读写，并让本表 SQL 与成功关键操作审计共享同一连接。模块 `infrastructure/` 的 Repository 实现与 `tx` 片段 MUST NOT 自行开启或提交事务，业务模块 Service MUST NOT 跨模块拼接事务或调用其他模块 Service。错误 MUST 回滚，不进行长时间外部网络调用；回滚后的失败审计 MUST 使用独立事务。更新 MUST 检查受影响行数；已知 SQLSTATE 和约束映射为稳定业务错误，未知错误不得泄露数据库原文。

#### Scenario: 提交与失败回滚
- **WHEN** 在真实 PostgreSQL 中执行含数据写入及审计的事务，并在第二次写入故意失败
- **THEN** 成功路径二者同时提交，失败路径二者均不存在，连接后续仍可用

#### Scenario: 更新不可见记录
- **WHEN** 带正确租户条件的更新影响零行
- **THEN** 返回 404 而不是虚假的成功或其他租户记录的存在信息

#### Scenario: 跨模块事务保持单连接
- **WHEN** 用例需要同时写入 User、Tenant、Member 等模块的数据
- **THEN** 拥有该用例的模块 `service/` 在同一事务连接上按固定顺序获取各表行锁并执行相关模块 Repository trait 或 `tx` 片段；任一步失败时全部业务写入回滚，不产生部分提交

### Requirement: 授权目录与角色数据库约束
授权表 MUST 使用正 Snowflake 主键、命名 CHECK、唯一约束和适用的复合外键。Resource code、Permission code 必须全局唯一；租户角色的 `(tenant_id, code)` 必须唯一；平台角色必须以空 `tenant_id` 和独立平台域表达。租户角色的授权及成员分配 MUST 使用同时包含 `tenant_id` 的复合外键，禁止把角色或成员关联到其他租户。

#### Scenario: 直接写入混合租户授权
- **WHEN** 直接 SQL 把租户 A 的角色授予租户 B 的角色关系、把租户 B 的成员分配给租户 A 的角色，或把平台角色写入租户域
- **THEN** CHECK、唯一约束或复合外键拒绝写入，既有授权不变

#### Scenario: 非法目录与版本值
- **WHEN** 直接写入重复权限 code、未知 scope/status、零或负 version、非正角色 ID 或修改受保护的角色域字段
- **THEN** 数据库约束拒绝非法值，合法目录与角色记录仍可正常 DML

### Requirement: 授权变更并发与最小权限
角色更新与删除 MUST 以 `tenant_id`/作用域、ID 和当前 `version` 作为原子条件并检查受影响行数；授权关系 MUST 由唯一约束收敛并发重复写入。`iam_runtime` 对授权表 MUST 仅获得所需最小 DML，不得拥有 DDL、TRUNCATE 或不必要的宽泛 DELETE 权限，审计表权限保持只增不改。

#### Scenario: 并发版本竞争
- **WHEN** 两个事务以同一旧版本更新角色，或并发授予同一角色权限
- **THEN** 版本更新至多一个成功且另一个得到冲突；重复授权由唯一约束收敛为单行，不出现重复关系

#### Scenario: 运行账号越权检查
- **WHEN** 使用生产等价的 `iam_runtime` 尝试创建、修改或删除授权表结构、清空授权表或改写审计事实
- **THEN** PostgreSQL 拒绝操作，正常角色与授权读写仍按列级授权执行
