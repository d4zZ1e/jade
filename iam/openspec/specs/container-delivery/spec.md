# container-delivery Specification

## Purpose

为开发与部署提供可重复构建、按权限运行并能验证恢复的容器交付链路。使相同镜像承载服务和运维命令，迁移失败能够阻断服务启动，验收结果能够由真实数据库与进程行为复现。

## Requirements

### Requirement: 可重复且最小化的镜像
镜像 MUST 多阶段构建，使用唯一 Cargo.lock 和 SQLx 离线元数据，以 `cargo build --locked --release -p iam-cli` 构建。runtime MUST 仅包含二进制、必要库、CA 和非敏感配置，非 root 运行，采用 exec ENTRYPOINT；迁移内容变更必须触发重建。基础及生产镜像 MUST 固定版本，禁止依赖 latest。

#### Scenario: 无数据库构建
- **WHEN** 在没有生产凭证与可访问数据库的干净环境构建镜像
- **THEN** 离线构建成功，镜像无真实 .env 或凭证，以非 root 执行 serve/migrate/seed 子命令

### Requirement: Compose 依赖与持久化
仓库根目录 Compose MUST 统一编排 `postgres`、`migrate`、`seed`、`api`、`web-build` 与 `nginx`，数据库与前端静态产物 MUST 使用命名持久卷；`postgres` 配置健康检查，`migrate` 等待数据库健康，`seed` 等待迁移成功，`api` 等待迁移与初始化成功，`nginx` 等待 API 健康与前端静态资源构建完成。同镜像 MUST 运行迁移、初始化与 API 命令，使用独立迁移和运行账号；容器与存储卷 MUST 使用显式 `jade-*` 名称；生产数据库不得默认暴露公网端口。

#### Scenario: 从空卷启动
- **WHEN** 在仓库根目录执行 `make build` 与 `make start`（或等价的 compose build 与 up）
- **THEN** 数据库健康后完成一次性迁移与 `seed`，前端静态资源写入共享卷，API ready 后 Nginx 启动；重启不丢数据，迁移或 `seed` 失败时 API 与 Nginx 不启动

### Requirement: 前后端统一 Nginx 入口
Nginx MUST 直接使用官方 `nginx` 镜像作为独立容器，挂载前端构建产物与只读配置，不得将前端构建镜像改名为 Nginx 运行时。前端 MUST 由独立构建阶段产出静态资源并写入共享卷；Nginx MUST 提供静态前端与 SPA 回退、保留 `/api/` 前缀到 API 的反向代理，以及 `/health/` 健康探针代理，并通过 `WEB_PORT`（默认 `8088`，绑定本机回环）统一提供前端与 API 访问。API MUST 保留本机回环直连端口用于调试。

#### Scenario: 统一入口访问前端与 API
- **GIVEN** 数据库、迁移、初始化、API 与前端构建均已完成
- **WHEN** 访问 Nginx 入口的 `/`、`/api/v1/...` 与 `/health/ready`
- **THEN** `/` 返回前端静态应用并支持前端路由回退，`/api/` 保留原始前缀转发到 API，`/health/ready` 转发到 API 就绪探针

#### Scenario: API 重建后继续解析
- **GIVEN** API 容器已重建并可能获得新的容器地址
- **WHEN** 客户端通过 Nginx 请求 `/api/`
- **THEN** Nginx 通过 Docker 内置 DNS 动态解析并转发到当前 API 容器

### Requirement: 根目录一键构建与启停
仓库根目录 MUST 提供 `README.md`、`Makefile`、`compose.yaml`、`.env.example` 与本地环境生成脚本。`Makefile` MUST 提供 `make build`、`make start`、`make stop` 一键目标；`make start` 首次运行 MUST 自动生成权限 `0600` 的本地 `.env` 且不覆盖已有文件；`make stop` MUST 停止并移除容器但保留命名数据卷；根目录 `README.md` MUST 只包含项目功能与快速启动说明。

#### Scenario: 首次一键启动
- **GIVEN** 干净检出且不存在本地 `.env`
- **WHEN** 执行 `make start`
- **THEN** 自动生成本地 `.env`，构建前后端镜像与静态资源，启动 PostgreSQL、迁移、初始化、API 与 Nginx，并保留数据库卷供后续启动复用

#### Scenario: 一键停止保留数据
- **GIVEN** 全部服务已启动并写入数据
- **WHEN** 执行 `make stop`
- **THEN** 容器与网络被移除，`jade-postgres-data` 与 `jade-web-dist` 存储卷保留，再次执行 `make start` 可复用已有数据库数据

### Requirement: 运行时安全配置与关闭
部署 MUST 通过只读配置、环境或 Secret 注入配置，当前单实例显式配置 worker，由部署保证唯一、先停旧实例再启动新实例以及安全重启时钟，不使用应用数据库锁或续租。生产 MUST 配置 HTTPS、资源限制、日志轮转和健康检查。stop_grace_period MUST 大于应用关闭期限。

#### Scenario: 信号与单实例重启
- **WHEN** 对非 root 容器发送 SIGTERM 后重建同 worker 容器
- **THEN** Rust 进程收到信号并有界退出，启动前由部署确认旧进程已退出且首次发号时钟晚于上次最后发号时间；应用不承诺跨重启回拨检测

### Requirement: 可重复开发与验收
工程 MUST 提供 README、配置样例和 Makefile 或 justfile，覆盖 fmt、clippy、test、locked build、SQLx prepare/check、Compose 与备份恢复命令。P0 MUST 以单元测试、HTTP 服务测试和真实 PostgreSQL 集成测试验收；不得用内存数据库替代或将缺数据库当成通过。

#### Scenario: 完整验收命令
- **WHEN** 开发者按文档从干净环境运行检查
- **THEN** 可执行 `cargo fmt --check`、`cargo clippy --workspace --all-targets --all-features -- -D warnings`、`cargo test --workspace`、`cargo build --workspace --locked` 和迁移后 `cargo sqlx prepare --workspace --check`，结果不依赖生产凭证；缺测试数据库明确失败并给出启动指引

#### Scenario: 备份恢复与发布证据
- **WHEN** 在隔离数据库完成备份、恢复、迁移与权限验证
- **THEN** 文档记录可复现步骤、结果与失败阻断条件，CI/CD 平台集成可后续接入但不影响 P0 手动执行完整门禁
