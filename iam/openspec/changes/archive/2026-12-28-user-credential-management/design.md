# Design

## Context

动机与范围见 `proposal.md`，行为契约见四份 delta specs。当前仓库已经提供 `SnowflakeId`/`SnowflakeGenerator`、统一数据库池与迁移、默认拒绝的 `PolicyRouter`、可信 `RequestContext`、通用 DTO/分页/Problem Details 和事务内审计接口；`api/src/user` 与 `api/src/auth` 只有模块占位，`api/src/credential` 尚不存在。Phase 01 的生产迁移仅含审计和迁移元数据，运行安全后端仍为 `DenyAll`。

实现必须保留既有依赖方向：`api` 持有全部 IAM 业务规则；`crates/core` 提供 `SnowflakeId` 与框架无关的类型；`crates/http` 只提供通用提取器、分页、响应和中间件机制；`crates/database` 不感知用户或凭据表。可信主体和租户上下文只能由 `api` 的认证装配边界从已验证据中构造，普通 Handler、DTO 和客户端 Header 不能创建它们。

## Goals / Non-Goals

**Goals:**

- 在 `api/src/user` 与 `api/src/credential` 内建立职责清晰、按需分层且可独立测试的模块。
- 将用户资料与密码验证器分表持久化，以数据库约束保证正 Snowflake ID、唯一性、归属和外键安全。
- 通过公开服务接口协作，任意成功业务写入与审计共享同一 SQLx 事务连接。
- 不改变现有健康端点、认证中间件和默认拒绝策略；认证尚未实现时，新平台路由不可在生产被绕过。

**Non-Goals:**

- 不实现登录、Token/Session、MFA、Passkey、密码找回或任何自助认证流程。
- 不实现租户成员、角色、权限或跨租户用户关联；用户当前是全局身份。
- 不把用户、密码策略、数据库表名或错误码放入 `crates/`，也不新增独立业务 Cargo crate。

## Decisions

### 1. 模块化单体与分层边界

采用模块化单体：`api/src/user` 与 `api/src/credential` 是两个独立垂直业务模块，各自拥有用例、领域规则、持久化和 HTTP 入口，不拆成独立业务 Cargo crate。模块较小、职责集中时使用扁平文件；当用例、适配器或类型增长到一个文件不再清晰时，才在**该模块内部**升级为 `domain/`、`app/`、`infrastructure/`、`http/` 子目录。不得为了形式创建空文件、空层或额外 trait。

扁平文件与分层目录表达相同边界，只按实际规模选用一种，不并行维护两套结构：

- `mod.rs`：最小导出面；导出服务与必要的领域/错误类型，不导出 repository 或其他基础设施实现。
- `domain.rs` 或 `domain/`：领域值、状态、输入约束和与 Axum/SQLx 无关的规则。
- `service.rs` 或 `app/`：用例编排、权限后的输入转换、事务边界、审计与跨模块服务调用，不写 SQL。
- `repository.rs` 或 `infrastructure/`：参数化 SQL、查询行转换、精确约束映射以及私有的密码哈希适配，类型保持模块私有。
- `dto.rs`、`handler.rs`、`router.rs`、`error.rs`，或合并组织到 `http/`：分别负责 DTO/校验、已验证上下文到服务调用的 Handler、显式策略路由和稳定 Problem Details；不得直接序列化 SQL Row 或领域凭据记录。

当前规划不预先强制目录化；实施时若用户或凭据模块保持简单，可继续采用扁平文件，若分层能明显降低复杂度，则按上述职责迁移整个模块并同步更新模块导出与测试。无论采用哪种布局，依赖方向保持 `http → app/service → domain`，基础设施只实现模块内部持久化与密码哈希，由应用服务在事务中编排。

用户模块拥有 `users` 表及其 CRUD；凭据模块拥有 `user_credentials` 表及其管理。`CredentialService` 只依赖公开的 `UserService` 接口验证并锁定用户，不直接访问用户表或其他模块 repository。两个模块均不依赖 HTTP DTO 访问对方数据，也不暴露仓储类型。`api/src/router.rs` 在唯一的 `PolicyRouter` 上组合模块路由后交给既有 `iam_http::protect`。

