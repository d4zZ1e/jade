# Spec Delta

## MODIFIED Requirements

### Requirement: 密码验证器与敏感信息保护
原始密码只可存在于 HTTP 请求或显式可信 seed 命令的凭据处理边界，长度 MUST 为 12～128 个 UTF-8 字节且不得裁剪或规范化；服务 MUST 在写入前生成带独立随机盐的 Argon2id PHC 验证器，只持久化不可逆 credential_hash。明文、可逆密文、验证器和敏感 Debug 输出 MUST NOT 出现在响应、应用日志、审计、错误或 Panic 内容中。命令行秘密 MUST 不被复制到运行配置或迁移 SQL；操作说明 MUST 明确 shell 历史和进程参数的宿主可见性不属于应用输出脱敏保证。

#### Scenario: 哈希往返与轮换
- **WHEN** 设置一个合法密码并随后用相同密码再次设置
- **THEN** 数据库中的 credential_hash 每次都是不同的 Argon2id PHC 字符串且不等于明文，正确密码验证成功、错误密码验证失败，响应和审计始终不含明文或哈希

#### Scenario: 非法与敏感哨兵输入
- **WHEN** 提交过短、过长或包含唯一敏感哨兵的密码，并覆盖成功、校验失败、冲突与 Panic 路径
- **THEN** HTTP 非法长度在哈希和数据库前返回带字段 errors 的 422，seed 非法长度在业务副作用前非零退出；所有应用响应、日志、错误与审计均不包含哨兵值、明文或验证器

## ADDED Requirements

### Requirement: 可信 seed 初始化初始管理员凭据
可信命令 seed MUST 支持可选 --initial-admin-password 参数，仅为 SQL 已创建的 active platform.admin 设置缺失的 password 类型凭据；MUST 不创建或修改用户资料、恢复 disabled 用户、选择其他用户或恢复平台角色分配。裸 seed MUST 不写凭据。已有同类型凭据时 MUST 返回已存在并保留原 ID、哈希及时间，不校验输入与现有密码相同，也不新增成功审计。

#### Scenario: 首次命令初始化
- **WHEN** 完整迁移后初始用户 active 且没有密码凭据，部署人员提供合法命令行密码执行 seed
- **THEN** user_credentials 新增一条合法 Snowflake ID 记录，存储独立随机盐 PHC 验证器；正常配置服务后原始密码可用于登录，错误密码被拒绝

#### Scenario: 已有凭据不被轮换
- **WHEN** 初始用户已有密码凭据，再次提供相同或不同的合法密码执行初始化
- **THEN** 命令成功报告已存在，凭据 ID、哈希、created_at、updated_at 和成功凭据审计数量不变

#### Scenario: 缺失或停用目标
- **WHEN** 初始用户不存在或已经 disabled，命令携带初始化密码执行
- **THEN** 命令非零退出并返回稳定脱敏原因，不创建用户、不启用用户、不写凭据；已独立提交的目录同步不承诺回滚

#### Scenario: 明确重新创建已撤销凭据
- **WHEN** 凭据已被撤销后先执行裸 seed，再显式带密码执行 seed
- **THEN** 裸 seed 不恢复凭据；显式命令将该次提供的密码作为新的初始化输入创建缺失凭据及成功审计，但不恢复已撤销的平台角色分配

### Requirement: seed 凭据写入原子性与并发
seed 凭据初始化 MUST 在事务前完成密码校验及哈希；在同一事务锁定并重新校验初始用户、检查现有凭据、写入缺失凭据及 system 成功审计。任一失败 MUST 回滚本次凭据写入，失败审计 MUST 在回滚后独立记录。并发调用 MUST 通过用户行锁及唯一约束收敛，MUST 不将整个 seed 各已提交目录同步阶段宣称为同一事务。

#### Scenario: 并发初始化同一用户
- **WHEN** 两个使用不同 worker_id 的 seed 同时提供不同合法密码初始化同一缺失凭据
- **THEN** 只有一个创建成功并写一条 credential.set system 成功事件，另一个返回已存在；最终凭据对应获胜输入且不被第二个调用覆盖

#### Scenario: 成功审计失败
- **WHEN** 密码凭据已写入但同事务成功审计失败
- **THEN** 本次凭据写入回滚、命令非零退出，回滚后独立记录脱敏 system 失败事件，不报告设置成功
