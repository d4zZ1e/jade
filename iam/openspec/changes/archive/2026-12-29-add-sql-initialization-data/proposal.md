# Proposal

## Why

当前结构迁移完成后没有初始租户与管理账号，资源、权限和系统角色还依赖额外运行 seed。需要以 migrations/ 下的正式 SQL 数据迁移准备主体和授权，再由可信 seed 使用命令行密码初始化管理员凭据，闭合首次部署与登录流程。

## What Changes

- 新增 migrations/202612290002_initial_iam_data.sql（实施时如版本占用则顺延），作为正式、单次、事务化数据迁移，由现有 SQLx Migrator 随 migrate up 自动执行，不新增 bootstrap 子命令或初始化配置节。
- 空业务库写入 active 初始租户 default、active 全局用户 platform.admin、完整资源/权限目录、平台及初始租户系统角色、明确权限授予和初始用户的 platform_admin 分配。
- 初始用户邮箱使用 platform.admin@iam.invalid 作为非投递占位资料；SQL 不创建凭据、不保存密码或验证器。扩展 seed --initial-admin-password <password>，仅为 SQL 已创建且 active 的 platform.admin 创建缺失密码凭据；使用现有 Argon2id 随机盐不可逆哈希，存入 user_credentials，已有凭据幂等跳过而不轮换。
- 无参数 seed 继续同步目录及角色，不创建凭据；凭据写入与 system 成功审计同事务，失败独立记录审计。初始化失败不承诺撤销已提交的目录同步阶段，不创建用户或恢复禁用账号，不因设置密码恢复已撤销的平台角色分配。
- 初始用户不自动成为租户成员、不自动分配租户管理员身份；既有平台/租户域隔离规则保持不变。
- 资源、权限与系统角色使用与当前代码声明一致的版本化 SQL 快照，不扩展现有 HTTP 接口或权限目录；兼容既有 seed 数据时保留已有目录 ID，身份或安全语义冲突则整体失败，不接管已有同名用户或租户。
- 使用一次性预分配并冻结的合法 Snowflake ID，不在 SQL 中重写发号算法；运行 migrate 无需 worker、JWT 密钥或初始化秘密。
- 实际新增数据及 system 成功审计同事务提交；SQL 迁移失败通过迁移任务的非零退出及脱敏部署日志记录，不模拟管理 API 的独立失败审计事务。
- **BREAKING**：完成全部迁移后的数据库不再是空业务库；初始化为不可逆数据迁移，自动 down 不得跨越该版本，恢复使用迁移前备份或经评审的前向修复。现有空库计数与全量 down/up 测试必须调整。

## Capabilities

### New Capabilities

- `iam-initialization`: 初始 IAM 生产数据集合、SQL 与 seed 的凭据边界、首次冲突、标识、域隔离与后续同步兼容行为。

### Modified Capabilities

- `database-migrations`: 首次生产数据随版本化 SQL 迁移执行，依靠唯一 SQLx 元数据实现单次执行与不可逆边界。
- `authorization-catalog`: 明确版本化 SQL 数据迁移是可信目录来源，约束其与运行期代码目录一致。
- `observability-audit`: 区分业务服务和 SQL 数据迁移的失败记录，保留成功审计原子性及敏感白名单。
- `authorization-administration`: SQL 初始化授权适用迁移级失败记录，现有管理 API 独立失败审计保持不变。
- `configuration-lifecycle`: 扩充 seed 可选密码参数及脱敏解析，保留 worker 配置和无需 JWT 的边界。
- `user-credentials`: 允许可信 seed 接收命令行密码，提供只创建缺失凭据的原子、可审计、并发幂等入口。

## Impact

- migrations/：只新增正式数据迁移，不修改已发布文件，不增加永久表、第二套版本表或 bootstrap_state。
- crates/database：复用嵌入式 Migrator、默认锁与不可逆回滚保护，增加数据迁移及恢复测试。
- api/src/credential/、crates/cli：增加可信凭据初始化方法与 seed 参数，复用 SecretString、哈希、发号器和审计；允许 iam-cli 引用已有 workspace secrecy，不新增第三方库或通用初始化框架。
- 现有目录、角色和 HTTP API：保持已注册权限集合与路由不变，新增 SQL 快照对照、登录及域隔离验证。
- crates/cli/tests/seed.rs 与数据库/业务测试：适配默认数据、历史迁移 fixture 和计数基线，保留原有失败审计及安全约束覆盖。
- README、seeds 与数据库/授权/凭据/配置/恢复/验收文档：记录 migrate → seed 初始化密码 → serve、命令行秘密边界及不可逆恢复流程。
