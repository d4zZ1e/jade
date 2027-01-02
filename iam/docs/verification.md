# Phase 01 验收记录

日期：2026-12-28。环境：macOS arm64、Rust/Cargo 1.100.0，Docker Linux arm64、PostgreSQL 17。Rust 依赖以 Cargo.lock 为准，SQLx/sqlx-cli 0.9.1，OpenAPI 校验器 0.9.0。前面的基础建设验收与首次库替换属于历史记录；当前实现的结果以文末“单实例简化复验”为准。生产环境部署和 P1 托管 CI/CD 不在本次范围。

## 命令门禁

`make check` 已通过，包含：

- cargo fmt --all --check
- cargo clippy --workspace --all-targets --all-features -- -D warnings
- SQLX_OFFLINE=true cargo test --workspace（真实 PostgreSQL，包括子进程、事务及编译失败测试）
- SQLX_OFFLINE=true cargo build --workspace --locked
- cargo sqlx prepare --workspace --check（当前迁移生成的独立 prepare 数据库）
- python3 -m openapi_spec_validator api/openapi.yaml

开发工具准备：`cargo install sqlx-cli --version 0.9.1 --no-default-features --features postgres,rustls --locked`；在独立 Python 虚拟环境安装 requirements-dev.txt。完整门禁需要专用测试 DATABASE_URL，不需要生产凭证。缺 DATABASE_URL 的数据库测试已验证明确失败，未当作 skip 或成功。

## P0 Checklist 与证据

| 验收项 | 证据 |
|---|---|
| Workspace、唯一二进制及依赖边界 | Cargo metadata/tree、locked build；crates 六成员与 iam-api，core 无业务依赖，http 不依赖 api/database |
| 单业务 crate、模块私有与仓储边界 | api/src 模块入口；audit/domain 的 AuditWriter 不含 SQLx 类型，repository 实现该接口；docs/architecture.md |
| Figment 优先级、嵌套环境变量、启动校验 | crates/config 单元测试、crates/cli/tests/process.rs 离线检查及 help |
| Snowflake 并发、跨 worker、时钟异常、重启与精度 | crates/core/src/id.rs 单元测试；crates/database/tests/postgres.rs 的 BIGINT、互斥、接管、持久化失败、预留到期及未来高水位有界失败 |
| Docker 非 root、迁移门禁、SIGTERM | 多阶段 release 离线构建通过；容器 UID/GID 10001；exec ENTRYPOINT；25s grace；失败迁移退出 1 且 API 未启动 |
| PostgreSQL 开发环境与持久卷 | iam-phase01-verify 从空卷启动；重建 postgres/api 容器后 1024 个 worker 状态保留且 ready |
| 健康检查和优雅关闭 | api/tests/health.rs；cli/tests/lifecycle.rs 终止真实 worker 连接后 live=200/ready=503；cli/tests/drain.rs 验证短请求完成与长请求限时退出 |
| 迁移、锁、失败检测、Seed 与恢复 | up/status/up/down/up、并发锁、dirty/校验和/失败 SQL；不可逆和非法步数拒绝；生产 down 确认；Seed 重复 no-op 且不创建业务账号；scripts/verify-restore.sh |
| SQLx 离线元数据 | .sqlx 查询描述；新建 iam_phase01_prepare 应用当前迁移后 prepare --check；Docker 构建 SQLX_OFFLINE=true 且不连接数据库 |
| 事务提交、回滚、错误与 HTTP 取消 | api/tests/audit.rs、api/tests/isolation.rs；真实 HTTP timeout 丢弃未提交事务，第二连接验证无副作用 |
| 租户缺失及全操作隔离 | core 验证边界测试；api/tests/isolation.rs 跨租户读/更新/删除/关联/批量/统计与稳定排序；复合外键/唯一约束由真实 PostgreSQL 拒绝非法写入 |
| 最小权限、敏感配置 | 独立迁移/运行账号；运行角色 CREATE/ALTER/DROP、删除/降低 worker 状态均拒绝；TLS VerifyFull 覆盖 URL 降级参数；.env 被 Git/Docker 排除 |
| Request ID、CORS、限流、超时、Body Limit、Panic | crates/http/tests/contracts.rs 覆盖正常/404/405/Panic/超时/固定和流式 body、预检、429、响应头与体 ID 一致 |
| 未声明策略及未实现鉴权默认拒绝 | PolicyRouter/PolicyMethodRouter 私有字段，普通 MethodRouter 无法注册（compile-fail）；四类受保护路由 DenyAll，Handler 不执行 |
| 客户端不能伪造主体与租户 | 私有 TenantContext/Principal，构造/反序列化 compile-fail；伪造 Bearer、非成员租户、平台/租户混用拒绝；跨请求上下文隔离 |
| JSON 日志、脱敏、审计持久化 | observability JSON 白名单及 Panic 哨兵测试；CLI 真实请求日志不含 URL Token；audit 事务/失败持久化/白名单前后数据 |
| 成功、错误、rejection、404/405 统一 | HTTP 契约测试覆盖 200/201/202/204、Problem Details、400/401/403/404/405/413/415/422/429/500/503/504 机制及必要 Header |
| 分页、排序、PATCH、DTO | HTTP 分页/三态单元测试，数据库 tie 排序/count 条件一致测试，api/tests/dto.rs 的 ID/UTC/枚举及凭证白名单 |
| OpenAPI 与实际路由 | api/tests/openapi.rs 比对 paths、方法、安全声明；OpenAPI 3.1 规范校验通过，生产无公开 Swagger UI |
| 格式、lint、单元及集成测试 | make check 全量通过，Rust unsafe_code=forbid |

## 原编号追踪

源需求全部 84 个 P0 保持原编号及优先级：INIT-001～015、DB-001～013、MIG-001～011、MW-001～016、LOG-001～012、API-001～017。具体规格/任务组映射见变更 design.md 第 9 节；任务进度见 tasks.md，不将 P1～P3 或 IAM CRUD 记为本阶段完成。

