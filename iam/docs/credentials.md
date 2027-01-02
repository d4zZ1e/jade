# 凭据管理

用户凭据独立持久化于 `user_credentials`，与 `users` 个人资料彻底分离。当前只支持 `password` 类型：

- `id`：正 Snowflake `BIGINT` 主键。
- `user_id`：非空外键指向 `users(id)`，`ON DELETE RESTRICT` 阻止删除仍有凭据的用户。
- `credential_type`：数据库 CHECK 与 API 枚举仅允许 `password`。
- `credential_hash`：只保存 `$argon2id$` 开头的 Argon2id v19 PHC 验证器；数据库拒绝其他格式。
- `created_at`/`updated_at`：UTC 时间；轮换保留原 `id` 和 `created_at`，只替换验证器并更新 `updated_at`。
- `UNIQUE(user_id, credential_type)` 保证每个用户每种凭据最多一行。

`users` 表不存在凭据列，`tenant_id` 也不存在于这两张全局表。运行账号对凭据表有 SELECT/INSERT/DELETE，并仅可 UPDATE `credential_hash`、`updated_at`；运行账号没有 DDL 权限。

## 密码与验证器

密码输入在请求边界进入 `secrecy::SecretString`，DTO 只有只写字段，不派生 Serialize 或包含明文的 Debug 输出。长度按原始 UTF-8 字节计算为 12～128，不 trim、不折叠大小写或执行 Unicode 规范化。非法长度在哈希和数据库操作前返回 `CREDENTIAL.VALIDATION_FAILED`，响应只含简短 message，字段校验明细仅写入 request_id 关联日志。

设置或轮换时，服务在数据库事务之外通过 `tokio::task::spawn_blocking` 调用 RustCrypto `argon2` 默认 Argon2id v19 配置，使用操作系统随机源为每次操作生成独立盐并输出 PHC 字符串。`SecretString` 移入阻塞任务，离开作用域后清零；验证器以普通不可逆字符串仅在内部持久化。响应、日志、错误、Panic payload 与审计都不包含明文、验证器或盐，也不持久化可逆密文。内部记录不实现 Serialize，自定义 Debug 将验证器显示为 `[REDACTED]`。

## 服务与生命周期

读写职责分离：`iam_api::CredentialService` 提供只读与验证入口，`iam_api::CredentialUseCases`（实现位于 `api/src/credential/service/use_cases.rs`）提供跨模块写用例；`domain/` 定义凭据模型与 `CredentialRepository`，模块内 SQL 通过 `infrastructure/repository.rs` 与 crate 内 `credential::tx` 暴露：

- `get_password_metadata(user_id) -> Result<CredentialMetadata, CredentialError>`
- `verify_password(user_id, SecretString) -> Result<Option<bool>, CredentialError>`：凭据验证入口，`None` 表示无凭据，不注册 HTTP 路由。
- `verify_login_password(eligible_user_id, SecretString) -> Result<bool, CredentialError>`：仅 crate 内认证服务使用；eligible 用户验证真实 Argon2 PHC，未知、停用或缺凭据路径验证固定 dummy PHC，再在 `spawn_blocking` 返回结果，避免通过响应或主要计算成本区分账号状态。
- `CredentialUseCases::set_password(user_id, SecretString, AuditActor) -> Result<(CredentialMetadata, bool), CredentialError>`：第二项表示创建（`true`）或轮换（`false`）。
- `CredentialUseCases::revoke_password(user_id, AuditActor) -> Result<(), CredentialError>`

设置流程先在事务外完成长度校验和哈希，再由 `CredentialUseCases` 开启事务并通过 `user::tx::lock_existing` 锁定用户行；同一用户的并发设置因此串行化，`UNIQUE(user_id, credential_type)` 是数据库最终防线。存在记录时原地轮换并保留 id，不存在时生成新 Snowflake id 插入。凭据写入、`credential::tx` 事务片段与成功审计共享同一 SQLx 连接/事务；任一步失败全部回滚，随后以独立事务写入失败审计。审计只保留动作、资源 id、用户 id 的 `code` 标量与 `created`/`rotated`/`revoked`/`failed` 等 status，不包含明文字段或验证器。凭据基础设施适配位于 `api/src/credential/infrastructure/`（`password.rs` 负责 Argon2id 哈希与验证），整体按 `domain/`、`service/`、`infrastructure/`、`http/` 四层组织。

撤销在事务中删除凭据行并写入成功审计；用户不存在或凭据不存在均返回 `CREDENTIAL.NOT_FOUND`。停用用户不会删除或修改凭据；用户无硬删除，清理凭据只能通过显式撤销。凭据模块自身不实现登录、会话、Token、自助改密或找回流程；账号密码登录由 `api/src/auth/` 编排并复用上述内部验证入口，凭据哈希不出现在登录响应、日志或错误中。完整流程与无状态 Token 边界见 [身份认证](authentication.md)。

## HTTP 与权限

`/api/v1/users/{user_id}/credentials/password` 提供：

- `GET`：返回 `id`、`user_id`、`credential_type`、`created_at`、`updated_at` 五项元数据，要求 `Platform` + `platform:credential:read`。
- `PUT`：创建返回 200，轮换返回 200，要求 `Platform` + `platform:credential:write`。
- `DELETE`：成功返回 200 统一成功信封（data 为 null），要求 `Platform` + `platform:credential:write`。

请求体仅接受 `password` 字段；未知字段或缺失字段返回 400，非法长度返回 422，缺失用户或凭据返回 404。所有响应和 统一错误信封 都不回显密码或 credential_hash。生产 `build_router` 使用 `JwtSecurityBackend` 验证 Access Token，凭据管理路由要求 active 平台角色资格，并由 `casbin-rs` 在 `platform` 域以 `platform:credential:read` / `platform:credential:write` 执行 allow-only 授权；仅持登录 Access Token 或没有显式角色授权仍返回 403，不因能登录而获得凭据管理权限。密码字段不能作为 Bearer Token 或 query Token 使用。

实现位于 `api/src/credential/`，真实 PostgreSQL 与敏感哨兵测试位于 `api/tests/credentials.rs`、`api/tests/http_api.rs`；完整权限模型见 [统一授权体系](authorization.md)。

## 可信 seed 的初始凭据

`CredentialUseCases::initialize_initial_admin_password(SecretString) -> Result<(CredentialMetadata, bool), CredentialError>` 是本地可信入口，不注册 HTTP 路由，不接受任意 user_id 或 actor。命令为 `api-server seed --initial-admin-password <PASSWORD>`，与 `--platform-admin-user-id` 互斥，要求完整迁移及独立 worker，无需 JWT。裸 seed 不写凭据。

目标为已存在且 active 的 platform.admin；事务前复用原始 UTF-8 长度校验、spawn_blocking 与独立随机盐 Argon2id PHC，事务内锁定并重新检查用户、检查已有密码凭据，只在缺失时插入。已有时返回原 metadata 和 false，不比较输入与原密码，也不更改哈希/ID/时间/成功审计。并发调用通过用户锁和唯一约束仅创建一次。缺失或 disabled 用户返回固定脱敏错误，不创建、启用或恢复角色。

凭据及 credential.set system 成功事件同事务，失败回滚后独立记录 system 失败事件；此前 seed 目录/角色阶段已独立提交。撤销后显式带密码可重建缺失凭据，裸 seed 或 migrate up 不会重建；该流程不恢复平台分配或租户成员。轮换仍走已有设置流程。应用输出不含密码或 PHC，宿主进程参数和 shell 历史仍可能保存命令行值，应在受控终端临时提供。
