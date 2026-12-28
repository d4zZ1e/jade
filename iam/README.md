# IAM API Server

Rust stable edition 2024 模块化单体工程。业务集中于 `api/src`，`crates/` 仅提供基础设施与 CLI。当前已实现账号密码登录、JWT Access/Refresh Token 签发与刷新、Bearer Access Token 验证、全局用户管理、独立凭据存储、共享 Schema 租户目录与租户成员生命周期。登录和刷新是 Public 接口，Access Token 用于受保护路由；生产 `JwtSecurityBackend` 验证 Access Token 后，先从数据库确认全局 User 为 active；`Tenant` 策略才解析 `X-Tenant-ID` 选择输入，经 active 租户与唯一 active 成员校验后构造可信 `TenantContext`，再执行主体限流与授权钩子，授权通过前不执行 Handler 或租户业务 SQL。非 `Tenant` 策略忽略该 Header。Platform、Tenant、Internal 与具名权限仍由独立授权决定，当前生产授权模型继续默认拒绝具名权限，因此普通登录 Token 或有效成员关系都不会自动开放平台/租户管理接口；后续管理权限及归属校验扩展点保留在 `SecurityBackend::authorize`。Token 为无状态设计，服务端不维护撤销列表，但每个受保护请求都会重新校验 User（租户策略还校验 Tenant/Member）；不提供登出、Refresh Token 轮换、在途请求即时撤销或分布式限流。Phase 01 基础设施验收见 openspec/changes/archive/2026-12-28-phase-01-iam-foundation/tasks.md，用户与凭据变更见 openspec/changes/user-credential-management/tasks.md，认证实现见 openspec/changes/identity-authentication/tasks.md，租户与成员变更见 openspec/changes/tenant-member-management/tasks.md，租户隔离流程见 openspec/changes/tenant-isolation-flow/tasks.md，未勾选项不代表已验证。

用户模型、服务接口与审计边界见 [用户模型与平台管理](docs/users.md)；凭据存储、密码验证器与生命周期见 [凭据管理](docs/credentials.md)；登录、刷新、Bearer 与 Token 边界见 [身份认证](docs/authentication.md)；共享 Schema 租户目录与平台接口见 [租户管理](docs/tenants.md)；无外键成员关系、状态机与双入口见 [成员管理](docs/members.md)；数据库约束与最小权限见 [数据库与迁移](docs/database.md)；密钥注入见 [配置与命令](docs/configuration.md)；HTTP 策略与限流见 [HTTP 安全机制](docs/http-security.md)；模块边界与扁平布局理由见 [工程边界](docs/architecture.md)。

## 开发

首次分配独立 worker，并生成不入 Git 的本地 Compose 配置；已有本地 .env 时跳过生成命令：

```sh
python3 scripts/dev-env.py 1
docker compose build
docker compose up -d
docker compose ps
docker compose logs -f api
curl --fail http://127.0.0.1:8080/health/live
curl --fail http://127.0.0.1:8080/health/ready
```

worker 1 仅是本机显式分配示例，多实例不得复制。Snowflake 算法使用 flakemint 库；当前仅支持单实例，由部署保证 worker 唯一；不使用数据库锁、续租或持久化发号状态。重启前需确认旧进程退出且时钟晚于最后发号时间，不保证跨重启时钟回拨安全，详见 [Snowflake 部署约定](docs/snowflake.md)。健康探针独立于发号。数据库默认不暴露宿主端口，API 只监听 loopback。Compose 为开发环境；生产必须提供 HTTPS/可信代理、verify_full 数据库 TLS、独立账号及唯一 worker。

`scripts/dev-env.py` 同时生成仅本机使用、权限为 0600 的 `APP_AUTH__JWT_SECRET`。登录请求与刷新示例见 [身份认证](docs/authentication.md)；`auth.jwt_secret` 必须至少 32 字节，`serve` 与 `config check` 在连接数据库或监听前拒绝缺失或过短值：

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
api-server --env production migrate down --steps 1 --confirm-production --recovery-plan docs/recovery-plan.md
api-server --env production seed
api-server --env production config check
docker compose run --rm migrate
# Phase 01 seed 无业务数据；未来发号 Seed 必须独立 worker。
docker compose run --rm -e APP_SNOWFLAKE__WORKER_ID=2 api seed
```

生产环境配置需只读挂载 configs/production.toml 或通过 APP_ 注入必填字段。serve 不迁移。迁移失败阻止新服务启动，运行账号无 DDL 权限；down 前必须停止服务并准备备份；回退旧 WorkerGuard 版本须恢复其历史高水位，见 docs/recovery-plan.md。脚本不自动执行破坏性恢复。

## 验证

```sh
sh scripts/test-db.sh start
sh scripts/test-db.sh ready
export DATABASE_URL=postgres://iam_test:iam_test_only@127.0.0.1:55439/iam_test
APP_DATABASE__URL="$DATABASE_URL" SQLX_OFFLINE=true cargo run -p iam-cli -- migrate up
# Activate a Python venv with requirements-dev.txt installed; install sqlx-cli 0.9.1.
make check
```

执行完整门禁前，在独立 Python venv 安装 requirements-dev.txt，并按 docs/verification.md 安装 sqlx-cli。父测试数据库也要先迁移，供在线 prepare --check 校验；SQLx 集成测试会另建隔离数据库。

本地测试凭证只适用于专用隔离容器。真实数据库集成测试缺依赖时失败，不以 skip 冒充通过。SQLx CLI 使用与 Cargo.lock 一致的 0.9.1；提交 .sqlx 让构建可使用 SQLX_OFFLINE=true，更新查询后对已迁移数据库重新 prepare。

更多约束见 docs/architecture.md、docs/configuration.md、docs/database.md、docs/http-security.md、docs/logging.md、docs/audit.md 和 docs/toolchain.md；用户/凭据接口契约见 api/openapi.yaml。验收证据见 docs/verification.md。

当前最新迁移为 `202612280005_tenant_membership`。OpenAPI 文件使用 JSON 格式（合法 YAML 子集），可直接供 OpenAPI 工具读取。规范验证：在 Python 3.10+ 独立虚拟环境安装 `requirements-dev.txt`（`openapi-spec-validator` 0.9.0）后执行 `make openapi`；Rust 测试同时比对实际路径、方法、策略、权限与 schema 白名单。
