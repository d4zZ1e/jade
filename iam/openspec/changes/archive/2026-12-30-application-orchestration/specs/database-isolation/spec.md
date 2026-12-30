# Spec Delta

## MODIFIED Requirements

### Requirement: 显式事务和错误边界
跨聚合用例 MUST 由 `api/src/application/` 编排层显式管理事务，事务内按固定顺序调用各模块 `tx.rs` 片段，并让本表 SQL 与成功关键操作审计共享同一连接；业务模块 Service 与私有 repository MUST NOT 跨模块开启或拼接事务。错误 MUST 回滚，不进行长时间外部网络调用；回滚后的失败审计 MUST 使用独立事务。更新 MUST 检查受影响行数；已知 SQLSTATE 和约束映射为稳定业务错误，未知错误不得泄露数据库原文。

#### Scenario: 提交与失败回滚
- **WHEN** 在真实 PostgreSQL 中执行含数据写入及审计的事务，并在第二次写入故意失败
- **THEN** 成功路径二者同时提交，失败路径二者均不存在，连接后续仍可用

#### Scenario: 更新不可见记录
- **WHEN** 带正确租户条件的更新影响零行
- **THEN** 返回 404 而不是虚假的成功或其他租户记录的存在信息

#### Scenario: 跨模块事务保持单连接
- **WHEN** 用例需要同时写入 User、Tenant、Member 等模块的数据
- **THEN** application 在同一事务连接上按固定顺序获取各表行锁并执行模块 `tx.rs` 片段；任一步失败时全部业务写入回滚，不产生部分提交