## 容器与恢复

固定基础镜像：

- rust:1.100-bookworm@sha256:49b7b30d7c9511319995d1d5f6ad7a1859588064d6d8cb67dac487c548d71d86
- debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
- postgres:17-alpine@sha256:f9cf3e1f0066f0eb0c48707d864f0ac5941e9ff454a072077d97a4d278d07d73

Compose 项目 iam-phase01-verify 使用本次新建的隔离卷；iam-phase01-failure-verify 使用另一新卷验证失败门禁，不触碰现有用户数据库或生产卷。备份恢复保留 owner/grant、迁移记录及 worker 高水位，恢复后再执行同镜像 migrate up 成功；恢复副本不启动发号器。

健康探针是用户明确确认的唯一 Request ID 例外：不发号、不走依赖型限流/认证，仍有安全 Header、Recovery 和短超时。其他请求无法安全生成 ID 时关闭响应流，不降级为伪造标识。

本阶段不部署生产 HTTPS 代理或真实生产数据库；生产需按配置和恢复文档提供可信代理网段、数据库证书验证、独立凭证与唯一 worker。开发 Compose 使用内部数据库网络，数据库不发布宿主端口。

最终全量门禁包含 54 个通过的 Rust 测试（含编译失败 doctest）。最终本地镜像 ID：sha256:2c3dd479c27731cd45918252182245db521799ab45f01d38cc5412b6990e0454。原需求快照文件当前未保留在工作树，编号追踪以用户提供的需求和 OpenSpec 实施契约为基线；未重建已移除的文件。

收尾：临时 Compose 验证项目及专用 PostgreSQL 测试容器/测试卷已清理；保留本地镜像与被 Git 排除的 .env，便于按 README 启动开发环境。未操作其他容器或生产数据。

## Snowflake 库替换复验（2026-12-28）

按用户要求改用 flakemint 0.1.0，删除本地 last_ms、sequence、位拼装及回拨算法；保留字符串 ID 适配、worker advisory lock 和已提交时间预留保护。库配置为 2026-01-01 UTC epoch、41/10/12 位、ClockDriftStrategy::Error，使用非等待 try_next_id。生成后的时间戳仍通过库解码验证预留区间，防止调用中跨越到期边界；无随机或 IP 推导降级。

本次实际通过 cargo fmt --all --check、cargo clippy --workspace --all-targets --all-features --locked -- -D warnings、SQLX_OFFLINE=true cargo test --workspace --locked（55 个测试，含真实 PostgreSQL 及 compile-fail doctest）和 SQLX_OFFLINE=true cargo build --workspace --locked。确定性时钟测试覆盖库的回拨/耗尽、跨 worker 并发、epoch 前时间、溢出、重启区间隔离及生成中跨过预留上限。PostgreSQL 测试覆盖互斥、接管、续租提交失败、过期拒绝及 BIGINT 往返。临时数据库容器与卷已清理。

以上容器镜像 ID 和 Compose 演练记录属于替换前的基础建设验收；本次未重建 Docker 镜像，部署新实现须重新构建。

## 单实例简化复验（2026-12-28，当前实现）

按用户最新部署范围删除 WorkerGuard、worker 专用连接、数据库锁、预留区间和续租任务；没有增加其他持久化协调机制。发号器直接使用显式 worker 配置初始化，进程内时钟错误停用发号器并使 ready 失败。部署负责单实例、worker 唯一与安全重启时钟，不再保证跨重启回拨自动保护；同 worker 同毫秒重建可能重复，确定性测试明确验证该限制，见 docs/snowflake.md。

保留 foundation 迁移原文，增加 202612280002 清理 worker 表和保护函数；测试验证旧 schema 的清理、down 恢复结构及再次 up。serve 增加只读 SQLx 版本检查，未迁移数据库不会创建迁移表或开始监听。真实进程测试切断测试数据库连接后 live=200、ready=503，数据库断开不影响本地发号。database 运行时依赖仅 SQLx 与 thiserror；core 仅作为数据库测试依赖。

实际通过：cargo fmt --all --check、cargo clippy --workspace --all-targets --all-features --locked -- -D warnings、SQLX_OFFLINE=true cargo test --workspace（53 个 Rust 测试，含真实 PostgreSQL 及 compile-fail doctest）、SQLX_OFFLINE=true cargo build --workspace --locked、最新迁移后 cargo sqlx prepare --workspace --check，以及 openspec validate phase-01-iam-foundation --strict。测试使用本次专用 PostgreSQL 容器；未操作生产数据库。

更新后的恢复脚本通过 sh -n 检查；本次未重建 Docker 镜像或重新执行 Compose 备份恢复演练，前面镜像与恢复结果属于历史版本。使用当前实现部署时须重新构建镜像、先停止旧版服务，再以迁移账号执行 migrate up。临时测试容器和卷已清理。

## 用户与凭据管理复验（2026-12-28，当前实现）

变更 `user-credential-management` 在 `api/src/user/` 与 `api/src/credential/` 实现全局用户管理与独立凭据存储；当轮交付按模块化单体扁平文件布局组织，后续已统一重构为 `domain/`、`service/`、`infrastructure/`、`http/` 四层，见文末 DDD 重构记录与 docs/architecture.md、docs/users.md、docs/credentials.md。

工具准备：`cargo install sqlx-cli --version 0.9.1 --no-default-features --features postgres,rustls --locked`；在独立 Python 虚拟环境安装 requirements-dev.txt（openapi-spec-validator 0.9.0）。测试数据库为 `sh scripts/test-db.sh start` 创建的临时容器 `iam-phase01-test-db`，无持久卷、仅 loopback 端口，迁移到 `202612280003_user_credentials` 后执行下列命令，不涉及生产数据或凭证。