现有 `iam_http::Problem`、`Success`、`PatchField`、`PageRequest`、`ApiJson`/`ApiPath`/`ApiQuery`、`policy_route` 与 `PolicyRouter` 已满足本需求，不把 IAM 错误码或类型加入 `crates/http`。`AppState`/`Services` 持有可克隆的服务依赖，不保存请求身份或跨请求可变业务状态。`Services::new(pool, ids)` 保持现有调用方式，并组装 `UserService` 与 `CredentialService`。

### 2. 领域类型与 DTO

优先使用标准类型，不为 `Username`、`Email` 或 `CredentialHash` 建立无行为的 newtype：

- `SnowflakeId` 复用 `iam_core`；`UserStatus`（`Active`/`Disabled`）和 `CredentialType`（当前只有 `Password`，wire/SQL 值为 `password`）是具有有限合法值、需要类型约束的枚举。
- 领域 `User` 保存 id、规范化 username/email、可选 display_name、status 和 UTC 时间；只出现在凭据模块内部的记录可包含 PHC `credential_hash`。
- 服务输入使用 `NewUser` 与 `UserChanges`。`UserChanges` 对 display_name 使用 `Option<Option<String>>` 表达“字段缺失/显式清空/新值”，不引入仅包装标准类型的自定义新旧类型；DTO 使用现有 `PatchField<T>` 并在 Handler 转换。
- 密码输入使用 `secrecy::SecretString`，它具有零化与安全 Debug 语义，解决普通 `String` 易被打印的问题；哈希输出使用普通 `String`，但任何 Response DTO 或审计都不包含它。其他字段仍使用 `String`、`Option`、`Vec` 等标准类型。
- 不新增 repository trait 只为抽象而抽象；模块私有 repository 函数直接接收 `&mut PgConnection` 或 `&PgPool`。只有需要与现有审计接口对接时才使用已有 `AuditService`。

### 3. 数据模型与迁移

新增一对可逆迁移 `migrations/202612280003_user_credentials.up.sql` 与 `.down.sql`，不修改已发布迁移：

- `users`：`id BIGINT PRIMARY KEY CHECK (id > 0)`、规范化为小写并去首尾空白的 `username` 与 `email`、可为空 `display_name`、`status`（`active`/`disabled`）、`created_at`/`updated_at TIMESTAMPTZ`。命名唯一约束覆盖 username 和 email，CHECK 覆盖长度、格式、status 与正 ID。
- `user_credentials`：`id BIGINT PRIMARY KEY CHECK (id > 0)`、`user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE RESTRICT`、`credential_type` CHECK 为 `password`、非空 `credential_hash` CHECK 为 `$argon2id$` 开头、UTC 时间戳，以及 `UNIQUE(user_id, credential_type)`。
- 不在这两张全局表增加 tenant_id；所有查询只在平台授权路由使用。应用在 UPDATE 中显式维护 `updated_at`，不引入额外通用触发器。运行账号沿用现有 `ALTER DEFAULT PRIVILEGES` 的最小 DML 授权，不取得 DDL 权限。
- 迁移按版本顺序升级，新服务启动仍由只读 `verify_schema` 检查全部迁移已应用；`serve` 不执行 DDL。`down` 先删凭据再删用户，只用于停机、备份和恢复方案就绪后的显式回滚。

固定查询使用 SQLx 宏并把新 schema 对应的 `.sqlx` 元数据纳入提交；动态列表查询使用 `QueryBuilder` 绑定参数，排序列来自静态映射。用户列表的 count 与 page 查询使用同一连接/事务，排序始终以 id 作最终稳定键。

### 4. 公开服务接口与事务边界

服务返回领域结果或模块错误，不返回 SQL Row 或 HTTP Response。Handler 先由政策中间件保证平台认证与权限，再把已验证的 request ID、平台 actor user ID 与 DTO 转成服务参数；服务不读取客户端 Header。

`UserService` 提供以下公开应用接口（异步方法省略显式 `async fn` 语法细节）：

- `create(NewUser, actor) -> Result<User, UserError>`
- `list(UserFilter, PageRequest) -> Result<(Vec<User>, Pagination), UserError>`
- `get(SnowflakeId) -> Result<User, UserError>`
- `update(SnowflakeId, UserChanges, actor) -> Result<User, UserError>`
- `lock_existing(&mut PgConnection, SnowflakeId) -> Result<User, UserError>`：在调用方事务中验证并锁定用户，供凭据服务复用；它是跨模块的公开服务接口，不暴露用户 repository。

