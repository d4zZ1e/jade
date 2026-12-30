# Design

## Context

此前各业务模块的 Service 同时承担读取、验证、写事务、跨模块校验、审计和外部编排。成员、凭据、角色与认证用例通过注入其他模块 Service 复用逻辑，导致：

- Service 之间形成多向依赖，新增跨模块能力时容易引入循环依赖。
- 跨模块写事务的开启、行锁顺序、成功审计和失败审计分散在多个 Service 中，事务边界不直观。
- 公共 Service 暴露 `&mut PgConnection` 事务方法后，数据库细节泄漏到跨模块接口，SQL 归属变得模糊。
- 授权读取依赖角色与目录 Service 的事务查询方法，把授权快照组装与业务写服务耦合在一起。

项目采用模块化单体，`crates/` 只承载基础设施；业务代码集中在 `api/src`，数据库为 PostgreSQL，使用 SQLx 与真实事务。约束是保持现有 HTTP 行为、错误语义与 schema 不变，不引入通用工作流引擎、UnitOfWork 框架或跨模块公开 repository。

## Goals / Non-Goals

**Goals:**

- 将跨聚合写用例集中到 `api/src/application/`，统一管理事务、锁顺序、成功审计与失败审计。
- 保持每个业务模块对自身表、SQL、领域类型和私有 `repository.rs` 的所有权。
- 消除模块 Service 之间的相互依赖，使依赖方向固定为 infrastructure/transport → application 或模块只读服务 → 模块内部实现。
- 将授权快照读取收敛为 `permission` 模块自己的只读查询模型，保持一致快照与 fail-closed 语义。

**Non-Goals:**

- 不将所有 SQL 集中到单一文件或代码生成层，不建设全局 SQL 注册表。
- 不新增通用事务框架、UnitOfWork、工作流引擎或动态依赖注入容器。
- 不改变 HTTP 路由、OpenAPI、错误码、响应信封、认证与授权行为。
- 不修改数据库 schema、迁移、运行账号权限或表约束。

## Decisions

### 决策 1：新增 application 层集中编排跨聚合写用例

在 `api/src/application/` 放置 `membership.rs`、`credential.rs`、`role.rs` 和 `authentication.rs`，分别导出 `MemberUseCases`、`CredentialUseCases`、`RoleService` 与 crate 内 `AuthService`。应用层负责：

1. 校验输入并组织业务调用顺序。
2. 开启与提交 SQLx 事务，决定显式回滚时机。
3. 按固定顺序调用多个模块的 `tx.rs` 片段获取行锁并执行本表读写。
4. 在同一事务连接写入成功审计。
5. 回滚后使用独立事务写入失败审计。

业务模块 Service 不再互相注入。跨模块能力需求通过 application 层组合各模块能力完成。

备选方案：

- **继续在 Service 间相互注入**：会造成依赖关系持续扩张并可能出现循环依赖，事务边界仍分散。
- **所有业务数据禁止跨模块读取，各模块复制 SQL**：能避免依赖，但会复制租户、用户、角色等一致性规则，难以维护。
- **全局 SQL 目录或类似 sqlc 的统一 SQL 管理**：与当前 Rust 模块内聚方式不匹配，且会把跨模块写入重新集中为共享 SQL 接口，仍需要事务与锁顺序编排。

### 决策 2：repository 保持模块私有，`tx.rs` 作为 crate 内事务边界

每个业务模块保留私有 `repository.rs`，由它封装本表 SQL 与行映射。新增 `pub(crate) mod tx`，仅向同 crate 的 application 层暴露本表事务片段与只读查询，例如 `lock_existing`、`insert`、`update`、`delete` 和必要的存在性查询。

`tx.rs` 的约束：

- 只访问本模块拥有的表与类型。
- 接收 `&mut PgConnection` 或等价连接引用，不自行开启、提交或回滚事务。
- 不调用其他模块 Service 或 `tx.rs`。
- 不导出 SQL Row 或 repository 类型。

这样 application 可以在一个事务中组合多个模块，同时数据库所有权仍留在各自模块内。

### 决策 3：模块 Service 收敛为只读与验证职责

将写入口迁移到 application 后：

