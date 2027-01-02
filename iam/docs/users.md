# 用户模型与平台管理

用户是全局身份，不归属任何租户。`users` 表只保存个人资料，不包含密码、哈希、Token 或其他凭据材料：

- `id`：正 Snowflake `BIGINT` 主键，由共享 `SnowflakeGenerator` 生成，API 使用十进制字符串。
- `username`：去除首尾空白并转为 ASCII 小写后全局唯一；长度 3～32，首字符为字母或数字，后续仅允许小写字母、数字、`.`、`_`、`-`，创建后不可修改。
- `email`：去除首尾空白并转为 ASCII 小写后全局唯一，长度 5～254，校验本地部分、域名标签与顶级域。
- `display_name`：可空；提供值时去除首尾空白，长度 1～100 字符。
- `status`：仅允许 `active` 或 `disabled`，新用户默认为 `active`。
- `created_at`/`updated_at`：UTC 时间；业务更新明确写入新的 `updated_at`。

数据库以 `users_id_positive`、`users_username_format`、`users_email_format`、`users_display_name_format`、`users_status_valid` 校验输入，以 `users_username_key`、`users_email_key` 保证规范化唯一性。运行账号只能 SELECT/INSERT，并仅可 UPDATE `email`、`display_name`、`status`、`updated_at`；不授予用户 DELETE 权限，应用也不注册用户 DELETE 路由。

## 服务接口

`iam_api::UserService` 公开以下应用接口，返回领域 `User` 或稳定的 `UserError`，不返回 SQL Row、HTTP Response 或 repository：

- `create(NewUser, AuditActor) -> Result<User, UserError>`
- `list(UserFilter, PageRequest) -> Result<(Vec<User>, Pagination), UserError>`
- `get(SnowflakeId) -> Result<User, UserError>`
- `update(SnowflakeId, UserChanges, AuditActor) -> Result<User, UserError>`

`UserChanges.email` 表示缺失或新值；`display_name: Option<Option<String>>` 保留缺失、显式清空和新值三态；`status` 为缺失或目标状态。邮箱显式 `null`、未知字段和非法状态在持久化前拒绝。列表只允许 `username`、`email`、`status`、`created_at`、`updated_at`、`id` 排序，默认并始终追加 `id` 保持稳定次序；分页上限与现有 HTTP 契约一致。跨模块事务所需的 `lock_existing`（`FOR UPDATE`）与规范化 username 查询位于 crate 内 `user::tx`，仅由凭据、成员、角色与认证用例在既有事务或连接上调用。模块按 `domain/`（模型、校验、`UserRepository`）、`service/`（`UserService`）、`infrastructure/`（SQLx 仓库与事务片段）、`http/`（DTO、Handler、Router、错误映射）四层组织。

## 事务与审计

创建、更新和启停成功后，用户 SQL 与 `AuditService::record_success` 复用同一 `PgConnection`/事务并一起提交；审计失败必须回滚业务变更。失败操作在回滚后通过独立事务写入失败审计，失败原因仅使用固定白名单枚举。审计 payload 只保留 `status` 等白名单标量，以及事件自身的 `resource_id`/动作，不写入 username、email、display_name 或任何凭据。

可信操作者信息由 Handler 从中间件构造的已验证 `RequestContext` 提取；DTO、查询参数或客户端 Header 不能创建主体。生产 `build_router` 通过 `JwtSecurityBackend` 验证 Access Token，用户管理路由还要求 active 平台角色资格，并由 `casbin-rs` 在 `platform` 域按 active 角色的显式权限并集执行 allow-only 决策；仅持登录 Access Token 返回 403，详见 [统一授权体系](authorization.md)、[身份认证](authentication.md) 与 [HTTP 安全机制](http-security.md)。

## HTTP 边界

全部端点位于 `/api/v1/users` 并使用 `Platform` 策略：

- `POST /api/v1/users`：`platform:user:create`
- `PATCH /api/v1/users/{user_id}`：`platform:user:update`
- `GET /api/v1/users`、`GET /api/v1/users/{user_id}`：`platform:user:read`

创建返回 200 与 `Location`；列表返回分页 envelope；`PATCH /api/v1/users/{user_id}` 仅接受 `email`、`display_name`、`status`。不存在用户硬删除路径，对用户资源发送 DELETE 返回 405 且保留用户及其凭据。错误使用 `USER.NOT_FOUND`、`USER.USERNAME_CONFLICT`、`USER.EMAIL_CONFLICT`、`USER.VALIDATION_FAILED` 等稳定 统一错误信封 code。

平台用户角色分配使用独立端点 `GET /api/v1/platform/users/{user_id}/roles` 与 `PUT`/`DELETE /api/v1/platform/users/{user_id}/roles/{role_id}`，分别要求 `platform:role:read` 与 `platform:role:assign`；只允许 active 全局用户和 active 平台域角色，不产生成员关系或 `TenantContext`。详见 [统一授权体系](authorization.md)。

相关实现位于 `api/src/user/`，测试位于 `api/tests/users.rs`、`api/tests/http_api.rs`；凭据持久化与生命周期见 [凭据管理](credentials.md)，权限模型与错误语义见 [统一授权体系](authorization.md)。
