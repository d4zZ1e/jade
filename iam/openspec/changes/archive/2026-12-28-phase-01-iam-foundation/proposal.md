# Proposal

## Why

当前仓库仅有 edition 2024 的单 package 占位代码，尚不能承载可测试、可部署且具有可靠租户边界的 IAM API。需要在业务开发前落实用户提供的 Phase 01 需求的全部 P0 约束，防止身份伪造、跨租户访问、重复发号和部署流程缺口进入后续业务。

## What Changes

- 将根 package 调整为 virtual Cargo Workspace，建立六个基础设施/CLI crates 和根目录单一 `iam-api` library；保留现有用户改动，迁移占位入口前核对差异。
- 引入 clap 命令体系、Figment 分层配置及校验、可独立测试的 AppState 装配、健康检查及限时优雅关闭。
- 建立统一 Snowflake ID 类型、现有库并发发号与单实例部署约定，所有对外 ID 使用十进制字符串。
- 建立 PostgreSQL/SQLx 连接池、事务、租户隔离 fixture、独立迁移账号、迁移/回滚/Seed 流程与离线查询元数据。
- 建立请求级可信上下文、显式路由安全分类、默认拒绝的认证授权接口及统一中间件链。
- 建立 RFC 9457 错误响应、DTO/分页/PATCH 三态规则、OpenAPI 3.1、结构化脱敏日志与持久化审计接口。
- 提供非 root 多阶段 Docker 镜像、Compose 迁移门禁、真实 PostgreSQL 集成测试、开发命令与恢复手册。
- 仅交付 P0 工程闭环；不实现用户/租户/角色/权限 CRUD、Token 生命周期、SSO、Redis、RLS、Metrics 或 CI/CD 平台集成。自动化验收命令属于 P0，托管 CI 流水线属于 P1。

## Capabilities

### New Capabilities

- `workspace-architecture`：Workspace、业务模块边界、共享状态及可测试装配约束。
- `configuration-lifecycle`：分层配置、clap 命令、启动、健康检查及关闭行为。
- `snowflake-identifiers`：ID 格式、发号互斥、时钟异常及重启安全。
- `database-isolation`：连接池、显式 SQL、事务、租户隔离及数据库权限。
- `database-migrations`：SQLx 迁移、回滚、Seed、发布门禁及恢复。
- `request-security`：可信上下文、路由安全声明、中间件及流量保护。
- `api-contracts`：统一响应、错误、DTO、分页及 OpenAPI 契约。
- `observability-audit`：结构化日志、脱敏、安全日志与审计持久化。
- `container-delivery`：镜像、Compose、真实数据库测试及交付验收。

### Modified Capabilities

无。当前 `openspec/specs/` 尚无已发布规格。

## Impact

实施将替换根 `Cargo.toml` 的单 package 结构并更新唯一 `Cargo.lock`，新增 `crates/`、`api/`、`migrations/`、`seeds/`、`.sqlx/`、`configs/`、`docs/` 及部署文件。现有 `src/lib.rs`、`src/main.rs` 有用户未提交改动，实施前必须逐项核对再迁移；目前未发现可用业务 API 或需兼容的数据 schema。

依赖采用用户要求的 Rust stable、axum、tokio、SQLx/PostgreSQL、thiserror、serde、tower、tracing、Figment、clap；时间统一选择 chrono。具体兼容版本、TLS features 与容器标签在实施中验证并锁定，不在规划中声称已验证。生产增加 PostgreSQL、独立迁移/运行凭证、唯一 worker_id与 HTTPS 终止配置要求。

本提案定义规划基线，实现进度和验收证据以 tasks.md 及 docs/verification.md 为准；原始 123 个需求编号及优先级保持不变，通过设计中的映射与任务验收追踪全部 84 个 P0。

2026-12-28 范围调整：当前仅单实例，移除 worker 数据库锁、持久化区间及续租；由部署保证 worker 唯一与安全重启时钟，不再承诺跨重启时钟回拨自动保护，详见更新后的设计与 snowflake-identifiers 规格。
