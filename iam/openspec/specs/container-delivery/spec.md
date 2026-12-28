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
Compose MUST 包含 postgres、migrate、api，数据库配置持久卷及健康检查；migrate 等待数据库健康，api 等待迁移成功。同镜像运行各命令，使用独立迁移和运行账号；生产数据库不得默认暴露公网端口。

#### Scenario: 从空卷启动
- **WHEN** 执行 compose build 和 up
- **THEN** 数据库健康后完成一次性迁移，随后 API ready；重启不丢数据，迁移失败时 API 不启动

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