实际通过：

- `cargo fmt --all --check`
- `SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`
- `SQLX_OFFLINE=true cargo build --workspace --locked`
- `cargo sqlx prepare --workspace`（刷新 `.sqlx`，新增 8 个查询描述）与 `cargo sqlx prepare --workspace --check`
- `DATABASE_URL=... SQLX_OFFLINE=true cargo test --workspace --locked`：78 个测试全部通过（0 失败）。其中新增用户模块单元测试与真实 PostgreSQL 测试（`api/tests/users.rs` 2 项、`api/tests/credentials.rs` 3 项、`api/tests/http_api.rs` 4 项、`api/tests/openapi.rs` 4 项），`iam-database` `tests/postgres.rs` 扩展到 9 项覆盖三个迁移的 up/down/up、规范化唯一性、凭据约束与最小权限；`api/src` 单元测试 10 项覆盖领域规范、敏感哨兵与密码长度/验证器白名单。
- `python -m openapi_spec_validator api/openapi.yaml`：OK
- `openspec validate user-credential-management --strict`：valid

依赖与边界核对：`crates/` 中仅 `cli` 依赖 `iam-api`，`crates/http` 仅依赖 `iam-core` 且提供通用提取器/中间件，`argon2`/`secrecy` 仅在 `api` 使用；`user`/`credential` 的 `repository` 为模块私有且只导出 `pub(super)` 项，无跨模块仓储访问；可信主体与审计 actor 仅由已验证 `RequestContext` 构造，不接受客户端 Header。

收尾：`sh scripts/test-db.sh stop` 清理临时测试数据库容器与匿名卷。

## request_id 改用 UUID v7（2026-12-28）

按用户要求，请求关联标识从 Snowflake BIGINT 改为 RFC 9562 UUID v7：`iam-core` 新增 `RequestId`（`uuid` 1.30.0，`v7` feature；规范 36 字符小写，严格校验版本 7 与规范形式）；`crates/http` 请求信封直接生成 UUID v7 并写入 `x-request-id`、成功信封/Problem 的 `request_id`、日志 span 与 `RequestContext`，`protect` 不再接受 Snowflake 生成器参数，客户端提供的 `X-Request-Id` 继续被忽略；`api` 审计 actor/event 的 `request_id` 改为 `RequestId`，经 SQLx `uuid` feature 绑定 UUID 列。实体主键（`users.id`、`user_credentials.id`、`audit_events.id` 等）保持 Snowflake BIGINT 不变。

新增迁移 `202612280004_request_id_uuid`：`audit_events.request_id` 从 `BIGINT NOT NULL CHECK (request_id > 0)` 改为 `UUID NOT NULL`；已有 BIGINT 值按固定命名空间 `iam:legacy-request-id:<十进制值>` 的 UUIDv5 形状确定性映射，保留同一旧请求的事件分组但不等于原数字，运行时新写入均为 UUID v7。down 仅为结构兼容，按 UUID 文本哈希回填正 BIGINT，无法还原原 Snowflake 值（配合 `--steps 2` 回退 003 与 004 时仍为破坏性操作，见 docs/database.md）。

