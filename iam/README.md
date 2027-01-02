# IAM API Server

Rust stable edition 2024 模块化单体工程。业务集中于 `api/src`，`crates/` 仅提供基础设施与 CLI。当前已实现统一账号密码登录、Workspace 模型返回、租户切换、JWT Access/Refresh Token 签发与刷新、Bearer Access Token 验证、全局用户管理、独立凭据存储、共享 Schema 租户目录与租户成员生命周期，以及基于 `casbin-rs` RBAC with Domains（allow-only）的资源/权限目录、角色管理与成员角色分配。统一登录与刷新是 Public 接口，`/api/v1/auth/switch-tenant` 与业务路由需要 Access Token；登录只接受 `username` 与 password，返回无租户作用域令牌与 Workspace 模型，其中 user 提供 id/name，workspaces 按平台管理员和 active 租户成员关系区分 PLATFORM 与 TENANT 范围并由 scope 区分菜单，defaultWorkspaceId 提供初始工作区，permissions 返回平台工作空间的有效权限码快照；调用 `switch-tenant` 时由服务端校验 active 成员关系并换发带目标租户作用域的新 Token 对，同时返回目标租户工作空间的有效权限码快照。permissions 仅用于客户端菜单提示，受保护请求仍按实时授权判定。生产 `JwtSecurityBackend` 验证 Access Token 后提取令牌携带的可选租户作用域，再从数据库确认全局 User 为 active；`Tenant` 策略要求令牌携带作用域，经 active 租户与唯一 active 成员校验后构造可信 `TenantContext`，再执行主体限流与授权钩子，授权通过前不执行 Handler 或租户业务 SQL。`X-Tenant-ID` 请求头已被移除并被忽略。Platform、Tenant、Internal 与具名权限由独立授权决定：平台域为 `platform`、租户域为 `tenant:<tenant_id>`，生产使用 `casbin-rs` 对 active 角色显式权限并集求值，缺少显式 allow、未注册/停用权限、跨域或 scope 不匹配一律拒绝；普通登录 Token、有效成员关系与平台身份都不会自动开放平台/租户管理接口，资源归属与 SQL 作用域由业务服务在可信数据库约束下执行。Token 为无状态设计，服务端不维护撤销列表，但每个受保护请求都会重新校验 User（租户策略还校验 Tenant/Member）与当前授权快照；不提供登出、Refresh Token 轮换、在途请求即时撤销或分布式限流。Phase 01 基础设施验收见 openspec/changes/archive/2026-12-28-phase-01-iam-foundation/tasks.md，用户与凭据变更见 openspec/changes/user-credential-management/tasks.md，认证实现见 openspec/changes/identity-authentication/tasks.md，租户与成员变更见 openspec/changes/tenant-member-management/tasks.md，租户隔离流程见 openspec/changes/tenant-isolation-flow/tasks.md，统一授权变更见 openspec/changes/unified-authorization/tasks.md，未勾选项不代表已验证。

前后端一键构建与启动由仓库根目录统一管理，入口见 [根目录 README](../README.md) 与 `../compose.yaml`。

用户模型、服务接口与审计边界见 [用户模型与平台管理](docs/users.md)；凭据存储、密码验证器与生命周期见 [凭据管理](docs/credentials.md)；登录、刷新、Bearer 与 Token 边界见 [身份认证](docs/authentication.md)；共享 Schema 租户目录与平台接口见 [租户管理](docs/tenants.md)；无外键成员关系、状态机与双入口见 [成员管理](docs/members.md)；Casbin 域模型、系统角色、归属约束与授权管理端点见 [统一授权体系](docs/authorization.md)；数据库约束与最小权限见 [数据库与迁移](docs/database.md)；密钥注入见 [配置与命令](docs/configuration.md)；HTTP 策略与限流见 [HTTP 安全机制](docs/http-security.md)；模块边界与 DDD 四层架构布局见 [工程边界](docs/architecture.md)。

## 开发

在仓库根目录执行（首次会自动生成根目录被忽略的 `.env`，构建前后端镜像并启动全部服务）：

```sh
make start
make ps
make logs
curl --fail http://127.0.0.1:8080/health/live
curl --fail http://127.0.0.1:8080/health/ready
```

worker 1 仅是本机显式分配示例，多实例不得复制。Snowflake 算法使用 flakemint 库；当前仅支持单实例，由部署保证 worker 唯一；不使用数据库锁、续租或持久化发号状态。重启前需确认旧进程退出且时钟晚于最后发号时间，不保证跨重启时钟回拨安全，详见 [Snowflake 部署约定](docs/snowflake.md)。健康探针独立于发号。数据库默认不暴露宿主端口，API 只监听 loopback。Compose 为开发环境；生产必须提供 HTTPS/可信代理、verify_full 数据库 TLS、独立账号及唯一 worker。

根目录 `scripts/dev-env.py` 同时生成仅本机使用、权限为 0600 的 `APP_AUTH__JWT_SECRET`。登录请求与刷新示例见 [身份认证](docs/authentication.md)；`auth.jwt_secret` 必须至少 32 字节，`serve` 与 `config check` 在连接数据库或监听前拒绝缺失或过短值：

```sh
APP_DATABASE__URL='postgres://unused@127.0.0.1:1/offline' \
APP_SNOWFLAKE__WORKER_ID=1 \
APP_AUTH__JWT_SECRET="$(openssl rand -hex 32)" \
cargo run -p iam-cli -- config check
```

