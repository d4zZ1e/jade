# Spec Delta

## MODIFIED Requirements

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
