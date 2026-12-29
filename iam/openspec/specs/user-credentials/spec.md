# user-credentials Specification

## Purpose

独立持久化并管理用户凭据，将秘密验证器与用户资料彻底隔离；只保存带随机盐的不可逆 Argon2id 验证器，并保证明文、哈希、日志与审计之间的敏感边界不可跨越。

## Requirements

### Requirement: 独立凭据存储
`user_credentials` MUST 作为独立于 `users` 的实体持久化，具有正 Snowflake BIGINT 主键、指向 `users(id)` 的非空外键、credential_type、credential_hash、created_at 与 updated_at，并以 `(user_id, credential_type)` 唯一约束限制每个用户每种类型最多一条记录。当前仅支持 `password` 类型，删除仍有凭据的用户 MUST 被外键约束阻止。

#### Scenario: 独立表与外键约束
- **WHEN** 在真实 PostgreSQL 中直接写入非正主键、未知 credential_type、不存在的 user_id、重复 `(user_id, credential_type)`，或删除仍有凭据的用户
- **THEN** CHECK、唯一约束或外键拒绝写入，合法凭据可独立存储且 users 表不存在凭据列

### Requirement: 密码验证器与敏感信息保护
原始 password 只可存在于请求处理边界，长度 MUST 为 12～128 个 UTF-8 字节且不得裁剪或规范化；服务 MUST 在写入前生成带独立随机盐的 Argon2id PHC 验证器，只持久化不可逆 credential_hash。明文、可逆密文、验证器和敏感 Debug 输出 MUST NOT 出现在响应、日志、审计、错误或 Panic 内容中。

#### Scenario: 哈希往返与轮换
- **WHEN** 设置一个合法 password 并随后用相同 password 再次设置
- **THEN** 数据库中的 credential_hash 每次都是不同的 Argon2id PHC 字符串且不等于明文，正确 password 验证成功、错误 password 验证失败，响应和审计始终不含明文或哈希

#### Scenario: 非法与敏感哨兵输入
- **WHEN** 提交过短、过长或包含唯一敏感哨兵的 password，并覆盖成功、校验失败、冲突与 Panic 路径
- **THEN** 非法长度在哈希和数据库前返回带字段 errors 的 422，所有响应、日志、错误与审计均不包含哨兵值、明文或验证器

### Requirement: 平台凭据管理 API
系统 MUST 在 `/api/v1/users/{user_id}/credentials/password` 提供 GET、PUT 和 DELETE：GET 返回凭据元数据，PUT 创建或轮换凭据，DELETE 撤销凭据。响应 MUST 只包含 credential id、user_id、credential_type、created_at 与 updated_at；创建返回 201、轮换返回 200、撤销返回 204，缺失用户或凭据返回 404。路由 MUST 声明 Platform 策略，并通过平台域 allow-only 授权：读取校验 `platform:credential:read`，写入与撤销校验 `platform:credential:write`，缺失显式授权即拒绝。

#### Scenario: 凭据管理完整生命周期
- **WHEN** 具有平台凭据管理权限的主体依次 PUT 新凭据、GET 元数据、PUT 轮换、DELETE 撤销并再次 GET
- **THEN** 状态码依次为 201、200、200、204、404，轮换保留同一 credential id，响应白名单不含任何 password 或 credential_hash

#### Scenario: 缺失与拒绝路径
- **WHEN** 请求不存在的用户、撤销不存在的凭据，或提交伪造身份、仅登录 Token 或缺少所需平台权限
- **THEN** 分别返回 404、404、401 或 403，不创建、修改或撤销任何凭据

### Requirement: 凭据写入原子性与并发一致性
凭据写入 MUST 在完成密码哈希后开启事务，并在同一 SQLx 连接内完成用户存在性验证、凭据写入和成功审计；任一环节失败 MUST 回滚全部业务变更，失败事件 MUST 在回滚后独立持久化。并发设置同一用户同类型凭据 MUST 串行化或由唯一约束消解，最终至多存在一条记录且不得产生未审计的成功响应。

#### Scenario: 审计失败时回滚凭据
- **WHEN** 在真实 PostgreSQL 中使成功审计写入失败后创建或轮换凭据
- **THEN** 原凭据不存在或哈希保持不变并返回失败，回滚后的失败审计按独立事务持久化

#### Scenario: 并发设置同一凭据
- **WHEN** 两个并发 PUT 同时为同一用户设置 password 凭据
- **THEN** 最终只有一条 `(user_id, credential_type)` 记录，其验证器对应某个成功响应且与成功审计一致，不出现重复行或部分提交
