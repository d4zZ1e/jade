# Tasks

## 1. 依赖、Schema 与迁移

- [x] 1.1 在 workspace 依赖中加入仅用于密码验证器的 `argon2` 与 `secrecy`，更新 `Cargo.lock`；验证 `cargo check --workspace --locked` 通过，且 `crates/` 未新增 IAM 业务依赖或反向依赖 `api`。
- [x] 1.2 新增 `migrations/202612280003_user_credentials.up.sql` 与 `.down.sql`，创建 `users`、`user_credentials`、命名的 CHECK/唯一/外键约束，并保持 001/002 迁移原样；验证 up、status、down、再次 up 以及旧迁移校验和不变。
- [x] 1.3 在 `crates/database/tests/postgres.rs` 增加真实 PostgreSQL 迁移与约束测试，覆盖正 Snowflake 主键、规范化唯一键、credential type、重复凭据、外键拒绝和运行账号无 DDL；验证 `DATABASE_URL=... cargo test -p iam-database --test postgres` 通过。
- [x] 1.4 更新 `docs/database.md`，记录新表、约束、迁移顺序和删除数据的回滚前提；验证文档中的隔离数据库迁移与回滚命令可执行且不依赖生产凭证。

## 2. 用户领域、服务与持久化

- [x] 2.1 在用户模块领域层（扁平为 `api/src/user/domain.rs`，必要时为 `api/src/user/domain/`）实现 `UserStatus`、领域用户、`NewUser`、`UserChanges` 及 username/email 规范化、长度和状态校验；单元测试验证大小写/首尾空白规范化、非法输入拒绝、display_name 缺失/null/值三态且用户模型不含凭据字段。
- [x] 2.2 在用户模块应用与基础设施层（扁平为 `service.rs`/`repository.rs`，必要时为 `app/`/`infrastructure/`）实现参数化 CRUD、分页查询、白名单排序和命名约束映射，使用 `SnowflakeGenerator` 生成正 BIGINT；刷新 `.sqlx` 后，真实 PostgreSQL 集成测试验证列表稳定排序、username/email 冲突、404 和 `lock_existing` 同事务调用。
- [x] 2.3 将用户创建、更新和启停接入 `AuditService`：成功审计与业务 SQL 共享同一 `PgConnection`/事务，失败先回滚再独立记录失败审计，审计 payload 仅含白名单状态；PostgreSQL 测试注入成功审计失败与唯一冲突并验证用户回滚或保持原值及失败审计存在。
- [x] 2.4 编写 `docs/users.md`，说明全局用户字段、唯一性、启停、无硬删除、服务接口和审计边界；验证文档中的模型和事务约束与领域/服务测试一致且不包含凭据或真实敏感值。

## 3. 凭据领域、哈希与持久化

- [x] 3.1 在凭据模块领域层（扁平为 `api/src/credential/domain.rs`，必要时为 `domain/`）实现 `CredentialType`、凭据元数据、内部验证器记录和 12～128 字节密码校验，密码输入使用 `SecretString`；单元测试验证不裁剪/不规范化、credential type、元数据白名单、验证器和明文均不可被 serde 序列化或 Debug 泄露。
- [x] 3.2 在凭据模块应用与基础设施层（扁平为 `service.rs`/`repository.rs`，必要时为 `app/`/`infrastructure/`）实现 `get_password_metadata`、`set_password`、`revoke_password` 和内部 `verify_password`，使用 `spawn_blocking` 调用 Argon2id v19/PHC 随机盐并在事务外完成哈希；刷新 `.sqlx` 后，真实 PostgreSQL 测试验证哈希前缀与不同盐、正确/错误密码、轮换保留 id、撤销和缺失返回。
- [x] 3.3 通过 `UserService::lock_existing` 和 `UNIQUE(user_id, credential_type)` 串行化并发凭据设置，并在同一事务内完成凭据与成功审计；PostgreSQL 并发与故障测试验证重复 PUT 最终仅一行、审计失败回滚、回滚后失败审计独立持久化、成功响应与持久化状态一致。
- [x] 3.4 添加敏感哨兵测试，把唯一密码哨兵送入成功、非法、冲突和 Panic 路径并检查数据库、响应、错误、日志捕获与审计；验证任何输出都不含明文、credential_hash 或哨兵值，而审计仍保留可定位的非敏感元数据。
- [x] 3.5 编写 `docs/credentials.md`，记录独立表、Argon2id 验证器、轮换/撤销、并发和清理边界及非 HTTP 的内部校验接口；验证文档与真实 PostgreSQL/安全性测试一致且不含真实密码或哈希样例。

## 4. HTTP 接口、路由与客户端契约

- [x] 4.1 完成用户模块 HTTP 层（扁平为 `dto.rs`、`handler.rs`、`router.rs`、`error.rs`，必要时为 `http/`），实现创建/列表/详情/PATCH、201 `Location`、分页、400/404/409/422 的 `USER.*` Problem Details 和不可删除语义；路由契约测试使用测试安全后端验证响应白名单、PATCH 失败时状态不变、DELETE 为 405 且伪造身份无副作用。
- [x] 4.2 完成凭据模块 HTTP 层（扁平为 `dto.rs`、`handler.rs`、`router.rs`、`error.rs`，必要时为 `http/`），实现凭据 GET/PUT/DELETE、201/200/204/404 和 `CREDENTIAL.*` 错误；路由测试验证响应仅含元数据、密码字段只写、错误体不含秘密、撤销返回空 body 且缺失资源按契约拒绝。
- [x] 4.3 更新 `api/src/lib.rs`、`state.rs`、`router.rs`，在 `Services::new` 组装用户与凭据服务，增加 `build_router_with_security<B: SecurityBackend>` 供启动装配/测试使用，生产 `build_router` 固定组合 `DenyAll`；测试验证六条用户/凭据权限声明、未认证/缺权限/伪造 Header 为 401/403、Handler 不执行，且既有健康端点行为不变。
- [x] 4.4 更新 `api/openapi.yaml` 与 `api/tests/openapi.rs`，加入用户/凭据 paths、DTO、Problem、分页、`writeOnly` 密码字段及 `x-route-policy`；验证 `cargo test -p iam-api --test openapi` 和 `python3 -m openapi_spec_validator api/openapi.yaml` 通过。
- [x] 4.5 更新 `docs/architecture.md`、`docs/http-security.md`、`README.md` 和模块链接，记录模块化单体边界、各模块实际采用的扁平或 `domain/`/`app/`/`infrastructure/`/`http/` 布局及理由、平台权限、默认拒绝状态及接口用途；验证文档中的路由、权限和命令与实际 OpenAPI/测试一致。

## 5. 集成验收

- [x] 5.1 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` 与 `SQLX_OFFLINE=true cargo build --workspace --locked`，验证无格式、lint 或离线编译问题。
- [x] 5.2 启动隔离测试数据库并执行最新迁移后运行 `DATABASE_URL=... SQLX_OFFLINE=true cargo test --workspace --locked`、`cargo sqlx prepare --workspace --check` 与 OpenAPI 校验，验证全部门禁通过并停止清理测试数据库。
- [x] 5.3 检查依赖图与模块可见性，验证 `api` 之外的 crates 不含 IAM 用户/凭据业务、`http` 不依赖 `api`、repository/基础设施未跨模块公开、没有为形式创建的空层、可信主体不接受客户端 Header；更新 `docs/verification.md` 记录本次实际命令和结果。