实际通过：`cargo fmt --all --check`、`SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`SQLX_OFFLINE=true cargo build --workspace --locked`、`DATABASE_URL=... SQLX_OFFLINE=true cargo test --workspace --locked`（82 个测试通过，0 失败：新增 `iam-core` RequestId 单元测试、`iam-database` 迁移 004 旧值映射/回退与约束测试、OpenAPI UUID v7 契约断言，HTTP 并发请求 ID 唯一性校验改为 UUID v7）、刷新后的 `cargo sqlx prepare --workspace --check`、`python -m openapi_spec_validator api/openapi.yaml`（OK）。测试使用 `sh scripts/test-db.sh start` 创建的临时容器并迁移至 004，结束后以 `sh scripts/test-db.sh stop` 清理临时容器与匿名卷。

## 身份认证复验（2026-12-28，当前实现）

变更 `identity-authentication` 在 `api/src/auth/` 以模块化单体布局实现账号密码登录与 JWT Access/Refresh Token 签发（当轮为扁平文件，后续已重构为四层）；使用 `jsonwebtoken` 9.3.1（固定 HS256），不手写 JWT、HMAC、Base64URL、签名比较或过期判断。Access Token 有效期 86400 秒、Refresh Token 1296000 秒；`APP_AUTH__JWT_SECRET` 由 `AuthConfig` 配置且至少 32 字节，仓库不含可用 secret，错误与日志脱敏。登录复用 `UserService` 规范化查询与 `CredentialService` 的 Argon2 验证（未知、停用、缺凭据走固定 dummy PHC，阻塞验证保留在 `spawn_blocking`），并实施账号 10 次/分钟、可信 IP 30 次/分钟固定窗口限流，429 带 `Retry-After`。

生产 `build_router` 装配 `JwtSecurityBackend`：仅验证 Access Token，失败在 Handler 前返回 401 与 `WWW-Authenticate: Bearer`；成功只产生普通 Authenticated 主体，Platform/Tenant/Internal 无独立授权仍为 403。Refresh 只接受 Refresh Token 并确认用户仍为 active 后签发新的 Access Token；原 Refresh Token 可重复使用至 15 天到期，不轮换。Token 为无状态、不可撤销、无登出，本次未新增迁移、Token 表或会话表。契约与边界见 `docs/authentication.md` 与 `api/openapi.yaml`。

测试数据库为 `sh scripts/test-db.sh start` 创建的临时容器 `iam-phase01-test-db`（无持久卷、仅 loopback 55439），已应用 `202612280001`～`202612280004` 四个迁移，不涉及生产数据。实际通过：

- `cargo fmt --all --check`
- `SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`
- `SQLX_OFFLINE=true cargo build --workspace --locked`
- `DATABASE_URL=... SQLX_OFFLINE=true cargo test --workspace --locked`：108 个测试全部通过（0 失败、0 忽略），含真实 PostgreSQL 测试。新增 `api/tests/auth.rs` 7 项登录/刷新/限流/脱敏集成测试；`api/tests/openapi.rs` 扩展为 6 项；`api/src` 单元测试 26 项覆盖声明 TTL、签发/验证、错误映射与限流；CLI `tests/process.rs` 6 项含短 secret 配置与启动前失败且无泄露。
- `cargo sqlx prepare --workspace --check`：通过（`.sqlx` 与查询一致）
- `APP_DATABASE__URL=... SQLX_OFFLINE=true cargo run -p iam-cli --locked -- migrate status`：4 个迁移全部 `applied`
- `python -m openapi_spec_validator api/openapi.yaml`：OK（独立虚拟环境，openapi-spec-validator 0.9.0）
- `make check`（fmt-check、clippy、test、build、sqlx-check、openapi）：退出码 0

收尾：`sh scripts/test-db.sh stop` 清理临时测试数据库容器与匿名卷。

注：以上为身份认证交付时的复验记录；后续 `tenant-member-management` 已将生产 `Tenant` 策略的成员解析接入真实用户/租户/成员状态检查，`tenant-isolation-flow` 进一步将全局 User 状态校验前置于租户 Header 解析并明确非 `Tenant` 策略忽略 `X-Tenant-ID`；`trusted-request-context` 已把租户作用域从请求头迁移到 Access Token 声明并移除 `X-Tenant-ID`；具名权限仍默认拒绝，现行边界见后续复验与 `docs/http-security.md`。

## 租户与成员管理复验（2026-12-28，当前实现）

变更 `tenant-member-management` 在 `api/src/tenant/` 与 `api/src/member/` 实现共享 Schema 租户目录、无外键成员关系、`active`/`disabled`/`removed` 状态机、显式 restore 与成员 ID 复用，并在生产 `JwtSecurityBackend::membership` 接入 active 用户/租户/成员解析。平台与租户内成员入口共享 `MemberService`，Handler 仅从已验证 `RequestContext` 或 `TenantContext` 取得可信作用域；仓库通过 OpenAPI、文档与真实 PostgreSQL 测试固定这些契约。新增迁移为 `202612280005_tenant_membership`。

工具准备：`cargo install sqlx-cli --version 0.9.1 --no-default-features --features postgres,rustls --locked`；因 `openapi-spec-validator` 0.9.0 要求 Python 3.10+，使用 Python 3.12.7 独立虚拟环境安装 `requirements-dev.txt`。测试数据库为 `sh scripts/test-db.sh start` 创建的临时容器 `iam-phase01-test-db`（无持久卷、仅 loopback 55439），迁移到 `202612280005` 后执行下列命令，不涉及生产数据或凭证。

实际通过：

- `cargo fmt --all --check`
- `SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`
- `cargo sqlx prepare --workspace`（刷新 `.sqlx`，新增 9 个查询描述，共 19 个）与 `cargo sqlx prepare --workspace --check`
- `SQLX_OFFLINE=true cargo build --workspace --locked`
- `DATABASE_URL=... SQLX_OFFLINE=true cargo test --workspace --locked`：137 个测试全部通过（0 失败、0 忽略），包含真实 PostgreSQL 与 compile-fail doctest。新增 `api/tests/tenants.rs` 3 项、`api/tests/members.rs` 7 项、`api/tests/openapi.rs` 7 项；`api/src` 42 项单元测试中，租户领域/DTO/错误测试 6 项、成员领域/DTO/错误测试 8 项、安全编排测试 4 项。既有 `api/tests/isolation.rs` 夹具已改为复用迁移创建的真实 `tenants`/`tenant_members` 表，避免重复建表并继续验证复合外键与跨租户事务隔离。
- `iam-database` 真实 PostgreSQL 测试 12 项通过，其中 `migration_lifecycle` 覆盖 up/status/down/up，`tenant_membership_constraints_have_no_foreign_keys` 验证两表外键数为 0，`tenant_runtime_role_has_minimal_dml_and_no_ddl` 验证 `iam_runtime` 可执行所需 DML 但无 DELETE、TRUNCATE、ALTER、DROP 或 CREATE TABLE 权限。
- 直接查询隔离库 catalog 确认迁移版本为 `202612280005`，`tenants`/`tenant_members` 外键数为 0，`iam_runtime` 对两表的 DELETE/TRUNCATE 以及 schema/database CREATE 均为 `f`。
- `python -m openapi_spec_validator api/openapi.yaml`（Python 3.12 独立虚拟环境，openapi-spec-validator 0.9.0）：`api/openapi.yaml: OK`
- `openspec validate tenant-member-management --strict`：valid

依赖与边界核对：未修改任何 `Cargo.toml` 或 `Cargo.lock`；`cargo tree -i iam-api --locked` 显示仅 `iam-cli` 依赖 `iam-api`。租户/成员业务类型、状态机、权限与审计编排仅在 `api`；`crates/` 不含 `TenantService`、`MemberService`、租户/成员路由权限或状态枚举实现，`iam-database/tests/postgres.rs` 仅验证迁移后的数据库约束与权限。`tenant`/`member` 的 `repository` 均为模块私有（`mod repository`，其余类型仅 `pub(super)`），无跨模块仓储访问。`tenant_members` 无任何外键，唯一约束、CHECK 与最小运行权限由迁移及真实数据库测试固定。

收尾：`sh scripts/test-db.sh stop` 已清理临时测试数据库容器 `iam-phase01-test-db` 及其匿名卷。

## 租户隔离执行流程复验（2026-12-28，当前实现）

变更 `tenant-isolation-flow` 将受保护请求固定为：验证 HS256 Access Token → 从数据库校验全局 User 为 `active` → 仅 `Tenant` 策略解析 `X-Tenant-ID` → 校验 active Tenant 与唯一 active Member → 构造可信 `TenantContext` → 主体限流 → 授权钩子 → Handler 与带 `tenant_id` 的业务 SQL。（本节记录当时的 `X-Tenant-ID` 实现；现行边界已被 `trusted-request-context` 取代，租户作用域改由令牌声明承载。）`SecurityBackend` 新增显式 `validate_user`；`Tenant` 策略将 User 失败统一收敛为 `TenantDenied`（403 `TENANT.ACCESS_DENIED`，优先于非法 Header 的 400），其他策略透传 `Forbidden`（403 `AUTH.PERMISSION_DENIED`）。生产 `JwtSecurityBackend` 注入 `UserService` 实现 User 门禁，并将 `membership` 改为调用 `MemberService::resolve_active_membership`（仅校验 active Tenant 与唯一 active Member）；`resolve_active` 保留“先查 active User 再委托”的完整服务语义。非 `Tenant` 策略忽略 `X-Tenant-ID`，`TenantContext` 与 `Principal` 仅在授权通过后写入请求 Extension；当前生产授权模型继续默认拒绝具名权限，`SecurityBackend::authorize` 保留为后续管理权限及归属扩展点。本次不新增迁移、依赖或外键，`tenants`/`tenant_members` 外键数保持为 0。

验证使用隔离容器 `iam-phase01-test-db`（`127.0.0.1:55439`，库 `iam_test`，迁移至 `202612280005`）。实际通过：

- `cargo fmt --all` 与 `make fmt-check`
- `SQLX_OFFLINE=true make clippy`（workspace 全部目标，`-D warnings` 无警告）
- `DATABASE_URL=... make test`：146 个测试全部通过（0 失败、0 忽略），含真实 PostgreSQL 集成测试与 compile-fail doctest；新增/更新覆盖 `iam-core` User 门禁顺序与错误映射、`api::auth::security` 生产后端、`iam-http` 中间件阶段顺序、`api/tests/auth.rs`、`api/tests/http_api.rs`、`api/tests/members.rs` 生产路由、`api/tests/isolation.rs` SQL 语句捕获断言（disabled User 不读取 `tenants`/`tenant_members`/`roles`/`member_roles`；授权拒绝不执行 Handler 查询且无写入）及 `api/tests/openapi.rs` 语义断言。
- `make build`：`SQLX_OFFLINE=true cargo build --workspace --locked` 通过
- `make sqlx-check`：`cargo sqlx prepare --workspace --check` 通过，`.sqlx` 与查询一致
- `make openapi`：Python 3.12 独立虚拟环境 `openapi-spec-validator 0.9.0` 校验 `api/openapi.yaml: OK`
- `openspec validate tenant-isolation-flow --strict`：valid
- 依赖与数据库边界核对：`Cargo.toml`/`Cargo.lock` 无变更；本次未新增迁移；catalog 查询确认 `tenants` 与 `tenant_members` 外键数均为 0

## 统一授权体系复验（2026-12-29，当前实现）

变更 `unified-authorization` 以 `casbin` 3.0.0 的 RBAC with Domains 实现 allow-only 权限并集，角色、权限目录、分配、系统角色保护与租户隔离由 `api/src/resource`、`api/src/role`、`api/src/permission` 和迁移 `202612290001_unified_authorization` 承担。全部验证使用 `scripts/test-db.sh start` 创建的隔离容器 `iam-phase01-test-db`（PostgreSQL 17，`127.0.0.1:55439`）；业务测试库为 `iam_test`，生命周期库为单独新建的 `iam_authz_lifecycle_20261229`，未连接生产数据库或使用生产凭证。

迁移与生命周期实际结果：

- 新库执行 `migrate up` / `migrate status` 后，六个迁移全部 `applied`：`202612280001 foundation`、`202612280002 remove worker coordination`、`202612280003 user credentials`、`202612280004 request id uuid`、`202612280005 tenant membership`、`202612290001 unified authorization`。
- `202612290001` 的校验和在 down 前与 up 恢复后均为 `5e3182a60e289fdbaf9825ab52097549ed46c761064fe70de0f963519268c10889c88021cf8c1189bb3c3b1992672d64`；其余五个迁移校验和也未变化。
- 在库内构造租户 `1001`/`1002`、用户 `2001`/`2002`、成员 `3001`/`3002` 后，以 `APP_SNOWFLAKE__WORKER_ID=42` 连续执行两次 `seed --platform-admin-user-id 2001`，两次均成功；目录为 10 个资源、29 个权限，系统角色为 3 个（`platform_admin` 19 项权限，两个租户的 `tenant_admin` 各 10 项），`platform_user_roles=1`、`tenant_member_roles=0`。第二次 seed 未追加成功审计。
- 使用回滚事务执行真实 SQL 断言：同租户重复角色码命中 `roles_domain_code_key`，跨租户同名允许；租户与域不匹配命中 `roles_domain_matches_tenant`；`version=0` 命中 `roles_version_positive`，按旧 `version` 的条件更新为 0 行、按当前 `version` 更新为 1 行；删除系统角色触发 `system roles cannot be deleted`。
- `iam_runtime` 被验证为非 superuser、无 `CREATEDB`/`CREATEROLE`/`BYPASSRLS`、不可登录；表级权限仅包含所需 SELECT/INSERT/DELETE，无 TRUNCATE、无资源/permission DELETE、无角色关系 UPDATE，列级 UPDATE 仅允许可变列，`roles.code`/`tenant_id`/`domain`/`is_system`/`created_at` 与资源/权限的不可变列均拒绝。以 `SET LOCAL ROLE iam_runtime` 实测允许角色名称/version 更新及非系统角色删除，拒绝受保护列更新、资源删除、成员角色 UPDATE、TRUNCATE、DDL；系统角色删除仍被 trigger 阻断。
- 执行 `migrate down --steps 1` 后仅授权 migration 回退，六张授权表与 `tenant_members_tenant_id_id_key` 被移除；`tenants`/`tenant_members`/`users`/`audit_events` 保留，历史 40 条审计记录仍在，迁移列表为前五个 `applied`。随后重新 `migrate up`、确认六个迁移 `applied` 并再次执行两次 seed：目录/角色/授权关系与平台管理员分配恢复为 10/29/3/39/1，历史审计未删除，恢复 seed 追加了 40 条审计、第二次恢复 seed 未再追加（最终 `audit_events=80`，其中降级前 40 条仍在，动作分组为 `catalog.resource.sync=20`、`catalog.permission.sync=58`、`role.assign=2`）。

全量门禁结果：

- `cargo fmt --all --check`：通过。
- `SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`：通过。
- `SQLX_OFFLINE=true DATABASE_URL=... cargo test --workspace --locked -- --test-threads=1`：208 个测试通过，0 失败、0 忽略，包含真实 PostgreSQL、CLI 子进程、compile-fail doctest 与 OpenAPI 契约测试。
- `SQLX_OFFLINE=true cargo build --workspace --locked`：通过。
- `DATABASE_URL=... cargo sqlx prepare --workspace --check`：通过，`.sqlx` 与工作区查询一致。
- `python3 -m json.tool api/openapi.yaml >/dev/null`、`/private/tmp/iam-openapi-validator/bin/openapi-spec-validator api/openapi.yaml`：`api/openapi.yaml: OK`。
- `openspec validate unified-authorization --strict`：`Change 'unified-authorization' is valid`。

安全实现审计结论（无阻断项）：

- 唯一匹配/并集实现位于 `api/src/permission/service/mod.rs` 与 `api/src/permission/infrastructure/policy.rs`，只创建 `casbin::Enforcer` 并调用 `enforcer.enforce`；模型固定为 allow-only `some(where (p.eft == allow))` 与精确等式 matcher（`g(sub, role, domain)` 且 domain/resource/action 全等），没有自写匹配器、通配符匹配、deny 回退或内存权限缓存。加载或数据库错误一律收敛为拒绝。
- 生产代码、配置、seed 与当前文档中未发现旧点分权限码；路由权限均为冒号格式，`route_permissions_are_registered_with_matching_scope` 断言每个真实路由权限都存在于目录且平台/租户 scope 匹配。注：`user.create`、`role.assign` 等点分字符串是审计 action，不是权限码。
- 平台入口必须有 active 平台角色分配，平台角色不会生成租户成员或 `TenantContext`；租户入口只接受可信 `TenantContext` 并忽略客户端 tenant 覆盖，平台显式跨租户入口只信任已校验路径 `tenant_id`，不依赖令牌租户作用域。`api/tests/authorization_http.rs`、`api/tests/http_api.rs`、`api/tests/auth.rs`、`api/tests/isolation.rs` 与权限服务测试覆盖平台/租户隔离、未授权拒绝、撤销后立即失效和跨域 404。
- 资源归属通过 `OwnershipRule` 从可信行检查；`api/tests/ownership.rs` 的 `OwnerOnly` fixture 覆盖单条/批量读写、搜索、计数、导出与回滚，伪造 `tenant_id`/`owner_id` 及平台角色越权均被拒绝。仓储列表、计数、搜索和批量路径将 domain/tenant/owner 谓词放入 SQL `WHERE`，审计未发现先全量查询再在内存过滤授权的生产路径。
- 系统角色由 `is_system` 服务层检查、SQL `is_system = FALSE` 条件和数据库删除 trigger 三层保护；普通角色管理接口无法修改保护属性或删除系统角色。迁移与真实 PostgreSQL 测试已验证系统角色删除、受保护列更新、清表/DDL 均失败。

操作边界保持：迁移 down 会按设计删除授权数据并保留审计，必须先备份；`seed --platform-admin-user-id` 仅用于可信本地引导，不能通过 HTTP 触发。

收尾：已执行 `sh scripts/test-db.sh stop`，清理带 `iam.phase01=test` 标签的临时容器 `iam-phase01-test-db` 及其匿名卷，未操作其他容器或生产数据。

## SQL 初始化数据与初始凭据复验（2026-12-29，当前实现）

变更 `add-sql-initialization-data` 以 `migrations/202612290002_initial_iam_data.sql` 作为 SQLx 管理的 up-only 事务迁移，在统一授权结构之后一次性初始化固定数据。新库执行全部迁移后共有七个 applied 版本；初始化写入 active `default` 租户、active `platform.admin` 用户（占位邮箱 `platform.admin@iam.invalid`）、10 个资源、29 个权限、`platform_admin` 与 `tenant_admin` 两个系统角色、19/10 项明确模板授权以及初始平台角色分配。迁移不写入 `user_credentials`、`tenant_members`、`tenant_member_roles`，也不新增永久表；完整迁移后的初始管理员登录失败，直到显式执行凭据初始化。

迁移仅对实际新增的数据写 system 成功审计，并在同一事务写入 `iam.initialize`；兼容旧对象保留真实 ID、不重复审计，主体占名、目录语义漂移、普通角色占名、模板外授权及候选 ID 冲突会整体拒绝。目录锁严格采用既有 catalog → role 顺序，SQL 故障使整个数据版本回滚且不伪造已回滚事务外的独立失败审计。冻结标识来源记录在 `seeds/initial-iam-ids.json`，`iam-core` 测试验证正 Snowflake ID、UUID v7、跨表唯一性与分配来源；真实 PostgreSQL 测试覆盖空库、旧 seed 目录、部分目录、disabled 定义、scope/action 漂移、普通角色占名、模板外授权、审计写入故障与事务重试。迁移失败输出及 Compose 日志均未包含连接串、临时密码、占位邮箱或 SQL 参数。

`seed --initial-admin-password` 使用 `SecretString` 接收命令行临时密码，与 `--platform-admin-user-id` 互斥；原始 UTF-8 长度须为 12–128 字节且不 trim。参数不进入 `AppConfig`，命令不要求 JWT secret，仍要求显式 worker。凭据服务固定目标为 SQL 创建且 active 的 `platform.admin`，在事务内加锁并重查状态，复用现有随机盐密码散列与 `spawn_blocking`，仅创建缺失凭据；已有凭据返回 `already-exists`，保持 ID、哈希、时间与成功审计不变。新增凭据与 `credential.set` system 成功审计同事务，失败回滚后独立写固定原因的失败审计；裸 seed 不恢复被删除的凭据，显式设置凭据不恢复已撤销的平台角色分配。CLI、数据库和敏感哨兵测试验证成功/失败输出均不包含密码或 PHC，宿主 argv 与 shell 历史仍属于部署方保密边界。

最终静态与构建门禁：

- `cargo fmt --all --check`：通过。
- `SQLX_OFFLINE=true cargo clippy --offline --workspace --all-targets --all-features -- -D warnings`：通过。
- 完整工作区测试在补齐最后一个 CLI seed 进程用例前通过 223 项（38 个测试目标，0 失败、0 忽略，包含真实 PostgreSQL、并发 seed、登录与域隔离、迁移冲突、故障注入和 compile-fail doctest）；随后仅 `crates/cli/tests/seed.rs` 新增第 7 个用例，重新运行该目标 7/7 通过，生产实现代码未再修改。
- `SQLX_OFFLINE=true cargo build --offline --workspace --locked`：通过。
- 完整迁移库执行 `cargo sqlx prepare --workspace --check`：通过，工作区查询描述与 `.sqlx` 一致。
- `/private/tmp/iam-openapi-validator/bin/python -m openapi_spec_validator api/openapi.yaml`：`api/openapi.yaml: OK`。

隔离 Compose 发布验证使用新卷、专用项目 `iam-phase01-verify`（PostgreSQL `127.0.0.1:55440`、API `127.0.0.1:58081`）及本次构建镜像 `sha256:dbc2292e62819dd0ab3d5469b7dbd87b72310f3ccb3d360dbe9ca1be9b378e52`：

- 先迁移到六个历史结构版本并制造初始主体冲突后，`api` 启动受阻，`migrate` 非零退出，数据库保留六个结构版本且 tenants/audit_events 均为 0，迁移日志包含固定错误但不含临时密码、邮箱或 SQL。
- 清除冲突后重新启动，七个迁移全部成功，API `/health/ready` 返回 200，`user_credentials` 为 0，审计为 74 条；运行时容器以 UID/GID `10001:10001` 运行且 serve 环境不含初始化密码。
- 以独立 worker `102`、无 JWT secret 的 `api` 镜像执行 `seed --initial-admin-password`，仅输出创建状态与白名单 ID，不泄露临时密码或 PHC；随后真实登录成功，并访问 `/api/v1/users`、`/api/v1/tenants` 均为 200。
- 同一镜像执行 `scripts/verify-restore.sh iam-phase01-verify` 通过；独立的 `scripts/verify-initial-restore.py` 验证了初始化前备份恢复保留历史元数据、表所有者与审计，匹配镜像只应用一次数据迁移，恢复副本无凭据且拒绝跨越初始化边界的 down。

收尾：专用 PostgreSQL 测试容器已清理。隔离 Compose 项目 `iam-phase01-verify` 与验证卷的清理命令因自动审批配额耗尽而未执行，未绕过审批；该项目只包含本次验证容器与测试卷，未操作其他项目或生产数据。

## 统一响应信封复验（2026-12-29，当前实现）

变更 `unified-response-envelope` 将业务及健康探针成功响应统一为 HTTP 200、整数业务码 200、message 为 success 的信封；无数据操作的 data 为 null，分页保留顶层 pagination。错误保留既有 HTTP 状态、字符串业务码与必要 Header，只返回 code/message/data/request_id。健康探针独立生成 UUID v7，响应体与 x-request-id 一致，不依赖 Snowflake、认证或租户解析。详细校验与脱敏错误来源分别写入 http.error 和 http.error.detail，由 request_id 关联。

验证使用本机隔离 PostgreSQL 容器 `iam-phase01-test-db`（127.0.0.1:55439），未连接生产数据库。实际通过：

- `cargo fmt --all --check`。
- `SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`。
- 设置隔离库 DATABASE_URL 后执行 `SQLX_OFFLINE=true cargo test --workspace --locked --quiet`，所有单元、集成、CLI 进程与 doctest 通过，0 失败。
- 使用现有 `/tmp/sqlx-cli/bin/cargo-sqlx` 执行 `cargo sqlx prepare --workspace --check`，查询元数据一致。
- 将现有 `/tmp/iam-openapi-venv/bin` 加入 PATH 后执行 `make openapi`，结果为 `api/openapi.yaml: OK`。
- `openspec validate unified-response-envelope --strict` 与 `git diff --check`。

新增验证覆盖精确信封字段、无数据与分页成功、错误 Header、字段校验日志与密码哨兵、SQLSTATE/约束保留且数据库消息不泄露、健康探针并发 ID 唯一，以及健康 405/Panic/超时的响应与关联日志。当前契约文档已清理旧响应描述；本节之前的记录为各历史版本的验收结果。本次未新增依赖或数据库迁移，保留已有测试容器。

## application 编排层重构复验（2026-12-30，历史记录）

变更 `application-orchestration` 将跨模块写用例收敛到 `api/src/application/`：成员、凭据、角色与认证用例统一管理事务、行锁顺序、成功审计和回滚后的独立失败审计。各业务模块保留私有 repository，并通过 crate 内 `tx.rs` 暴露本表事务片段；模块 Service 收敛为只读或验证职责，不再相互注入。`AuthorizationService` 改为在 `REPEATABLE READ READ ONLY` 事务中使用 `permission` 模块自己的只读查询模型。详细边界见 [工程边界](architecture.md)、[统一授权体系](authorization.md) 与 [数据库与迁移](database.md)；本次不新增数据库迁移、Cargo 依赖、HTTP 路由、OpenAPI 或响应契约变更。

注：该轮引入的 `api/src/application/` 目录已在后续 DDD 四层重构中移除，认证、凭据、成员与角色用例分别归位到对应模块的 `service/`。

验证使用 `scripts/test-db.sh start` 创建的隔离 PostgreSQL 容器 `iam-phase01-test-db`（`127.0.0.1:55439`，库 `iam_test`），未连接生产数据库。实际通过：

- `cargo fmt --all -- --check`。
- `cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`。
- 设置隔离库 `DATABASE_URL` 后执行 `SQLX_OFFLINE=true cargo test --workspace --offline --no-fail-fast -- --test-threads=1`：243 个测试通过，0 失败、0 忽略，覆盖 application 用例、真实 PostgreSQL 事务、并发锁、审计回滚、认证、授权快照、跨租户隔离、CLI 进程与 compile-fail doctest。
- 在已迁移的隔离库执行 `cargo sqlx prepare --workspace --check -- --offline`：通过且无过期查询告警；同步移除了重构后不再引用的旧 `tenant_members` 查询元数据。
- `openspec validate application-orchestration --strict`、`openspec validate --specs --strict` 与 `openspec validate --archived --strict`：变更、20 份主规范及 10 份归档变更全部有效。

收尾：已执行 `sh scripts/test-db.sh stop` 清理隔离测试容器 `iam-phase01-test-db` 及匿名卷，未操作其他容器或生产数据。

## 可信初始数据源与初始租户成员复验（2026-12-31，当前实现）

`migrations/initial_data.sql` 重新设计为版本 `202612310001` 的可信初始化数据源，由 `iam_database::MIGRATOR` 显式编入；既有六条可逆结构迁移文件与校验和保持不变，`api-server migrate up/status`、`verify_schema` 与不可逆 down 守卫统一管理该版本。新库直接写入 9 个资源、27 个权限、`platform_admin` 17 项平台授权、`default` 租户 `tenant_admin` 10 项租户授权、初始平台角色分配，以及 `platform.admin` 在 `default` 的 active 成员关系与 `tenant_admin` 分配；不写 `user_credentials`。已应用预发布 `202612290002` 的旧卷只接受原迁移校验和与可信主体，原地清理 `platform:member` 目录及模板授权、补写初始租户成员关系并保留已有凭据和审计。初始成员关系是可信 SQL 显式准备，不由平台角色推导；平台 HTTP 仍无跨租户成员或租户角色管理路由。新库初始化实际新增数据连同 `iam.initialize` 共写 71 条 system 成功审计，`seeds/initial-iam-ids.json` 对应 0–69 共 70 行、141 个唯一 Snowflake ID 与 71 个唯一 UUID v7 Request ID。

验证使用 `scripts/test-db.sh` 的隔离 PostgreSQL 容器 `iam-phase01-test-db`（`127.0.0.1:55439`，库 `iam_test`），未连接生产数据库：

- `cargo fmt --all -- --check`：通过。
- `SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --locked --offline -- -D warnings`：通过。
- `SQLX_OFFLINE=true DATABASE_URL=... cargo test --workspace --locked --offline`：244 个测试通过，0 失败、0 忽略，覆盖真实 PostgreSQL 初始化、兼容旧目录、冲突拒绝、原子回滚、CLI seed 幂等、初始 `default` 成员与 `tenant_admin`、登录作用域及平台/租户边界。
- `openspec validate --all --strict`：20 份主规范全部通过。
- `migrations/initial_data.sql` 与 `seeds/initial-iam-ids.json` 的 70 行及 completion 标识逐项一致；初始数据与当前目录/模板一致，后续裸 seed 和 `default` 租户管理员 bootstrap 均不追加成功审计。

收尾：测试结束后执行 `sh scripts/test-db.sh stop` 清理隔离测试容器及匿名卷，未操作其他容器或生产数据。

## DDD 四层模块布局重构（2027-01-02，当前实现）

将 `api/src/` 下所有业务子模块统一重构为 DDD 经典四层目录，按实际用途创建、不保留空目录：

- `domain/`：领域模型、校验、领域错误与 Repository trait 定义。
- `service/`：用例编排、事务边界、锁顺序与审计编排；原 `api/src/application/` 的认证、凭据、成员与角色用例分别归位到对应模块的 `service/`。
- `infrastructure/`：SQLx Repository 实现、已知约束映射、事务片段 `tx.rs`、密码哈希、JWT 编解码、限流与 Casbin 策略求值等。
- `http/`：DTO、Handler、Router、HTTP 错误响应映射、路由权限声明与安全后端适配。

`health` 仅保留 `http/`；`permission` 与 `audit` 按需不创建 `http/`。各模块 `mod.rs` 仅声明子模块并导出必要接口，`api/src/application/` 已移除；模块间写用例通过目标模块开放的 crate 内 `tx` 片段或 Repository trait 协作，不再依赖共享 application 目录。详细边界见 [工程边界](architecture.md)。

验证使用仓库离线 SQLx 元数据与静态检查，未连接数据库：

- `SQLX_OFFLINE=true cargo check --workspace --all-targets`：通过，零警告。
- `cargo fmt --all -- --check`：通过。
- `SQLX_OFFLINE=true cargo clippy --workspace --all-targets --all-features --offline -- -D warnings`：通过。
- 未运行需要真实 PostgreSQL 的 `cargo test`；既有测试目标通过 `--all-targets` 编译检查。
