# Spec Delta

## MODIFIED Requirements

### Requirement: 数据库归属约束
租户数据 MUST 使用非空 tenant_id、租户内唯一约束及同时包含 tenant_id 的复合外键；全局与平台表 MUST NOT 强制 tenant_id，且只能经独立平台授权访问。所有实体主键 MUST 为正 BIGINT Snowflake，时间为 UTC TIMESTAMPTZ，更新 MUST 维护 updated_at。本阶段交付的全局 `users` 与 `user_credentials` MUST 由生产迁移创建，并以数据库约束验证 ID、唯一性、归属与外键，不得以测试 fixture 替代。

#### Scenario: 同名与跨租户关联
- **WHEN** 两租户创建相同 code，同租户重复 code，或直接 SQL 插入混合归属关系
- **THEN** 跨租户同名允许，同租户重复与跨租户关联由数据库拒绝

#### Scenario: 全局用户与凭据数据库约束
- **WHEN** 直接在真实 PostgreSQL 写入非正用户或凭据主键、重复规范化 username/email、重复 `(user_id, credential_type)`、缺失用户关联，或删除仍有凭据的用户
- **THEN** CHECK、唯一约束或外键拒绝非法写入，合法全局记录可正常 DML，且全局表不要求 tenant_id
