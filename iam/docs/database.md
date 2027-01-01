# 测试数据库与迁移

独立测试环境：`sh scripts/test-db.sh start`，用 `sh scripts/test-db.sh ready` 等待就绪。
只在当前 shell 提供 `DATABASE_URL=postgres://iam_test:iam_test_only@127.0.0.1:55439/iam_test` 后运行 cargo test。该凭证仅用于无持久卷、loopback 端口的隔离测试实例。测试通过 SQLx 创建和清理独立数据库，不修改其他数据库。缺少 DATABASE_URL 或数据库不可达时明确失败。

`sh scripts/test-db.sh stop` 仅删除带 iam.phase01=test 标记的专用容器及其匿名卷。不得把生产凭证填入测试命令。

迁移使用 SQLx Migrator 和 _sqlx_migrations，保持默认锁、校验和及事务；serve 不自动迁移。生产由独立账号执行 up，失败阻断发布。已发布迁移不得修改。

生产 down 必须停止服务，确认数据备份和恢复计划。serve 只读检查 SQLx 已应用版本、dirty 状态及校验和，不创建迁移元数据；缺迁移或版本不一致时在监听前失败。

当前单实例 Snowflake 不访问数据库，不使用 worker 锁、租约或状态表。原始 foundation 迁移保持校验和不变；新增 202612280002_remove_worker_coordination 删除 snowflake_workers 和保护触发器函数。升级前须停止旧 WorkerGuard 服务；新服务要求迁移全部完成。回滚该清理迁移只能恢复表结构和空槽位，不能恢复历史高水位；若需运行旧二进制，须从升级前备份恢复高水位后再启动，详见 docs/recovery-plan.md。

当前迁移顺序为 `202612280001_foundation`、`202612280002_remove_worker_coordination`、`202612280003_user_credentials`、`202612280004_request_id_uuid`、`202612280005_tenant_membership`、`202612290001_unified_authorization`、以 `migrations/initial_data.sql` 为数据源的版本 `202612310001`，以及 `202701010001_tenant_overview_permission`。第三项新增全局业务表，第四项把审计请求关联标识从 BIGINT 改为 UUID，第五项新增共享 Schema 的租户与成员表，第六项新增统一授权体系的资源/权限目录、角色与角色分配表并补充 `tenant_members (tenant_id, id)` 唯一约束；均不修改已发布迁移：

`migrations/initial_data.sql` 由 `iam_database::MIGRATOR` 显式编入并映射为版本 `202612310001`（Simple/up-only），不依赖 SQLx 默认的 `<version>_<name>.sql` 文件命名扫描；直接运行 `sqlx-cli migrate run` 扫描 `migrations/` 会因 `initial_data.sql` 无版本前缀而报文件名解析错误。完整迁移必须使用 `api-server migrate up`、镜像 `migrate up` 或应用内 `iam_database::MIGRATOR`；仅需历史结构迁移的脚本应使用 `sqlx-cli --source` 指向只含六个可逆迁移的目录（例如 `scripts/verify-initial-restore.py` 的临时目录）。既有六条可逆迁移仍按原文件内容与描述加载，校验和不变。`MIGRATOR` 允许既有的预发布版本 `202612290002` 记录原样保留，但只接受该版本原始校验和 `31d55b14760737cceffc353bd13a11c34d658d3af040e9c72a9b44ac37ec0faa961b30950fb07e81fbc6962915111609`，任何其他未知或校验和不匹配的已应用版本仍在迁移前被拒绝。

- `users`：正 Snowflake BIGINT 主键、规范化且全局唯一的 username/email、可空 display_name、active/disabled status、UTC created_at/updated_at；命名 CHECK 约束校验主键、格式与状态，`users_username_key`/`users_email_key` 保证唯一性。
- `user_credentials`：正 Snowflake BIGINT 主键、指向 `users(id)` 的 `ON DELETE RESTRICT` 外键、仅允许 password 的 credential_type、`$argon2id$` 前缀的不可逆验证器、UTC 时间戳；`user_credentials_user_type_key` 保证每个用户每种凭据最多一行。
- `tenants`：正 Snowflake BIGINT 主键、规范化且全局唯一的 code、trim 后非空的 name、active/disabled status 与 UTC 时间戳；`tenants_code_key` 保证唯一性，`tenants_code_format`、`tenants_name_format` 与 `tenants_status_valid` 校验输入。
- `tenant_members`：正 Snowflake BIGINT 主键、非空正 tenant_id/user_id、active/disabled/removed status、UTC 时间戳，以及 `tenant_members_tenant_user_key UNIQUE (tenant_id, user_id)`、`tenant_members_tenant_id_id_key UNIQUE (tenant_id, id)` 和 `(tenant_id, status, id)` 索引。该中间关系表和 `tenants` 均不定义外键；应用在成员写入事务中验证用户与租户存在，由于两个目标均无硬删除路径且运行角色无 DELETE 权限，正常路径不会产生无主关系。`removed` 仅通过更新状态保留历史，显式 restore 复用原成员 ID；新增的 `(tenant_id, id)` 唯一约束供授权表的复合外键引用，不改变成员数据语义。
- `iam_runtime` 对 `users` 只有 SELECT/INSERT 及 email/display_name/status/updated_at 的 UPDATE 权限，对 `user_credentials` 有 SELECT/INSERT/DELETE 及 credential_hash/updated_at 的 UPDATE 权限；对 `tenants` 只有 SELECT/INSERT 及 name/status/updated_at 的 UPDATE 权限，对 `tenant_members` 只有 SELECT/INSERT 及 status/updated_at 的 UPDATE 权限。运行角色无用户、租户或成员硬删除和 DDL 权限。部署角色不存在时迁移只创建表，角色授权由部署按同一最小权限原则配置。
- `audit_events.request_id`：第四项改为 `UUID NOT NULL`。运行时只写入服务端 UUID v7；升级时已有 BIGINT 值按固定命名空间 `iam:legacy-request-id:<十进制值>` 的 UUIDv5 形状确定性映射，保持同一旧请求的事件分组但不等于原数字。第四项的 down 仅为结构兼容，按 UUID 文本哈希回填正 BIGINT，无法还原原 Snowflake 值；真正的历史回退依赖备份恢复，见 docs/recovery-plan.md。

