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
租户 Repository MUST 接收可信 TenantContext 并在读取、写入、删除、关联、聚合和批量操作中限定租户。缺少上下文 MUST 拒绝；请求 tenant_id 只可作为经校验的选择输入。平台跨租户操作 MUST 使用独立授权入口，禁止以 0 或负 ID 表示特权。

#### Scenario: 跨租户操作矩阵
- **WHEN** 租户 A 主体尝试读取、更新、删除租户 B 记录，或关联 B 的角色、成员并查询统计或批量操作
- **THEN** B 数据不返回、不修改、不被关联或计入统计；不可见单资源按 404 处理，批量越界不产生部分越权写入

### Requirement: 数据库归属约束
租户数据 MUST 使用非空 tenant_id、租户内唯一约束及同时包含 tenant_id 的复合外键；全局与平台表 MUST NOT 强制 tenant_id，且只能经独立平台授权访问。所有实体主键 MUST 为正 BIGINT Snowflake，时间为 UTC TIMESTAMPTZ，更新 MUST 维护 updated_at。本阶段交付的全局 `users` 与 `user_credentials` MUST 由生产迁移创建，并以数据库约束验证 ID、唯一性、归属与外键，不得以测试 fixture 替代。

#### Scenario: 同名与跨租户关联
- **WHEN** 两租户创建相同 code，同租户重复 code，或直接 SQL 插入混合归属关系
- **THEN** 跨租户同名允许，同租户重复与跨租户关联由数据库拒绝

#### Scenario: 全局用户与凭据数据库约束
- **WHEN** 直接在真实 PostgreSQL 写入非正用户或凭据主键、重复规范化 username/email、重复 `(user_id, credential_type)`、缺失用户关联，或删除仍有凭据的用户
- **THEN** CHECK、唯一约束或外键拒绝非法写入，合法全局记录可正常 DML，且全局表不要求 tenant_id

### Requirement: 显式事务和错误边界
应用服务 MUST 显式管理事务，事务内 Repository 及成功关键操作审计共享同一连接；错误 MUST 回滚，不进行长时间外部网络调用。更新 MUST 检查受影响行数；已知 SQLSTATE 和约束映射为稳定业务错误，未知错误不得泄露数据库原文。

#### Scenario: 提交与失败回滚
- **WHEN** 在真实 PostgreSQL 中执行含数据写入及审计的事务，并在第二次写入故意失败
- **THEN** 成功路径二者同时提交，失败路径二者均不存在，连接后续仍可用

#### Scenario: 更新不可见记录
- **WHEN** 带正确租户条件的更新影响零行
- **THEN** 返回 404 而不是虚假的成功或其他租户记录的存在信息
