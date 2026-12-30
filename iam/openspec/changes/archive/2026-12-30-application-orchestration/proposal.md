# Proposal

## Why

当前跨模块写用例分散在各个业务 Service 中，Service 需要注入并调用其他模块的 Service 才能完成校验、行锁和写入。随着用户、租户、成员、凭据、角色与授权协作增加，这种依赖容易形成循环依赖，也使事务边界、行锁顺序、成功审计与失败审计的归属不够集中。需要将跨聚合事务编排收敛到明确的 application 层，同时保持每个模块对自身业务表和 SQL 的所有权。

## What Changes

- 新增 `api/src/application/` 应用编排层，集中承载成员、凭据、角色与认证等跨模块用例，统一开启事务、确定行锁顺序、组合模块操作并写入成功审计。
- 每个业务模块继续拥有自己的领域类型、DTO、错误、Handler、路由与私有 `repository.rs`；新增 crate 内 `tx.rs`，仅向 application 暴露本表事务片段与只读查询，不公开 SQL Row 或 repository。
- 将写入口从模块 Service 拆分到 application：`MemberService` 负责成员读取与上下文解析，`MemberUseCases` 负责成员新增、状态更新与恢复；`CredentialService` 负责凭据只读与验证，`CredentialUseCases` 负责设置、撤销与初始凭据；角色写用例保留 `RoleService` 名称但迁入 application。
- 模块 Service 不再注入或调用其他模块 Service；跨模块只读查询由使用数据的模块通过显式 SQL 或模块只读接口完成，跨模块写入只经 application 调用各模块 `tx.rs`。
- `AuthorizationService` 独立持有授权快照查询模型，在 `REPEATABLE READ READ ONLY` 事务中直接读取 active 权限、有效角色分配与授权关系，不再依赖角色或目录 Service 的事务查询方法。
- 保持现有 HTTP 契约、错误语义、数据库 schema 与迁移不变；同步调整构造函数、导出路径、测试 fixture、架构文档和 SQLx 离线元数据。

## Capabilities

### New Capabilities

### Modified Capabilities

- `workspace-architecture`: 明确模块 SQL 归属、私有 repository、crate 内 `tx.rs` 边界，以及 application 层对跨模块写用例与依赖方向的要求。
- `database-isolation`: 明确跨聚合事务由 application 统一管理，模块 `tx.rs` 在同一连接上组合执行，失败回滚与失败审计使用独立事务。

## Impact

- Rust 代码：新增 `api/src/application/`，新增各模块 `tx.rs`；调整 `api/src/auth/`、`credential/`、`member/`、`permission/`、`resource/`、`role/`、`tenant/`、`user/` 的 Service 与事务入口；同步更新 `api/src/state.rs`、`crates/cli/src/main.rs` 与测试。
- Rust 公开接口：新增 `MemberUseCases`、`CredentialUseCases`，`RoleService` 的导出来源迁至 application；`CredentialService` 与 `MemberService` 收敛为只读/验证职责；`AuthorizationService::new` 仅接收 `PgPool`。
- 数据库与 API：不新增或修改迁移，不改变 HTTP 路由、OpenAPI、错误码、响应信封或租户隔离行为。
- 文档与离线元数据：更新架构、授权、凭据、成员、租户、用户与 HTTP 安全文档；移除重构后失效的 SQLx 查询元数据。
