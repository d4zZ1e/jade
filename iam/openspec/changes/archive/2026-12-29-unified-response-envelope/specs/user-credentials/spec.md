# Spec Delta

## MODIFIED Requirements

### Requirement: 密码验证器与敏感信息保护
原始密码只可存在于 HTTP 请求或显式可信 seed 命令的凭据处理边界，长度 MUST 为 12～128 个 UTF-8 字节且不得裁剪或规范化；服务 MUST 在写入前生成带独立随机盐的 Argon2id PHC 验证器，只持久化不可逆 credential_hash。明文、可逆密文、验证器和敏感 Debug 输出 MUST NOT 出现在响应、应用日志、审计、错误或 Panic 内容中。命令行秘密 MUST 不被复制到运行配置或迁移 SQL；操作说明 MUST 明确 shell 历史和进程参数的宿主可见性不属于应用输出脱敏保证。

#### Scenario: 哈希往返与轮换
- **WHEN** 设置一个合法密码并随后用相同密码再次设置
- **THEN** 数据库中的 credential_hash 每次都是不同的 Argon2id PHC 字符串且不等于明文，正确密码验证成功、错误密码验证失败，响应和审计始终不含明文或哈希

#### Scenario: 非法与敏感哨兵输入
- **WHEN** 提交过短、过长或包含唯一敏感哨兵的密码，并覆盖成功、校验失败、冲突与 Panic 路径
- **THEN** HTTP 非法长度在哈希和数据库前返回统一 422 错误信封（`CREDENTIAL.VALIDATION_FAILED`、简短 message、`data:null`），字段校验明细仅写入带 request_id 的日志；seed 非法长度在业务副作用前非零退出；所有应用响应、日志、错误与审计均不包含哨兵值、明文或验证器

### Requirement: 平台凭据管理 API
系统 MUST 在 `/api/v1/users/{user_id}/credentials/password` 提供 GET、PUT 和 DELETE：GET 返回凭据元数据，PUT 创建或轮换凭据，DELETE 撤销凭据。响应 `data` 中的凭据元数据 MUST 只包含 credential id、user_id、credential_type、created_at 与 updated_at；GET、PUT 创建/轮换与 DELETE 撤销均返回 HTTP 200 统一成功信封，DELETE 的 `data` 为 `null`，缺失用户或凭据返回 404 统一错误信封。路由 MUST 声明 Platform 策略，并通过平台域 allow-only 授权：读取校验 `platform:credential:read`，写入与撤销校验 `platform:credential:write`，缺失显式授权即拒绝。

#### Scenario: 凭据管理完整生命周期
- **WHEN** 具有平台凭据管理权限的主体依次 PUT 新凭据、GET 元数据、PUT 轮换、DELETE 撤销并再次 GET
- **THEN** 状态码依次为 200、200、200、200、404，前四次为统一成功信封（DELETE 的 data 为 null），轮换保留同一 credential id，响应白名单不含任何 password 或 credential_hash

#### Scenario: 缺失与拒绝路径
- **WHEN** 请求不存在的用户、撤销不存在的凭据，或提交伪造身份、仅登录 Token 或缺少所需平台权限
- **THEN** 分别返回 404、404、401 或 403 统一错误响应信封，不创建、修改或撤销任何凭据