`CredentialService` 持有 `PgPool`、`SnowflakeGenerator`、`AuditService` 和克隆的 `UserService`，提供：

- `get_password_metadata(user_id) -> Result<CredentialMetadata, CredentialError>`
- `set_password(user_id, SecretString, actor) -> Result<(CredentialMetadata, bool), CredentialError>`，第二个值表示新建/轮换；轮换保留 credential id。
- `revoke_password(user_id, actor) -> Result<(), CredentialError>`
- `verify_password(user_id, SecretString) -> Result<Option<bool>, CredentialError>`，仅供未来认证模块调用，不注册 HTTP 路由；`None` 表示无凭据。

写事务流程：先在事务外完成输入校验，再在 `spawn_blocking` 中执行 Argon2id 哈希，随后 `begin`；在同一 `PgConnection` 上调用用户锁、本模块 repository 和 `AuditService::record_success`，最后 commit。任何一步失败都 rollback，成功审计失败也会使业务回滚；失败审计在 rollback 后通过 `record_failure` 独立尝试持久化。这样既不把昂贵 CPU/内存计算放进 Tokio worker 或数据库事务，又保持凭据与审计原子性。

凭据 upsert 通过 `UserService::lock_existing(&mut *tx, user_id)` 锁定用户行串行化同一用户的并发设置，`UNIQUE(user_id, credential_type)` 作为数据库最终防线。读取已存在记录时若存在则更新并保留 id，否则生成新 Snowflake id 插入；删除凭据同样在事务内完成并审计。

### 5. 密码验证器与敏感数据

使用 RustCrypto `argon2` 的 Argon2id v19 实现与默认安全参数（具体库 API 在实施时以锁定版本验证），每次设置或轮换均通过库提供的 OS 随机源生成独立盐并输出 PHC 字符串；校验只使用库的 `PasswordVerifier`，不自行拼装哈希。仅新增 `argon2` 与 `secrecy` 两个必要依赖，不在项目内实现密码算法、随机数生成或加密。

密码 DTO 在序列化和 Debug 上保持脱敏，Handler 不记录请求体；错误枚举和 tracing span 明确跳过密码字段。哈希与验证均在 `tokio::task::spawn_blocking` 中调用，原始 `SecretString` 移动进阻塞任务并在离开作用域时清零。密码长度按原始 UTF-8 字节检查为 12–128，不 trim、不规范化；非法长度在哈希与数据库前返回 `CREDENTIAL.VALIDATION_FAILED` 的 422 字段错误。用户 email/display_name 不进入审计，凭据哈希也不进入审计或任何 DTO。

### 6. 路由、主体与错误映射

`build_router` 继续作为生产入口，在 `api` 内以 `iam_core::DenyAll` 构造安全服务；新增仅在启动装配/测试使用的 `build_router_with_security<B: SecurityBackend>`，由 `api` 将同一 `Arc<Security<B>>` 传给用户和凭据模块的 `policy_route` 注册函数。在生产认证能力实现前，新路由一律 401/403，且测试不能通过伪造 Header 绕过。可信 `Principal`/`TenantContext` 不由 Handler、DTO 或新客户端 Header 构造；本变更不新增租户上下文制造路径。

路由和权限如下：

- `POST /api/v1/users`、`PATCH /api/v1/users/{user_id}`：`Platform` + `platform.users.write`
- `GET /api/v1/users`、`GET /api/v1/users/{user_id}`：`Platform` + `platform.users.read`
- `GET /api/v1/users/{user_id}/credentials/password`：`Platform` + `platform.credentials.read`
- `PUT`/`DELETE` 同一凭据路径：`Platform` + `platform.credentials.write`

不存在 `DELETE /users/{user_id}` 路由。Handler 只从中间件写入的已验证 `RequestContext` 和平台主体读取 actor/request ID；普通 DTO/Query/Header 不能覆盖。成功响应复用 `iam_http::Success`/列表分页结构；创建返回 201 与 `Location`，撤销返回 204 空 body。

