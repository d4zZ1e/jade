# database-migrations Specification

## Purpose

为数据库结构与初始化数据提供可追踪、可阻断发布并可恢复的变更流程。使迁移、运行服务和 Seed 各自拥有清晰权限与职责，避免多实例启动迁移竞争以及生产环境意外初始化测试数据。

## Requirements

### Requirement: 单一迁移记录与校验
系统 MUST 使用 SQLx Migrator、默认迁移锁及 `_sqlx_migrations` 元数据，不维护第二套版本表。可逆文件 MUST 使用 `<version>_<name>.up.sql/.down.sql`，已发布文件不可修改；迁移失败或校验不一致 MUST 非零退出并阻断发布。

#### Scenario: 空库及重复迁移
- **WHEN** 对空库执行 up 后再次执行 up 和 status
- **THEN** 结构仅应用一次，status 与 SQLx 记录一致，已应用文件校验有效

#### Scenario: 并发和损坏迁移
- **WHEN** 两个迁移命令并发执行，或已应用迁移被修改，或待应用 SQL 失败
- **THEN** 默认锁防止并发重复应用，校验错误与迁移失败均明确失败，不启动新 API 实例

### Requirement: 显式回滚与恢复
系统 MUST 提供基于 SQLx 回滚能力的 `down --steps N`，N 必须为正数。生产回滚 MUST 显式确认并声明可执行恢复方案；不可逆迁移 MUST 在副作用前拒绝自动回滚并指向恢复文档。数据库备份恢复 MUST 在隔离环境验证。

#### Scenario: 生产未确认回滚
- **WHEN** 对生产执行 down 但没有确认或恢复方案引用
- **THEN** 命令非零退出且不改变 schema 或迁移记录

#### Scenario: 可逆迁移与恢复演练
- **WHEN** 测试库执行 up、down 指定步数、再次 up 并从备份恢复到新数据库
- **THEN** 每次版本与结构符合预期，恢复后关键记录及约束可验证，原始备份不被覆盖

### Requirement: Seed 独立且幂等
Seed MUST 与结构迁移分离，显式执行并幂等；生产不得创建固定默认密码或测试账号。需要生成 ID 的 Seed MUST 使用独立唯一 worker 及相同安全发号机制；无待初始化生产数据时 MUST 安全成功退出。

#### Scenario: 重复 Seed
- **WHEN** 在开发 fixture 环境重复执行相同 Seed
- **THEN** 记录不重复、不重置已有敏感数据，生产执行不生成测试主体或固定凭证

### Requirement: 迁移作为发布前置条件
部署 MUST 使用独立一次性迁移任务及独立数据库账号，只有迁移成功才启动服务。镜像 MUST 包含与该版本一致的迁移内容，serve 不得尝试 DDL。

#### Scenario: 迁移任务失败
- **WHEN** 一次性 migrate 容器退出非零
- **THEN** 依赖它的 API 不启动，运行账号没有额外获得结构修改权限
