# Proposal

## Why

Phase 01 只交付了安全与运行底座，生产迁移中尚无用户和凭据实体，用户 CRUD 与凭据管理也保持关闭。现在需要建立全局用户模型，并将可验证的用户凭据与用户资料彻底分离，为后续认证、租户成员和权限能力提供稳定、可审计的数据边界。

## What Changes

- 新增全局 `users` 模型与平台管理 API，支持创建、列表、详情、三态 PATCH 更新以及启用/停用；用户名和邮箱规范化后保持全局唯一，不保存任何凭据材料，不提供硬删除。
- 新增独立的 `user_credentials` 实体与表，以 `(user_id, credential_type)` 唯一约束关联用户，当前仅支持 `password` 类型；只保存带随机盐的 Argon2id PHC 验证器，不保存或回显明文及可逆密文。
- 在 `/api/v1/users` 下提供用户与凭据管理端点：凭据支持元数据读取、设置/轮换和撤销；所有新路由显式声明 `Platform` 策略及独立权限名，生产环境沿用默认拒绝，直到认证能力另行启用。
- 业务实现采用模块化单体：`api/src/user` 与新增的 `api/src/credential` 是独立垂直模块，默认按需使用 `mod.rs`、`domain.rs`、`service.rs`、`repository.rs`、`dto.rs`、`handler.rs`、`router.rs`、`error.rs`，职责增长后可在模块内升级为 `domain/`、`app/`、`infrastructure/`、`http/` 子目录；不得创建空层，模块间只通过公开服务接口交互，事务内共享同一 SQLx 连接。
- `crates/` 不进入任何 IAM 业务规则：复用 `core::SnowflakeId`，`http` 仅补充通用错误/提取器机制且不依赖 `api`；可信平台主体与上下文只在 `api` 的受信装配边界构造。
- 新增可逆数据库迁移、数据库约束、OpenAPI 契约、SQLx 离线元数据、文档与真实 PostgreSQL/HTTP/并发/审计测试。
- 更新既有阶段限定条款，允许已文档化的平台用户与凭据管理 API 和全局业务表进入生产迁移。

不在本次范围：登录、会话、Token 签发与验证、自助修改密码、密码找回、MFA、Passkey、TOTP、API Key、租户成员、角色权限以及用户硬删除。

## Capabilities

### New Capabilities

- `user-management`: 全局用户数据模型、唯一性、生命周期、平台管理 API 与审计行为。
- `user-credentials`: 独立凭据存储、Argon2id 验证器安全、凭据设置/轮换/撤销与并发一致性。

### Modified Capabilities

- `api-contracts`: 移除“仅开放健康检查、不提前开放 IAM CRUD”的阶段限制，允许与 OpenAPI 一致的平台用户及凭据管理端点。
- `database-isolation`: 允许全局 `users` 与 `user_credentials` 生产表，同时保留租户表约束、平台独立授权和正 Snowflake 主键要求。

## Impact

- 代码：`api/src/user`、新增 `api/src/credential`、`api/src/state.rs`、`api/src/router.rs`、`api/src/lib.rs`；`crates/http` 仅做无业务语义的通用能力补充。
- 数据库：新增 `users`、`user_credentials` 表及反向迁移，运行账号获得所需最小 DML 权限；不修改已发布迁移。
- 接口与文档：新增 OpenAPI paths/schemas、模块错误码、路由权限常量和用户/凭据文档；不新增可信身份 HTTP Header，只信任认证中间件构造的上下文。
- 依赖：仅增加实现 password 验证器生成与校验所需的成熟密码学依赖，具体版本在实施时由 `Cargo.lock` 固定。
- 兼容性：不改变现有健康端点或已归档 Phase 01 规格；既有 `DenyAll` 安全后端在新认证能力实现前继续保护所有新路由。
