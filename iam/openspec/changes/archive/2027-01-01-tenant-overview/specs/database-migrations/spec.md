# Spec Delta

## MODIFIED Requirements

### Requirement: 版本化初始生产数据迁移
首次 IAM 生产数据 MUST 以 `migrations/initial_data.sql`（迁移版本 `202612310001`）作为可信数据源交付，随 migrate up 在授权表结构就绪后自动执行，使用 SQLx 默认迁移锁、事务与 `_sqlx_migrations`，不维护第二套初始化记录。后续版本 `202701010001` MUST 作为独立的 up-only 数据迁移补齐租户总览目录权限、为全部既有 `tenant_admin` 系统角色授予 `iam:overview:read` 并写入相应 system 审计。既有预发布版本 `202612290002` 的已应用记录 MAY 以原迁移校验和保留，并由 `202612310001` 按可信旧快照原地升级；其他未知或校验和不匹配的已应用版本 MUST 在迁移前拒绝。migrate MUST 不要求 JWT、worker_id、管理员密码或额外 bootstrap 命令；serve MUST 仍不执行迁移。

#### Scenario: 自动初始化与状态查询
- **WHEN** 新数据库完成 migrate up 后查询 migrate status
- **THEN** 结构、初始主体、初始 `default` 成员关系、系统角色和授权均已准备，状态包含初始化版本 applied；数据准备不依赖人工 SQL 或 seed，首次登录前另行显式运行 seed 初始化密码，后续裸 seed 同步当前代码的有效目录与系统角色模板且保持幂等

#### Scenario: 重复迁移不修复运营状态
- **WHEN** 数据版本已应用后，管理员修改租户或用户资料、禁用对象、设置或撤销凭据、取消平台角色分配、禁用或移除初始成员关系，再次执行 migrate up
- **THEN** 已应用数据脚本不重跑，业务 ID、资料、状态、凭据、成员关系和授权保持运营后的结果，不新增初始化成功审计

#### Scenario: 迁移失败整体回滚
- **WHEN** 初始化 SQL 因身份冲突、标识冲突、权限关系、初始成员或成员角色写入失败，或成功审计写入失败而失败
- **THEN** 本数据版本全部业务写入及成功审计回滚，命令非零退出、该版本不记录成功，已经提交的历史结构迁移保留，依赖迁移成功的新服务不得启动

#### Scenario: 并发迁移只应用一次
- **WHEN** 两个 migrate up 同时连接相同数据库
- **THEN** SQLx 默认锁串行执行，初始数据及成功审计只写入一次，两个成功调用看到同一组记录

### Requirement: 初始迁移后的 seed 维护边界
seed MUST 继续同步当前目录和系统角色模板，停用后续代码下线的目录定义并回收模板外授权，且不修改已发布迁移 SQL。`--tenant-admin-tenant-id`/`--tenant-admin-user-id` 必须成对提供，用于本地可信初始化其他租户或修复引导首个 active 成员与 `tenant_admin`；仅显式提供密码时初始化缺失凭据。

#### Scenario: 初始数据内容完整
- **WHEN** 新数据库完成可信初始数据 SQL
- **THEN** 完整迁移后已写入 10 个资源、28 个权限、17/11 项系统角色授权、`default` 租户、`platform.admin`、初始平台角色分配，以及 `platform.admin` 在 `default` 的 active 成员关系和 `tenant_admin` 分配

#### Scenario: seed 维护与本地引导
- **WHEN** 初始迁移完成后运行裸 seed，或对没有 active 成员的租户执行成对 bootstrap 参数
- **THEN** 裸 seed 幂等同步目录与模板且不写凭据；bootstrap 在本地校验 active 租户与用户，幂等建立首个 active 成员与 `tenant_admin`，失败时记录固定原因的 system 审计

### Requirement: 初始数据版本不可自动撤销
初始生产数据迁移 `202612310001` 与后续目录权限迁移 `202701010001` MUST 声明为无 down 文件的不可逆版本。自动 down MUST 在任何副作用前拒绝跨越这些版本，不删除初始主体、共享目录、租户总览权限、角色或审计，不修改迁移记录。文档 MUST 将迁移前备份恢复和经评审的前向修复作为恢复路径，不以清空迁移记录或伪造空 down 绕过边界。

#### Scenario: down 触及初始化版本
- **WHEN** 当前版本为初始化版本时执行 down --steps 1，或未来从更新版本申请跨越初始化版本的多步回滚
- **THEN** 命令非零退出，目标范围中的全部数据、结构与迁移元数据保持不变，恢复说明明确指向备份恢复或前向修复

#### Scenario: 迁移前恢复演练
- **WHEN** 在隔离数据库中恢复初始化前备份，再使用匹配镜像执行 migrate up
- **THEN** 历史结构及元数据有效，初始数据可重新完整应用，原始备份和审计事实不被修改
