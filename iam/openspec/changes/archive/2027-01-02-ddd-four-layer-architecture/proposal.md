# Proposal

## Why

`api/src/` 下各业务模块此前采用扁平文件配合共享 `api/src/application/` 的布局：领域模型、服务、仓储、HTTP 协议代码混在同一目录，跨模块用例集中在共享 application 目录。随着模块增多，职责边界与依赖方向不够直观，领域层与基础设施、HTTP 协议的边界也难以从目录结构上直接体现。需要将所有业务子模块统一为 DDD 经典四层布局，并让跨模块用例回到拥有它的模块内编排。

## What Changes

- 将 `api/src/` 下所有业务子模块按需组织为 `domain/`、`service/`、`infrastructure/`、`http/` 四层，不创建空目录。
- `domain/` 承载领域模型、校验、领域错误与 Repository trait 定义；`service/` 承载用例编排、事务边界、锁顺序与审计编排；`infrastructure/` 承载 SQLx Repository 实现、事务片段、密码哈希、JWT 编解码、限流与 Casbin 策略求值等基础设施适配；`http/` 承载 DTO、Handler、Router、HTTP 错误映射、权限声明与安全后端适配。
- 移除 `api/src/application/`，认证、凭据、成员与角色的跨模块用例分别归位到对应模块的 `service/`。
- 各模块 Repository 通过 `domain` 中的 trait 定义、`infrastructure` 中的实现与 crate 内 `tx` 片段协作；模块 `mod.rs` 仅声明子模块并导出必要接口。
- 保持现有 HTTP 路由、OpenAPI、错误码、响应信封、数据库 schema、迁移与事务语义不变；同步更新架构文档与 OpenSpec 主规格。

## Capabilities

### New Capabilities

### Modified Capabilities

- `workspace-architecture`: 将业务模块布局从扁平文件/共享 application 层调整为 DDD 经典四层，并明确各层职责与依赖方向。
- `database-isolation`: 将跨聚合事务编排归属从 `api/src/application/` 调整为拥有用例的模块 `service/`，保持单连接、行锁顺序、回滚与失败审计要求不变。

## Impact

- Rust 代码：移动 `api/src/` 下 `audit`、`auth`、`credential`、`health`、`member`、`overview`、`permission`、`resource`、`role`、`tenant`、`user` 模块文件到四层目录结构；移除 `api/src/application/`；调整模块导出与 `api/src/lib.rs`、`api/src/state.rs`。
- 数据库与 API：不新增或修改迁移，不改变 HTTP 路由、OpenAPI、错误码、响应信封或租户隔离行为。
- 文档与规格：更新 `README.md`、`docs/architecture.md`、模块文档、`docs/verification.md` 以及 OpenSpec 主规格。