## 命令

```sh
cargo run -p iam-cli -- --help
api-server --env production serve
api-server --env production migrate up
api-server --env production migrate status
# 初始化数据版本不可逆；down 不得跨越该版本，恢复见 docs/recovery-plan.md
api-server --env production seed --initial-admin-password "${INITIAL_ADMIN_PASSWORD:?临时提供初始密码}"
api-server --env production seed --platform-admin-user-id 123456789
api-server --env production seed --tenant-admin-tenant-id 123456 --tenant-admin-user-id 987654
api-server --env production config check
# 以下命令在仓库根目录执行
docker compose run --rm migrate
# seed 连接已迁移数据库，幂等同步权限目录与系统角色；显式指定独立 worker。
docker compose run --rm -e APP_SNOWFLAKE__WORKER_ID=2 api seed
```

完整 `migrate up` 以 `migrations/initial_data.sql` 作为可信初始化数据源，自动创建 active `default` 租户、active `platform.admin` 全局用户（非投递占位邮箱 `platform.admin@iam.invalid`）、`platform_admin`（17 项平台授权）与 `tenant_admin`（10 项租户授权）系统角色及显式权限关系、`platform.admin` 的平台管理员分配，以及 `platform.admin` 在 `default` 租户的 active 成员关系和 `tenant_admin` 分配；随后 `202701010001_tenant_overview_permission` 补齐 `iam:overview` 资源与 `iam:overview:read` 权限，并为既有 `tenant_admin` 授予该权限，使当前目录为 10 个资源/28 个权限、`tenant_admin` 为 11 项租户授权。SQL 不写密码凭据；服务 ready 不代表管理员可以登录。初始成员关系是可信初始数据显式建立，不是平台角色推导；平台 HTTP 接口仍不管理租户内部，平台管理员对其他租户没有成员资格或租户域授权。此前已应用预发布数据版本 `202612290002` 的既有卷在严格校验原迁移校验和与可信主体后原地升级，保留已有凭据和业务数据。首次部署按 `migrate → seed --initial-admin-password <PASSWORD> → serve` 执行。密码不设默认值，使用临时受控终端提供；宿主 argv 与 shell 历史可能可见，应用输出脱敏不消除此宿主边界。不要把初始化密码放进永久服务配置或提交仓库。

`seed` 不需要 JWT 密钥，也不创建租户或用户；裸 seed 不写凭据。显式密码参数仅创建 active `platform.admin` 缺失凭据，已有凭据跳过且不轮换；它与 `--platform-admin-user-id` 互斥，设置密码不恢复已撤销的角色。它同步 `platform_admin` 与所有现有租户的 `tenant_admin`；`--platform-admin-user-id` 仅用于本地可信 bootstrap，会验证目标用户为 active。新租户内部完全自治：平台 HTTP 接口不管理租户成员或角色，首个 active 成员与 `tenant_admin` 只能由本地可信 `seed --tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 初始化，两个参数必须成对提供，目标租户和目标用户都必须为 active，已存在 active 成员时复用，disabled/removed 成员不会被恢复。`serve` 不自动执行同步；新建租户后应显式重跑 seed。并发 seed 需分配不同 worker，重复执行保持幂等，详见 [Seed 边界](seeds/README.md)。

生产环境配置需只读挂载 configs/production.toml 或通过 APP_ 注入必填字段。serve 不迁移。迁移失败阻止新服务启动，运行账号无 DDL 权限；down 前必须停止服务并准备备份；回退旧 WorkerGuard 版本须恢复其历史高水位，见 docs/recovery-plan.md。脚本不自动执行破坏性恢复。

## 验证

```sh
sh scripts/test-db.sh start
sh scripts/test-db.sh ready
export DATABASE_URL=postgres://iam_test:iam_test_only@127.0.0.1:55439/iam_test
APP_DATABASE__URL="$DATABASE_URL" SQLX_OFFLINE=true cargo run -p iam-cli -- migrate up
# Activate a Python venv with requirements-dev.txt installed; install sqlx-cli 0.9.1.
# 在仓库根目录执行 make check
```

执行完整门禁前，在独立 Python venv 安装 requirements-dev.txt，并按 docs/verification.md 安装 sqlx-cli。父测试数据库也要先迁移，供在线 prepare --check 校验；SQLx 集成测试会另建隔离数据库。

本地测试凭证只适用于专用隔离容器。真实数据库集成测试缺依赖时失败，不以 skip 冒充通过。SQLx CLI 使用与 Cargo.lock 一致的 0.9.1；提交 .sqlx 让构建可使用 SQLX_OFFLINE=true，更新查询后对已迁移数据库重新 prepare。

更多约束见 docs/architecture.md、docs/configuration.md、docs/database.md、docs/http-security.md、docs/logging.md、docs/audit.md 和 docs/toolchain.md；用户/凭据接口契约见 api/openapi.yaml。验收证据见 docs/verification.md。

当前最新迁移版本为 `202701010001`（`migrations/202701010001_tenant_overview_permission.sql`），其前是数据源文件 `migrations/initial_data.sql`（版本 `202612310001`）。OpenAPI 文件使用 JSON 格式（合法 YAML 子集），可直接供 OpenAPI 工具读取。规范验证：在 Python 3.10+ 独立虚拟环境安装 `requirements-dev.txt`（`openapi-spec-validator` 0.9.0）后执行 `make openapi`；Rust 测试同时比对实际路径、方法、策略、权限与 schema 白名单。
