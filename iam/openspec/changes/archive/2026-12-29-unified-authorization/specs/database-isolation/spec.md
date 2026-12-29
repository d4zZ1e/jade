# Spec Delta

## ADDED Requirements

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
