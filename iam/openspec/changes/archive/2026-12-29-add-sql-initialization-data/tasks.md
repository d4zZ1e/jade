# Tasks

## 1. SQL 数据版本与初始化标识

- [x] 1.1 使用现有 SnowflakeGenerator 与独立 worker 一次性预分配实体、关系和审计 ID，使用 RequestId 生成 UUID v7 常量；冻结来源清单，单元测试验证正数/范围、跨表唯一性与 UUID 版本，不在 SQL 中实现发号算法。
- [x] 1.2 新增 migrations/202612290002_initial_iam_data.sql（版本占用时顺延），作为 SQLx up-only 事务迁移且不提供 down；隔离库验证其进入 MIGRATOR/status、完整迁移后不可逆 down 被拒绝，六条历史文件及校验和不变。
- [x] 1.3 SQL 写入固定初始主体、现有资源/权限、系统角色、明确模板授权和初始平台分配；真实 PostgreSQL 测试逐项核对 10 个资源、29 个权限、19/10 项模板权限及合法引用，确认不写 user_credentials/tenant_members/tenant_member_roles，不新增永久表。
- [x] 1.4 更新 README、docs/database.md，记录自动初始化、占位邮箱、无凭据状态、一次性执行与 up-only 边界；按文档完成 up/status/up，验证迁移无需 worker、JWT 或密码配置，重跑无新增业务行或成功审计。

## 2. 旧库兼容、原子性与审计

- [x] 2.1 实现身份及候选 ID 占用检查，目录/系统角色按稳定 code 校验后复用真实 ID，只补缺失定义和模板授权；历史 fixture 覆盖旧 seed、部分目录、disabled 定义、scope/action 漂移、普通角色占名和模板外授权，验证不接管账号或覆盖旧资料。
- [x] 2.2 按 catalog → role 顺序协调目录锁，以实际 INSERT RETURNING 写 system 成功审计及 iam.initialize；故障注入验证角色关系或审计失败使本数据版本整体回滚，历史结构保留、版本不记录成功，排障后可重试。
- [x] 2.3 验证重复及并发 migrate up 只应用一次，覆盖单次成功审计和标识唯一性；保留历史六条可逆迁移生命周期测试，完整版本拒绝跨越初始化边界，不将当前 CLI seed 用于尚未完成全部迁移的历史 fixture。
- [x] 2.4 更新 docs/audit.md、seeds/README.md 的 SQL 与应用服务事务边界及失败记录方式；验证迁移故障输出不泄露连接串、邮箱或 SQL 参数，API/seed 的独立失败审计仍通过回归。

## 3. seed 初始化用户凭据

- [x] 3.1 为 SeedArgs 增加可选 --initial-admin-password，与 --platform-admin-user-id 互斥，采用 SecretString 和必要的已有 workspace secrecy 依赖；CLI 单元/进程测试覆盖原有语法、help、无 JWT、worker 必填、原始 UTF-8 长度边界、缺值/重复/未知参数/冲突失败，所有非法输入在数据库与目录副作用前拒绝。
- [x] 3.2 增加 CredentialService 仅面向初始 platform.admin 的可信初始化方法，复用密码验证、随机盐 Argon2id 和 spawn_blocking，事务内锁定并重新检查 active 用户；数据库测试验证初次新增 PHC、正确/错误密码往返、已有凭据保持 ID/哈希/时间不变、用户缺失/disabled 时不创建或恢复主体。
- [x] 3.3 实现 credential.set system 成功审计与凭据同事务、失败回滚后独立审计，沿用 seed 已有分阶段提交；测试不同 worker 并发只创建一条凭据和成功事件、审计故障凭据回滚，明确此前目录同步不因凭据阶段失败而回退。
- [x] 3.4 将可选初始化接入 seed 装配，成功仅输出 created/already-exists 和白名单 ID；以实际 CLI 测试裸 seed 不写凭据、带参数成功、重跑不轮换、撤销后显式重建缺失凭据，以及密码设置不恢复已撤销的平台角色分配。
- [x] 3.5 对解析成功/失败、哈希、数据库、审计和 Panic 路径执行敏感哨兵扫描；更新 docs/configuration.md、docs/credentials.md、seeds/README.md，记录具体命令、互斥参数、重跑语义和宿主 argv/history 边界，不提交可用默认秘密或完整参数 Debug。

## 4. 快照对照与业务回归

- [x] 4.1 增加 SQL 数据与现有代码声明的逐项对照测试，比较 code/scope/resource/action、角色属性及明确模板权限集合；确认不新增权限定义或修改模板，不只比较记录数量。
- [x] 4.2 调整用户、租户、凭据、成员、角色、HTTP 及数据库测试的空库/总数/重名假设，采用作用域和基线差值；需要空目录的底层测试明确使用历史 fixture，完整应用测试仍运行全部正式迁移。
- [x] 4.3 调整 crates/cli/tests/seed.rs 的迁移后基线，连续裸 seed 保持目录/系统角色 ID、名称、状态及授权集合不变、不写凭据；保留 --platform-admin-user-id 的 active 校验和独立失败审计覆盖。
- [x] 4.4 增加完整流程测试：migrate 后初始用户登录失败，实际 seed 带密码后登录并访问平台用户/租户 API 成功，租户路由因缺少成员被拒绝；经已有平台接口显式建立成员和 tenant_admin 后仅对应租户开放，不新增 HTTP 端点。
- [x] 4.5 验证运营修改后再次 migrate up 不覆盖资料、状态、凭据或角色分配，裸 seed 不恢复凭据；更新 docs/authorization.md 的历史快照/当前定义维护说明，未来变更通过新迁移或已有可信目录同步交付。

## 5. 发布与整体验证

- [x] 5.1 更新部署及恢复说明，在隔离库演练迁移前备份/恢复、不可逆边界、前向修复和最小权限；不清除迁移记录或自动删除共享目录/审计，首次流程为 migrate → seed 初始化密码 → serve。
- [x] 5.2 如新增查询则更新 .sqlx，在完整迁移测试库执行 cargo sqlx prepare --workspace --check；运行 SQLX_OFFLINE=true cargo build --workspace --locked，验证无需生产凭据即可构建。
- [x] 5.3 执行 cargo fmt --all --check、cargo clippy --workspace --all-targets --all-features -- -D warnings、SQLX_OFFLINE=true cargo test --workspace 和现有 OpenAPI 校验；真实数据库依赖不足时报告阻塞，不以跳过冒充通过。
- [x] 5.4 重建镜像并在隔离 Compose 卷验证迁移失败阻断 API、完整迁移后 API ready、显式 seed 所需独立 worker 与临时密码输入；serve 不永久携带初始化密码，HTTP 路由和权限目录与当前基线一致。
- [x] 5.5 将凭据/迁移故障、并发、登录/域隔离、哨兵扫描、恢复演练及门禁结果记录到 docs/verification.md，执行 openspec validate add-sql-initialization-data --strict；各实现任务验证后再勾选完成。
