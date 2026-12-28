# workspace-architecture Specification

## Purpose

为多租户 API 提供可复用、可测试的模块化单体工程边界，使基础设施独立于 IAM 业务演进。通过统一构建、明确依赖方向和请求状态隔离，避免循环依赖和跨模块数据访问扩散。

## Requirements

### Requirement: 统一 Workspace 构建
工程 MUST 以 virtual Workspace 管理 `crates/*` 和 `api`，统一 package 元信息、依赖及 lint，使用 Rust stable edition 2024、兼容 resolver、项目名前缀包名及唯一提交的 Cargo.lock。

#### Scenario: 从干净检出构建
- **WHEN** 开发者执行 Workspace locked 构建
- **THEN** 全部成员成功编译，唯一可运行服务二进制为 `api-server`，无循环依赖且无需生产凭证

### Requirement: 业务与基础设施边界
工程 MUST 将 IAM 业务集中于 `api/src/` 单一 library；`crates/` 只容纳 cli、config、core、database、observability、http。通用 http 不得反向依赖 api；core 不得依赖其他项目 crate。模块内部 MUST 隔离领域、服务、仓储、DTO、Handler 和路由职责，领域不依赖 HTTP 或数据库框架。

#### Scenario: 检查依赖及模块可见性
- **WHEN** 检查 Cargo 依赖图与模块公开接口
- **THEN** 不存在每业务模块独立 Cargo.toml、跨模块公开 repository 或 cli 内业务规则；业务模块只经必要服务接口协作

### Requirement: 可独立装配与请求状态隔离
应用 MUST 允许不启动 TCP Server 的服务装配和路由测试；共享状态仅存放服务依赖，不得存放当前请求身份。数据库连接池 MUST 可共享而不以全局互斥锁串行化请求。

#### Scenario: 并行请求使用不同身份
- **WHEN** 同一路由实例并发处理两个不同租户的测试请求
- **THEN** 请求上下文互不覆盖，业务路由测试无需调用 CLI 或真实网络监听