第六项 `202612290001_unified_authorization` 新增六张授权表。资源与权限目录由静态代码声明和可信 `seed` 同步，运行期只读：

- `resources`：资源类型（不是业务实例），全局唯一 `<namespace>:<resource>` code、name、`scope IN ('platform','tenant')`、`status IN ('active','disabled')`、可空 description 与 UTC 时间戳；`resources_code_key`、`resources_code_format`、`resources_scope_valid`、`resources_status_valid` 等命名约束校验目录定义。
- `permissions`：属于 `resources(id)`（`ON DELETE RESTRICT`）的 `<namespace>:<resource>:<action>` 权限定义，全局唯一 code，`permissions_code_key`、`permissions_resource_action_key UNIQUE (resource_id, action)` 与格式 CHECK 防止重复语义；停用只改 status，不删除或复用 code。
- `roles`：正 Snowflake 主键、可空 tenant_id（非空时外键到 `tenants(id) ON DELETE RESTRICT`）、非空 `domain`、租户内唯一 code、name、description、active/disabled status、`is_system`、UTC 时间戳、正 `version`。命名 CHECK `roles_domain_matches_tenant` 强制 `tenant_id IS NULL` 与 `domain = 'platform'` 等价、非空 tenant_id 时 `domain = 'tenant:' || tenant_id::text`；`roles_domain_code_key UNIQUE (domain, code)` 实现租户内（平台域全局）唯一；`roles_domain_id_key` 与 `roles_tenant_id_id_key` 供复合外键引用。`roles_system_delete_protected` BEFORE DELETE trigger 对 `is_system = TRUE` 的角色抛错，普通角色可删除；运行账号无 `id`、`tenant_id`、`domain`、`code`、`is_system`、`created_at` 的 UPDATE 权限。
- `role_permissions`：租户/平台域与 `tenant_id` 绑定的角色—权限关系；`role_permissions_role_domain_fkey (domain, role_id)` 始终验证角色域，`role_permissions_role_tenant_fkey (tenant_id, role_id)` 验证租户归属，`role_permissions_permission_fkey` 指向 `permissions(id)`，`role_permissions_grant_key UNIQUE (domain, role_id, permission_id)` 收敛并发重复授予。CHECK 约束保证平台行 tenant_id 为空、租户行 domain 与 tenant_id 一致。
- `tenant_member_roles`：非空 tenant_id、domain、member_id、role_id、assigned_by、created_at；`tenant_member_roles_member_fkey (tenant_id, member_id)`、`tenant_member_roles_role_domain_fkey (domain, role_id)` 与 `tenant_member_roles_role_tenant_fkey (tenant_id, role_id)` 保证成员和角色属于同一租户，`tenant_member_roles_assign_key UNIQUE (tenant_id, member_id, role_id)` 防止重复分配。成员 disabled/removed 期间关系保留但门禁使授权无效。
- `platform_user_roles`：非空 user_id（外键 `users(id)`）、`domain CHECK (domain = 'platform')`、role_id（外键 `(domain, role_id)` 只允许平台角色）、assigned_by、created_at；`platform_user_roles_assign_key UNIQUE (user_id, role_id)` 防止重复分配。

`iam_runtime` 对目录表只有 SELECT/INSERT 及列级 UPDATE（`resources`: name/description/status/updated_at；`permissions`: description/status/updated_at），没有 DELETE/TRUNCATE/DDL；对 `roles` 有 SELECT/INSERT/DELETE 与 `name`、`description`、`status`、`updated_at`、`version` 的列级 UPDATE（无 `id`/`tenant_id`/`domain`/`code`/`is_system`/`created_at` 写权限），对 `role_permissions`、`tenant_member_roles`、`platform_user_roles` 有 SELECT/INSERT/DELETE；六张表均无 TRUNCATE、DDL 或系统角色删除权限（后者由触发器拒绝）。授权数据的 down 只删除六张新表并移除 `tenant_members_tenant_id_id_key`，不删除 `audit_events` 中的历史事实。

