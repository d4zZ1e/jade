# Design

## Context

动机与范围见 proposal.md。现有 SQLx Migrator 负责 migrations/ 的嵌入、版本、校验、默认锁和事务；migrate_down 已在执行前检查整个范围是否可逆。现有六条历史迁移不修改。

当前代码声明 10 个资源、29 个权限，platform_admin/tenant_admin 模板分别列举 19/10 项权限。本变更将该版本已有定义固化为 SQL 初始数据，不扩展权限目录、角色模板或 HTTP 路由。

CredentialService 已使用 SecretString、12～128 原始 UTF-8 字节校验、随机盐 Argon2id PHC 与 spawn_blocking，但现有设置方法会轮换已有凭据且审计使用调用 actor，不能直接作为可信初始化方法。现有 seed 的目录同步、角色同步及可选平台角色分配各自提交事务。

## Goals / Non-Goals

**Goals:** SQL 创建初始主体与授权；显式 seed 根据命令行密码为初始管理员创建缺失凭据，保持事务审计、幂等和既有域隔离。

**Non-Goals:** 不新增 HTTP 端点、匿名密码初始化、密码重置、永久表、运行期配置节或通用 bootstrap 框架；不改写发号算法，也不自动建立租户成员资格。

## Decisions

### 1. 一个不可逆数据版本

新增 migrations/202612290002_initial_iam_data.sql，实施时如版本已占用则顺延，采用 SQLx up-only 数据迁移，不配空 down 文件。脚本不包含密码、哈希、psql 元命令或配置插值，不主动 COMMIT，由 SQLx 控制事务与成功记录。

只依靠 _sqlx_migrations 判断是否完成，不增加 bootstrap_state 或第二套版本表，不支持绕过 Migrator 手工重跑。SQL 内按 catalog → role 顺序获取现有目录/角色事务 advisory lock，协调可信 seed。正式升级先停写、备份，再由独立迁移账号执行 migrate up。

数据版本不可逆，现有 down 范围检查必须在任何副作用前拒绝跨界。未来更高可逆版本可以在该边界之上回退；恢复采用迁移前备份和匹配镜像，或前向修复，不删除已被业务引用的初始主体、共享目录或历史审计。

### 2. 固定主体与明确凭据边界

| 对象 | 初始结果 |
| --- | --- |
| 租户 | code = default，name = 默认租户，active |
| 全局用户 | username = platform.admin，email = platform.admin@iam.invalid，display_name = 平台管理员，active |
| 平台角色 | platform_admin，domain = platform，tenant_id = NULL，active、is_system = true |
| 初始租户角色 | tenant_admin，domain = tenant:<id>，active、is_system = true |
| 平台分配 | 初始用户 → platform_admin，沿用 system grantor 约定 |
| SQL 凭据/租户成员 | 不插入 user_credentials、tenant_members 或 tenant_member_roles |

SQL 快照使用现有 10 个资源、29 个权限和 19/10 项系统角色模板权限；数量只作为当前版本基线，验收仍须逐项对照定义与授权集合。占位邮箱不表示已验证或可投递，后续通过已有管理接口更新。初始用户不因平台角色获得租户成员资格或租户管理授权。

迁移本身无需 worker、JWT 或管理员密码。初始用户在显式 seed 设置凭据前不能登录，API ready 不代表已有可登录管理员。

### 3. seed 密码参数与可信凭据服务

扩展已有 SeedArgs，增加可选 --initial-admin-password <password>，使用现有 workspace secrecy 的 SecretString，不保存到 AppConfig、不设置默认值，不增加新子命令。它与 --platform-admin-user-id 互斥：前者只初始化固定 SQL 用户凭据，后者仍只负责为指定 active 用户分配平台角色，分开调用可以避免目标含义混淆。

CLI 在数据库连接和目录同步前完成密码长度和参数组合校验，按原始 UTF-8 字节计 12～128，不 trim。使用 try_parse 路径处理敏感参数错误，缺值、重复、错误位置、未知选项和相邻哨兵都不能通过 clap 默认错误渲染回显秘密；help 只显示占位用法。SeedArgs 不派生暴露秘密的 Debug，输出仅报告 created/already-exists 与白名单 ID。

增加 CredentialService::initialize_initial_admin_password(secret: SecretString) -> Result<(CredentialMetadata, bool), CredentialError>，不接受用户 ID、HTTP actor 或任意 username：
1. 复用现有密码验证规则和内部 UserService::find_by_normalized_username 查找 platform.admin；不创建用户。
2. 复用现有哈希实现，在事务前通过 spawn_blocking 生成随机盐 PHC；不直接复用会轮换密码的 set_password。
3. 事务内通过 UserService::lock_existing 锁定用户，重新确认 username 与 active 状态，再检查现有 password 类型凭据。
4. 已存在时返回原 metadata 和 false，不修改哈希、ID、时间或成功审计；不存在则使用现有 SnowflakeGenerator 插入并在同连接写 credential.set system 成功审计，提交后返回 true。
5. 失败回滚本凭据事务，之后独立写固定原因的 system 失败审计；审计不可写时非零退出并保留脱敏告警，不伪报成功。

既有用户行锁与唯一约束使并发两个初始化只有一个创建，另一个跳过；哈希在锁外，避免占用事务执行 CPU 工作。合法密码在已存在路径仍须通过输入校验，但不与当前凭据做相等验证。用户缺失/disabled 时拒绝，不恢复角色或用户状态。

