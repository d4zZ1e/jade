# Design

## Context

项目是模块化单体 Rust Workspace，IAM 业务集中在 `api/src/` 单一 library，数据库为 PostgreSQL，使用 SQLx 与真实事务。此前业务模块采用扁平文件，跨模块用例集中到 `api/src/application/`。本次重构只调整代码组织、模块边界与用例归属，不引入新依赖、工作流引擎或通用 UnitOfWork 框架，也不改变外部 HTTP、数据库契约。

## Goals / Non-Goals

**Goals:**

- 所有业务模块按实际职责采用 `domain/`、`service/`、`infrastructure/`、`http/` 四层布局，不创建空目录。
- 领域模型与 Repository trait 位于 `domain/`；用例编排位于 `service/`；SQLx 实现、事务片段与基础设施适配位于 `infrastructure/`；HTTP 协议内容位于 `http/`。
- 移除共享 `api/src/application/`，跨模块用例由拥有该用例的模块 `service/` 编排。
- 保持现有事务边界、行锁顺序、成功/失败审计、租户隔离与错误语义不变。

**Non-Goals:**

- 不引入新的架构框架、通用仓储抽象或动态依赖注入容器。
- 不改变 HTTP 路由、OpenAPI、错误码、响应信封、认证与授权行为。
- 不修改数据库 schema、迁移、约束或运行账号权限。
- 不为凑齐四层而创建空目录。

## Decisions

### 决策 1：模块按实际职责划分四层

- `domain/`：领域模型、值对象、校验、领域错误与 Repository trait 定义，不包含 Axum Handler 或 SQLx 查询实现。
- `service/`：用例编排、事务边界、行锁顺序与审计编排，通过 Repository trait 或 crate 内 `tx` 片段协作。
- `infrastructure/`：SQLx Repository 实现、已知约束映射、按需的事务片段 `tx.rs`，以及密码哈希、JWT 编解码、限流、Casbin 策略求值等基础设施适配。
- `http/`：DTO、Handler、Router、HTTP 错误响应映射、路由权限声明与安全后端适配，不包含业务 SQL。

`health/` 仅包含 `http/`；`permission/` 与 `audit/` 按需不创建 `http/`。每个模块的 `mod.rs` 仅声明子模块并导出必要的公开类型与服务。

### 决策 2：跨模块用例归位到拥有它的模块 `service/`

删除 `api/src/application/`：

- `AuthService` 位于 `auth/service/mod.rs`
- `CredentialUseCases` 位于 `credential/service/use_cases.rs`
- `MemberUseCases` 位于 `member/service/use_cases.rs`
- `RoleService` 位于 `role/service/mod.rs`

用例编排层继续负责开启事务、按固定顺序调用目标模块 crate 内的 Repository trait 或 `tx` 片段、在同一连接写入成功审计、失败时回滚并以独立事务写失败审计。业务模块 Service 不注入或调用其他模块 Service。

### 决策 3：Repository trait 与实现分离

各模块在 `domain/repository.rs` 定义 Repository trait，在 `infrastructure/repository.rs` 为 `PgConnection` 实现该 trait。SQL Row 映射与已知约束错误映射保留在基础设施层，不导出 SQL Row 或 SQLx 类型。按需保留的 `infrastructure/tx.rs` 继续只访问本模块拥有的表、接收已有连接且不自行提交事务。

### 决策 4：保持外部行为与数据库结构不变

本次不新增迁移，不改变表结构、约束、索引或运行账号权限。HTTP 路由、OpenAPI、错误码、响应信封、认证门禁与授权结果保持既有语义；仅同步模块目录、模块导出、文档与 OpenSpec 主规格。

## Risks / Trade-offs

- **测试数据库不可用**：当前环境无可用 Docker，无法执行真实 PostgreSQL 测试；已通过 `cargo check --all-targets` 编译全部测试目标，并用 `cargo clippy -D warnings` 与 `cargo fmt --check` 验证静态质量。
- **模块文件移动范围大**：使用文件移动保持逻辑不变，通过全量 `--all-targets` 编译检查捕获导出、可见性与引用遗漏。
- **公开导出路径变化**：`api/src/lib.rs` 继续导出原有公开服务与类型，外部调用方不受影响；crate 内路径统一改为四层路径。

## Migration Plan

1. 将各业务模块文件移动至 `domain/`、`service/`、`infrastructure/`、`http/` 对应位置并重写模块出口。
2. 移除 `api/src/application/`，将认证、凭据、成员、角色用例归位到各自模块 `service/`。
3. 将 Repository 定义统一为 `domain/repository.rs` 的 trait，SQLx 实现与转换逻辑放入 `infrastructure/repository.rs`。
4. 更新 `api/src/lib.rs`、`api/src/state.rs`、模块文档与验证记录。
5. 执行 `cargo fmt --all -- --check`、`SQLX_OFFLINE=true cargo check --workspace --all-targets`、`SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`。
6. 本次无数据库迁移，代码回退即恢复原目录结构。
