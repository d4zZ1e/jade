# Tasks

## 1. 模块 SQL 归属与事务边界

- [x] 1.1 为 `user`、`tenant`、`member`、`credential`、`role`、`resource` 模块新增 crate 内 `tx.rs`，仅暴露本表事务片段与必要只读查询，验证：`cargo check --workspace --all-targets --offline` 通过
- [x] 1.2 保持各模块 `repository.rs` 私有，不导出 SQL Row 或 repository，验证：模块入口仅导出类型、错误、只读 Service 与 `pub(crate) mod tx`
- [x] 1.3 从 `UserService`、`TenantService`、`CatalogService` 等公共 Service 移除跨模块 `_in_tx`/`lock_existing` 事务方法，验证：跨模块事务调用仅出现在 `api/src/application/`
- [x] 1.4 模块 `tx.rs` 只访问自身业务表且不自行提交事务，验证：成员、凭据、角色与认证集成测试覆盖单事务提交与失败回滚

## 2. application 编排层

- [x] 2.1 新增 `api/src/application/membership.rs` 的 `MemberUseCases`，编排成员新增、更新、restore 与审计，验证：成员与隔离测试通过
- [x] 2.2 新增 `api/src/application/credential.rs` 的 `CredentialUseCases`，编排凭据设置、撤销与初始管理员凭据，验证：凭据、初始化与 CLI seed 测试通过
- [x] 2.3 将角色写用例迁入 `api/src/application/role.rs`，通过 `role::tx`、`resource::tx`、`tenant::tx`、`user::tx`、`member::tx` 完成跨模块校验与写入，验证：角色与授权 HTTP 测试通过
- [x] 2.4 将认证编排迁入 `api/src/application/authentication.rs`，通过 `user::tx` 与 `member::tx` 完成登录、刷新与成员作用域校验，验证：认证与认证安全测试通过
- [x] 2.5 统一跨模块事务、行锁顺序、成功审计与回滚后的独立失败审计，验证：审计故障、并发竞争与隔离测试通过

## 3. 授权只读查询模型

- [x] 3.1 将 `AuthorizationService` 收敛为仅持有 `PgPool`，不再依赖 `RoleService` 或 `CatalogService`，验证：`AuthorizationService::new(pool)` 装配与测试通过
- [x] 3.2 在 `permission` 模块内部维护 active 权限、有效角色分配与域内授权关系的只读 SQL，验证：真实 PostgreSQL 授权测试覆盖目录停用、角色禁用与跨域隔离
- [x] 3.3 在 `REPEATABLE READ READ ONLY` 事务中读取一致快照，并在查询、解析或加载失败时保持 fail-closed，验证：权限服务与生产授权测试通过

## 4. 装配与测试适配

- [x] 4.1 调整 `api/src/state.rs`、`crates/cli/src/main.rs` 与公开导出以装配新的 application 用例和只读 Service，验证：CLI 进程与 seed 测试通过
- [x] 4.2 恢复并适配 application 层测试及 `auth`、`member`、`credential`、`role` 相关测试 fixture，验证：单元测试与集成测试覆盖原行为
- [x] 4.3 更新隔离测试断言以匹配合并后的租户/成员授权快照 SQL，验证：`isolation` 测试全部通过

## 5. 文档与离线元数据

- [x] 5.1 更新 `docs/architecture.md`、`docs/authorization.md`、`docs/http-security.md`、`docs/credentials.md`、`docs/members.md`、`docs/tenants.md`、`docs/users.md`，验证：文档描述与当前依赖方向和事务边界一致
- [x] 5.2 重新生成 SQLx 工作区查询元数据并移除重构后不再使用的旧查询，验证：`cargo sqlx prepare --workspace --check` 通过且无过期告警

## 6. 完整验证

- [x] 6.1 运行 `cargo fmt --all -- --check`，验证：无格式差异
- [x] 6.2 运行 `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`，验证：无告警
- [x] 6.3 在隔离 PostgreSQL 测试库运行 `cargo test --workspace --offline --no-fail-fast -- --test-threads=1`，验证：全部 243 个测试通过、0 失败
- [x] 6.4 运行 `cargo sqlx prepare --workspace --check -- --offline`，验证：SQLx 查询元数据与当前代码一致
- [x] 6.5 停止并清理隔离测试数据库，验证：无遗留测试容器
