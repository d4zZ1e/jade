# Spec Delta

## MODIFIED Requirements

### Requirement: 业务与基础设施边界
工程 MUST 将 IAM 业务集中于 `api/src/` 单一 library；`crates/` 只容纳 cli、config、core、database、observability、http，通用 http 不得反向依赖 api，core 不得依赖其他项目 crate。业务模块 MUST 各自拥有领域、服务、私有仓储、DTO、Handler 与路由，仓储及 SQL 不得跨模块公开。跨模块只读协作经模块只读接口或使用方模块的显式 SQL，跨聚合写用例经 `api/src/application/` 编排，模块 Service MUST NOT 注入或调用其他模块 Service。领域不得依赖 HTTP 或数据库框架。

#### Scenario: 检查依赖及模块可见性
- **WHEN** 检查 Cargo 依赖图与模块公开接口
- **THEN** 不存在每业务模块独立 Cargo.toml、跨模块公开 repository 或 cli 内业务规则；业务模块只通过模块只读接口或 crate 内 `tx.rs` 片段参与协作，application 是跨模块写事务编排的唯一入口

#### Scenario: 跨模块写用例由 application 编排
- **WHEN** 一个用例需要同时校验或写入多个业务模块的数据
- **THEN** application 在同一事务中按固定顺序调用各模块 `tx.rs` 片段并统一提交或回滚，模块之间不存在 Service 相互依赖或循环依赖

#### Scenario: 模块事务片段保持本表所有权
- **WHEN** application 调用某模块的 `tx.rs` 片段
- **THEN** 该片段只访问本模块拥有的表和本模块类型，不调用其他模块 Service，也不自行开启或提交事务