- `MemberService` 保留平台/租户列表、单资源读取与 active 成员关系解析；成员新增、更新、restore 由 `MemberUseCases` 编排。
- `CredentialService` 保留凭据 metadata 查询、密码验证与登录验证；凭据设置、撤销和初始管理员凭据由 `CredentialUseCases` 编排。
- 原角色 Service 整体迁入 `application/role.rs`，对外仍导出 `RoleService`；其目录、租户、用户、成员校验改由模块 `tx.rs` 完成。
- `AuthService` 位于 `application/authentication.rs`，通过 `user::tx`、`member::tx` 与凭据验证入口完成登录和刷新编排。

避免为每个模块制造抽象 trait；`tx.rs` 采用普通函数与显式参数，减少泛型和动态分发成本。

### 决策 4：授权读取由 `permission` 模块自有查询模型承担

`AuthorizationService` 只持有 `PgPool`，在 `REPEATABLE READ READ ONLY` 事务中直接执行本模块维护的只读 SQL，分别读取：

- 目标权限及资源状态；
- 平台用户或租户成员的 active 角色 ID；
- 当前域 active 角色的权限授予。

查询结果在内存中装载到请求局部 `casbin::Enforcer`，随后提交只读事务并执行 `enforce`。任何数据库、目录、权限或角色状态异常均返回拒绝，保持 fail-closed。

该设计让授权读取不再依赖 `RoleService`、`CatalogService` 的事务接口，避免只读安全路径受业务写服务结构调整影响。

### 决策 5：统一事务、锁和审计语义

application 层是跨模块事务的唯一拥有者：

- 跨模块写用例开启单个 SQLx 事务，并在整个用例中复用同一连接。
- 行锁顺序在用例内显式确定，避免不同调用顺序造成死锁；模块 `tx.rs` 不隐藏额外事务。
- 业务写入与成功审计必须同事务提交；成功审计失败时回滚业务写入。
- 业务错误或审计失败导致回滚后，失败审计通过独立事务持久化，不依赖已回滚事务的连接。
- 事务内不执行长时间外部网络调用；密码哈希等 CPU 密集操作在事务开始前完成。

### 决策 6：保持外部行为与数据库结构不变

本次重构不新增迁移，不改变表结构、约束、索引或运行账号权限。HTTP 路由、OpenAPI、错误码、响应信封、认证门禁和授权结果保持既有语义。测试主要验证：

- application 层用例仍保持原有事务、锁、幂等、审计与隔离结果。
- 模块 `tx.rs` 在调用方事务内工作，失败时无部分提交。
- 授权服务在真实 PostgreSQL 中基于一致快照作出决定，加载失败默认拒绝。
- 模块 Service 不再依赖其他模块 Service，repository 保持私有。

## Risks / Trade-offs

- **application 层文件可能持续增长**：当前角色编排集中在 `application/role.rs`；后续可按 use-case 子模块拆分，但不改变 application 与模块 `tx.rs` 的边界。
- **模块 `tx.rs` 暴露面扩大**：只允许 crate 内可见，并通过只访问本表与不管理事务的约束控制；不得把 repository 直接公开。
- **application 需要理解跨模块顺序**：这是集中编排的固有成本，但换来了单一事务边界、可审查的锁顺序和明确的依赖方向。
- **授权查询与业务 SQL 分离后存在重复表名引用**：授权模型只读取 active 快照且语义独立，重复的少量只读 SQL比让安全路径依赖业务写 Service 更可控。
- **公开 Rust API 发生变化**：`MemberUseCases`、`CredentialUseCases` 与 `AuthorizationService::new` 的签名变化会影响 crate 外部调用方；HTTP 与 CLI 已同步适配，项目内无未迁移调用。

## Migration Plan

1. 新增 `api/src/application/` 与各模块 `tx.rs`，先迁移成员与凭据写用例，再迁移角色与认证编排。
2. 将 `AuthorizationService` 改为自有只读查询模型并移除其对角色/目录 Service 的依赖。
3. 更新 `state.rs`、CLI 装配、测试 fixture 与公开导出；删除旧 `auth/service.rs`、`role/service.rs` 及公共 Service 的跨模块事务方法。
4. 运行格式化、Clippy、完整工作区测试与 SQLx 离线元数据校验，清理重构后不再使用的查询元数据。
5. 无数据库迁移，因此无需数据回滚步骤；如需回退代码，按普通应用版本回滚即可。

## Open Questions

无。当前边界、事务语义与验证方式已由实现和测试确认。
