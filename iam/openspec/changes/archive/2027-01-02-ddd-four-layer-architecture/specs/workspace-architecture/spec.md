# Spec Delta

## MODIFIED Requirements

### Requirement: 业务与基础设施边界
工程 MUST 将 IAM 业务集中于 `api/src/` 单一 library；`crates/` 只容纳 cli、config、core、database、observability、http，通用 http 不得反向依赖 api，core 不得依赖其他项目 crate。`api/src/` 下业务子模块 MUST 按 DDD 经典四层布局，按需创建 `domain/`、`service/`、`infrastructure/`、`http/`，不得创建空目录。模块 MUST 通过 domain 中的 Repository trait 或 crate 内 `tx` 片段协作，仓储实现及 SQL MUST NOT 跨模块公开；跨聚合写用例 MUST 由拥有该用例的模块 `service/` 编排，模块 Service MUST NOT 注入或调用其他模块 Service，且不存在共享 `api/src/application/`。

#### Scenario: 检查依赖及模块可见性
- **WHEN** 检查 Cargo 依赖图与模块公开接口
- **THEN** 不存在每业务模块独立 Cargo.toml、跨模块公开 repository 或 cli 内业务规则；业务模块仅通过 domain 中的 Repository trait、模块只读接口或 crate 内 `tx` 片段参与协作，共享 application 目录不存在

#### Scenario: 按需创建四层目录
- **WHEN** 检查 `api/src/` 下业务模块的目录结构
- **THEN** 每个模块只在存在对应职责时创建子目录且不存在空目录；`domain/` 仅承载领域模型、校验、领域错误与 Repository trait；`service/` 承载用例编排、事务边界与审计编排；`infrastructure/` 承载 SQLx 实现、事务片段及密码哈希、JWT、限流、Casbin 策略适配；`http/` 承载 DTO、Handler、Router、HTTP 错误映射、权限声明与安全适配，不包含业务 SQL；`domain/` 不包含 SQLx 查询或 Axum Handler

#### Scenario: 跨模块写用例由归属模块 service 编排
- **WHEN** 一个用例需要同时校验或写入多个业务模块的数据
- **THEN** 拥有该用例的模块 `service/` 在同一事务中按固定顺序调用各模块 Repository trait 或 `tx` 片段并统一提交或回滚，模块之间不存在 Service 相互依赖或循环依赖

#### Scenario: 模块事务片段保持本表所有权
- **WHEN** 模块 `service/` 调用某模块的 `tx` 片段
- **THEN** 该片段只访问本模块拥有的表和本模块类型，不调用其他模块 Service，也不自行开启或提交事务