第七项（版本 `202612310001`，数据源 `migrations/initial_data.sql`）是单次、事务化、up-only 可信初始化数据迁移，不增加永久表。它准备 active `default`（默认租户）、active `platform.admin`（平台管理员，占位邮箱 `platform.admin@iam.invalid`）、其发布基线的 9 个资源/27 个权限、`platform_admin` 17 项与 `tenant_admin` 10 项明确系统角色授权、初始平台角色分配，以及 `platform.admin` 在 `default` 的 active 成员关系和 `tenant_admin` 角色分配。SQL 不写凭据。新库直接写入上述状态；已应用预发布 `202612290002` 的旧卷会校验原迁移校验和、`default` 租户、`platform.admin` 用户与两个系统角色后，清理旧版 `platform:member` 目录与模板授权，补写初始租户成员与 `tenant_admin` 分配，并保留已有凭据、其他业务数据与历史审计；若旧版 `platform:member` 权限仍被非 `platform_admin` 角色引用则拒绝迁移。初始成员关系由可信数据显式建立，不由平台角色推导，也不开放平台 HTTP 跨租户管理租户内部的路径。邮箱不代表已验证或可投递，部署后通过已有管理接口更新。

第七项迁移以 catalog → role 顺序获取既有事务 advisory lock，并保留 SQLx 默认迁移锁。兼容旧目录/系统角色时保留其 ID 和资料，只补缺失定义或模板授权；初始 tenant code、username/email 占用、待插入冻结 ID 被其他对象占用、停用定义、安全语义漂移、普通角色占名或模板外授权均整体拒绝，不接管旧账号。实际新增行与 71 条 system 成功审计同事务（含初始租户 `member.create` 与租户域 `role.assign`）；失败仅输出固定迁移错误并非零退出，已有结构迁移保留，本数据版本及其成功审计回滚，可排障后重试。不要绕过 Migrator 手工重跑 SQL。

第八项（版本 `202701010001`，`migrations/202701010001_tenant_overview_permission.sql`）是单次、事务化、up-only 权限目录迁移，不增加永久表。它冻结 Snowflake ID 插入 `iam:overview` 资源与 `iam:overview:read` 权限，写入两条 system 目录同步审计，并为迁移时所有已存在的 `tenant_admin` 系统角色插入租户域权限关系、为每个租户写入一条 system `role.permission.grant` 审计。新库完整迁移后当前目录为 10 个资源/28 个权限，`tenant_admin` 模板为 11 项；默认租户因此新增 1 条授权关系与 3 条审计（新库完整迁移共 74 条）。既有库升级时同样覆盖当时所有租户的 `tenant_admin`，若新目录定义或待插入冻结/候选 ID 与其他表冲突则整体回滚；已发布的前七项迁移文件保持不变。此后新建租户的 `tenant_admin` 由可信 `seed` 按更新后的模板同步该权限。

隔离库先执行 `migrate up`、`migrate status`、再次 `migrate up`，无需 worker、JWT 或密码。第二次不新增业务行和审计，也不会恢复运营后修改的资料、状态、凭据、初始成员关系或已撤销角色分配。初始 SQL 已创建 `default` 成员与 `tenant_admin`，因此显式 `seed --tenant-admin-tenant-id ... --tenant-admin-user-id ...` 对 `default` 幂等且不追加成功审计。首次登录必须再显式 `seed --initial-admin-password <PASSWORD>`，该 seed 使用独立合法 worker，无需 JWT。

数据版本 `202612310001` 与 `202701010001` 均不提供 down 文件。完整迁移后 `migrate down --steps 1` 必须失败，任何更高版本的多步 down 只要跨越任一数据版本边界也在全部副作用前拒绝。六条历史结构迁移仍可在初始化前的隔离 fixture 中验证可逆生命周期；不得将完整数据库伪称为空库。恢复使用迁移前备份和匹配镜像，或经评审的新前向修复迁移；不删除 `_sqlx_migrations` 记录、不伪造空 down、不删除共享目录/主体/审计。生产 down 的确认标志不绕过不可逆检查。

部署账号初始化使用 deploy/init-db.sql，IAM_MIGRATOR_PASSWORD 与 IAM_RUNTIME_PASSWORD 从环境注入，脚本不打印密码。运行角色不拥有对象、无 CREATE/ALTER/DROP；审计事实仅 INSERT/SELECT。新数据库先由独立管理员初始化角色，再以 iam_migrator 迁移；不得把管理员或迁移凭证交给服务。

备份恢复演练：`sh scripts/verify-restore.sh iam-phase01-verify` 只允许该隔离验证项目。脚本停止 API，保存 pg_dump 自定义格式备份，在全新数据库 pg_restore（保留 owner/privileges），核对迁移数量、审计记录数和运行账号权限；恢复副本不启动服务，结束后删除副本并重新启动原 API。单实例发号与重启约定见 docs/snowflake.md。实际演练版本和结果见 docs/verification.md，不将旧版演练冒充当前版本复验。