保持现有 seed 的分阶段事务：先验证 schema/worker 和输入，再同步目录、系统角色，最后可选凭据初始化。凭据失败不承诺撤销前面已经提交的目录同步。裸 seed 不写凭据；凭据撤销后，显式带密码再次初始化属于新的可信写入，可以重建缺失凭据；裸 seed 或 migrate up 不会自动恢复。平台角色分配被撤销后，设置密码也不会重新分配。

不新增密码算法、错误包装或泛化服务 trait。返回复用 CredentialMetadata 与 bool，错误复用 CredentialError 的脱敏类别；只在必要时扩充现有错误变体，不引入新框架或字符串 newtype。

### 4. SQL 数据、旧库兼容与标识

SQL 使用明确 VALUES/CTE 或 ON COMMIT DROP 临时清单，顺序为安全预检查 → 缺失资源/权限 → 初始租户/用户 → 系统角色/明确模板授权 → 平台用户分配 → system 审计。新增关系按 code JOIN 已有对象的真实 ID，不假设历史 seed 使用当前候选 ID。

初始 tenant code、username/email 任一已存在就失败，不以 ON CONFLICT DO UPDATE 接管已有账号。已有目录必须 active、scope/resource/action/code 一致；已有角色必须 active、系统属性与域正确，已有模板权限必须是当前模板子集。兼容对象保留 ID 和资料，只补缺失定义/授权；disabled、语义漂移、普通角色占名、模板外授权均失败，不自动清理或恢复历史结果。SQL 不修改其他租户角色或用户分配，唯一约束继续兜底处理并发冲突。

SQL 所需实体、关系及审计 ID 在实施时通过现有 SnowflakeGenerator 与显式独立 worker 一次性预分配，RequestId 生成关联 UUID v7 常量；冻结清单并记录来源、epoch、worker、时间。SQL 不自制位拼装、自增或随机发号，实际插入 ID 冲突时整体失败，不自动换号。运行时 seed 的凭据与审计 ID 使用它自己的显式唯一 worker。

SQL 不调用 api 服务，不公开 repository，不将业务规则搬入 database crate。可信凭据入口位于现有 credential 服务，CLI 只处理参数及装配，继续经 UserService 查询和锁定用户，跨模块不直接操作其他 repository。服务返回复用 CredentialMetadata、bool 和 CredentialError，不新增无必要的 struct、trait、type alias 或字符串 newtype；iam-cli 仅在需要时引用 workspace 已有 secrecy。

### 5. 快照、审计与安全边界

SQL 新行名称、描述、scope、code 和模板权限与发布版本代码保持一致，初始化后连续裸 seed 应保持目录、系统角色 ID、资料及授权不变。已发布 SQL 不可随未来代码变更而重写，后续变更通过新迁移或既有可信目录同步交付。测试区分冻结历史快照与当前版本完整迁移后的结果，不只核对行数。

SQL 实际新增主体、目录、角色、权限关系和平台分配时写 system 成功事件，沿用 tenant.create、user.create、catalog.resource.sync、catalog.permission.sync、role.create、role.permission.grant、role.assign，并增加 iam.initialize；复用的未变对象不追加变更审计。使用预分配审计 ID/UUID v7，created_at 为实际执行时间，白名单仅含 code/name/status/version，目标通过 resource_id 关联。

SQL 成功审计与数据同事务，任一失败回滚本数据版本；失败由任务非零退出及脱敏部署日志记录，不在已回滚 SQL 事务外假装独立提交失败审计。seed 凭据初始化是应用服务，必须保持事务内成功审计及回滚后独立失败审计。

命令行原始密码在应用内只进入 SecretString/哈希边界，应用输出、错误和审计不包含密码或 PHC。宿主进程参数和 shell 历史仍可能保存命令行值，文档必须说明该边界；示例只使用占位符，不提交可用密码或哈希，不将该参数永久加入 Compose serve 配置。

## Risks / Trade-offs

- [SQL 与代码目录漂移] → 逐项对照 code/scope/resource/action/模板，首次裸 seed 无变化；发布后新增迁移而不重写旧快照。
- [默认身份与旧库撞名] → 预检查并阻断，保留既有主体与授权，不能借初始化接管账号。
- [无凭据用户不可登录] → 部署流程明确 migrate → 显式 seed 初始化密码 → serve，裸 migrate/seed 不产生默认密码。
- [命令行秘密可被宿主观察] → 记录 argv/history 边界，避免应用回显、持久配置和不受控日志。
- [显式初始化可重建已撤销凭据] → 区分裸 seed 与带密码的可信写入，不恢复平台角色分配；轮换仍走已有凭据管理流程。
- [凭据失败时目录阶段已提交] → 如实记录分阶段事务，凭据及其成功审计原子回滚，故障排除后可重试。
- [初始化数据不可逆] → 保留 down 范围保护及备份恢复/前向修复；历史可逆测试与完整数据版本测试分开。
- [默认数据改变测试基线] → 使用明确作用域和基线差值，底层空目录测试用历史 fixture，完整集成仍跑全部迁移。

## Migration Plan

1. 实施预分配清单与 SQL 数据版本，保持六条历史迁移、现有权限目录和 HTTP 路由不变。
2. 隔离数据库验证 up/status/up、旧目录复用/冲突、SQL 故障整体回滚及不可逆 down 拒绝。
3. 以独立 worker 验证 seed 参数、随机盐哈希、已有跳过、并发收敛、审计失败回滚和输出哨兵扫描。
4. 验证初始用户从无凭据到可登录、平台管理访问以及租户域默认拒绝；租户资格须经已有平台接口显式分配。
5. 正式停写备份后 migrate up，临时显式执行 seed 初始化密码，再启动 serve，并更新实际邮箱资料。
6. 记录门禁、恢复演练及操作步骤；恢复使用备份/前向修复，不清除迁移记录绕过保护。
