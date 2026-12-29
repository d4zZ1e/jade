# Spec Delta

## MODIFIED Requirements

### Requirement: 可信目录同步
资源与权限目录 MUST 由版本化代码声明、版本化 SQL 数据迁移或可信 seed 流程维护，运行期租户管理员和普通业务请求 MUST NOT 创建、改名、改 scope 或删除安全权限。seed 同步 MUST 幂等、按稳定 code 更新描述与状态，并将代码中移除的定义停用而非复用 code。首次 SQL 迁移 MUST 使用与发布版本代码一致的目录快照，保留兼容既有定义的 ID，语义冲突或已停用定义 MUST 拒绝而非覆盖；已发布 SQL 快照 MUST 不随未来目录修改而重写。

#### Scenario: 幂等同步与停用
- **WHEN** 可信同步连续执行两次相同目录，随后目录移除某个权限并重新同步
- **THEN** 相同定义保持原 ID 与 code 且不重复；移除的权限变为 disabled，不再产生允许决定，历史和审计仍保留原标识

#### Scenario: scope 漂移拒绝
- **WHEN** 已注册资源或权限在新代码声明中改变 scope、资源前缀或动作语义
- **THEN** 同步失败并要求显式版本迁移，不静默改写既有授权

#### Scenario: SQL 初始化目录与发布代码一致
- **WHEN** 对未初始化的新数据库应用首次 SQL 数据迁移并检查该版本的运行期目录与系统角色模板
- **THEN** 资源 code/scope、权限 code/resource/action 和明确角色权限集合一致，所有路由声明的权限均可在对应目录解析

#### Scenario: 已发布快照保持不可变
- **WHEN** 后续版本增删资源、权限或模板授权
- **THEN** 不改写已发布初始化 SQL；变更经新的版本化迁移或显式 seed 同步交付，历史快照继续按其发布版本验证