模块错误层（扁平布局为 `error.rs`，分层布局为 `http/error.rs`）负责 `USER.NOT_FOUND`、`USER.USERNAME_CONFLICT`、`USER.EMAIL_CONFLICT`、`USER.VALIDATION_FAILED`、`CREDENTIAL.NOT_FOUND`、`CREDENTIAL.VALIDATION_FAILED` 等稳定 code 到状态码、`FieldError` 和 `application/problem+json` 的映射。Handler 产生的模块错误由现有 `normalize_errors` 中间件补齐可信 request_id；未知数据库错误只映射为通用 500，不泄露 SQL、约束名、密码或堆栈。repository/infrastructure 使用 `map_known_constraints` 精确匹配命名约束，不用客户端可控错误文本判断。

### 7. OpenAPI、文档与测试

更新 `api/openapi.yaml` 为五组用户/凭据路径和请求/响应/错误 schema，所有 ID 保持字符串，密码请求字段为 `writeOnly`，`x-route-policy` 与权限必须和实际路由一致；更新 `api/tests/openapi.rs` 同时核对新增 routes、方法和策略。用户/凭据行为测试分为：

- 领域/DTO 单元测试：规范化、长度/状态/credential type、PATCH 三态、白名单序列化和 Debug 脱敏。
- 路由契约测试：测试安全后端注入已验证平台主体，验证 201/200/204/400/404/409/422、Location、Problem Details、分页稳定排序、权限/缺失身份与无副作用。
- 真实 PostgreSQL `#[sqlx::test]`：表约束、外键/唯一/CHECK、事务回滚、成功审计同事务、失败审计独立事务、并发凭据设置、BIGINT ID 往返和无凭据列泄漏。
- 与应用既有日志/安全测试一致的唯一哨兵扫描：密码不进入 stdout、Panic、错误、审计或响应。
- 迁移测试：空库 up、重复 up/status、down/up、旧迁移校验和不变；更新 `.sqlx` 后执行离线构建和 `cargo sqlx prepare --workspace --check`。

## Risks / Trade-offs

- [生产管理端点暂时不可用] → 默认 `DenyAll` 是安全前提；明确写入文档并以测试证明未认证时无副作用，认证能力完成后再启用。
- [Argon2id 是 CPU/内存密集操作，可能耗尽 Tokio worker 或池] → 在 `spawn_blocking` 中执行、在开启事务前哈希、输入限制为 128 字节，并依赖平台认证/限流控制入口；后续调参必须保留旧 PHC 验证兼容。
- [并发凭据设置可能产生重复或部分提交] → 用户行锁串行化同用户写入，`(user_id, credential_type)` 唯一约束兜底，业务与审计同一事务并覆盖并发/故障测试。
- [内存中明文可能残留或进入日志] → 使用 `SecretString`/清零与脱敏 Debug，禁止在事务、span、错误和审计中传递明文，使用哨兵测试验证输出面。
- [小写 email 规范化改变显示值且 ASCII username 限制较严格] → 统一以规范化值作为唯一键并写入 OpenAPI/领域测试，未来扩大字符集需单独迁移，不在运行时引入不可预测的大小写规则。
- [不提供硬删除可保证引用与审计完整] → 用 disabled 状态停用用户；如未来需要匿名化或合规删除，另立变更处理依赖与审计保留策略。
- [离线 SQLx 元数据可能与迁移/schema 漂移] → 在迁移后生成并提交 `.sqlx`，把 `SQLX_OFFLINE=true` 构建和 `cargo sqlx prepare --workspace --check` 纳入验收。

## Migration Plan

1. 新增 `202612280003_user_credentials.up.sql`/`.down.sql`，在隔离数据库执行 up、status、down/up 与约束验证；确认旧迁移文件校验和不变。
2. 更新 Rust 模块、OpenAPI、查询和 `.sqlx` 元数据，执行格式、clippy、离线构建及真实 PostgreSQL 全套测试。
3. 部署时先停止服务并用迁移账号执行 `migrate up`，再启动新镜像；`serve` 的只读 schema 检查失败则阻断启动。新平台路由在认证实现前仍由 `DenyAll` 拒绝，不暴露给外部流量。
4. 回滚仅在停止服务、准备数据库备份和恢复方案后进行 `migrate down --steps 1 --confirm-production --recovery-plan ...`；该回滚会删除用户和凭据表，不作为常规降级手段。
