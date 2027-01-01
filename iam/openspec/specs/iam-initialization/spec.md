# iam-initialization Specification

## Purpose

定义正式环境首次迁移后的 IAM 基础数据，以 `migrations/initial_data.sql` 作为可信数据源，使初始租户、初始用户、资源权限、系统角色、初始平台分配和初始租户成员关系具有可核对的版本基线，并通过显式 seed 完成首个凭据设置，同时保证旧数据不被接管、域隔离以及重复迁移不覆盖运营变更。

## Requirements

### Requirement: 可信初始生产数据集合
首次数据迁移 MUST 执行 `migrations/initial_data.sql`（迁移版本 `202612310001`），创建 active 租户 `default`、active 全局用户 `platform.admin`、其 `platform_admin` 角色分配、`default` 的 active 成员关系与 `tenant_admin` 分配，以及发布基线的 9 个资源、27 个权限、`platform_admin` 17 项与 `tenant_admin` 10 项系统权限。版本 `202701010001` MUST 随后新增 `iam:overview` 资源与 `iam:overview:read` 权限并授予全部既有 `tenant_admin`。已发布数据 SQL MUST NOT 随代码修改重写，后续变更通过可信 `seed` 或新版本迁移交付。初始用户邮箱 MUST 为非投递占位值 `platform.admin@iam.invalid`；权限 MUST 不含通配符或跨域授予。

#### Scenario: 空业务库完成全部迁移
- **WHEN** 对新数据库成功执行 migrate up
- **THEN** 存在初始租户、初始用户、完整迁移后的 10 个资源/28 个权限、两个系统角色及 17/11 项明确授权、平台角色分配、`default` 的 active 成员关系和 `tenant_admin` 分配；目录数据无须额外 seed 才可查询，但初始账号设置密码后才可登录；`user_credentials` 为空

### Requirement: 预发布初始化版本原地升级
已应用预发布版本 `202612290002` 的既有库 MUST 在严格校验原迁移校验和与可信旧主体后由 `202612310001` 原地升级。升级 MUST 清理旧版 `platform:member` 目录与模板授权，并补写 `default` 租户的初始成员关系与 `tenant_admin` 分配，同时保留已有凭据、业务数据与历史审计；若旧版权限仍被非 `platform_admin` 角色引用则 MUST 拒绝升级。

#### Scenario: 旧卷携带预发布初始数据
- **WHEN** 数据库已应用原始 `202612290002` 且主体与角色匹配可信旧快照，执行新镜像 migrate up
- **THEN** 新版迁移成功，保留原迁移记录与旧凭据、业务数据和审计，完整迁移后目录收敛为 10 个资源/28 个权限，平台与租户模板授权收敛为 17/11 项，并写入初始租户成员与 `tenant_admin` 分配

#### Scenario: 旧版权限被自定义角色使用
- **WHEN** 非 `platform_admin` 角色仍引用旧版 `platform:member` 权限，执行新镜像 migrate up
- **THEN** 迁移非零失败并整体回滚，不删除旧目录或授权

### Requirement: SQL 与 seed 的凭据边界
初始化 SQL MUST 不插入或修改 user_credentials，不设置明文、占位哈希、空密码或固定默认密码，不依赖部署密码配置。初始用户 MUST 在可信 seed 显式接收密码并设置合法凭据前无法登录。裸 seed MUST 不创建凭据；显式密码参数只初始化缺失凭据，不覆盖已有凭据或恢复平台角色分配。迁移完成或服务 ready MUST 不被解释为已具备可登录管理员。

#### Scenario: 初始用户无凭据
- **WHEN** 初始化完成后启动服务并使用初始用户名及任意密码尝试登录
- **THEN** 该用户没有密码凭据，登录按现有认证契约失败，不签发 Access 或 Refresh Token

#### Scenario: seed 设置首个凭据
- **WHEN** 部署人员完成迁移，提供合法独立 worker_id 及 --initial-admin-password 执行 seed
- **THEN** seed 为 active 初始用户创建缺失凭据，密码仅作为随机盐哈希输入；不需要先登录或手工写凭据 SQL，不开放匿名设置接口

### Requirement: 初始主体保持域隔离
初始化 SQL MUST 显式为 `platform.admin` 创建 `default` 租户的 active 成员关系并分配 `tenant_admin`。该成员关系和租户域授权 MUST NOT 由平台角色推导，也 MUST NOT 扩展为其他租户的成员资格或平台 HTTP 跨租户管理能力；平台 HTTP 接口 MUST NOT 提供跨租户的租户成员或租户角色管理。除初始 SQL 为 `default` 显式准备外，租户内部成员与角色只能由该租户 active 成员在租户域内自治，或由本地可信 `seed --tenant-admin-tenant-id <id> --tenant-admin-user-id <id>` 初始化首个 active 成员与 `tenant_admin`。

#### Scenario: 初始租户的显式成员关系可被使用
- **WHEN** 初始用户经显式 seed 设置凭据并以 `default` 租户作用域登录
- **THEN** 因其 active 成员关系与 `tenant_admin` 授权均存在，通过租户与成员门禁，并按 `tenant:<id>` 域的显式权限访问租户管理接口；该结果来自可信初始数据，不来自平台角色

#### Scenario: 平台身份不能使用其他租户接口
- **WHEN** 初始用户未在另一租户拥有 active 成员关系，却尝试以该租户作用域访问租户接口，或尝试经平台 HTTP 路由管理该租户成员
- **THEN** 租户请求因缺少 active 成员资格而拒绝，平台路由返回 404；平台管理员不能经 HTTP 为该租户建立成员或分配 `tenant_admin`，需经本地可信 `seed --tenant-admin-tenant-id ... --tenant-admin-user-id ...` 按既有规则初始化

### Requirement: 既有身份冲突不被接管
首次应用该数据版本时，初始 tenant_code、username 或 email 任一被占用，或待插入常量 ID 已用于其他对象，迁移 MUST 整体失败，不覆盖状态、资料、凭据、初始成员关系或既有授权，不将已有账号当作初始管理员。错误 MUST 仅包含固定冲突类别与非敏感版本标识。

#### Scenario: 同名对象已存在
- **WHEN** 尚未应用该数据版本的数据库已经存在 default 租户、platform.admin 用户或同邮箱用户，即使其资料与预期相同
- **THEN** migrate up 非零失败，原对象和授权保持原值，本数据版本不记录成功，不留下部分初始化数据

### Requirement: 兼容既有可信目录
与可信 SQL 具有相同稳定语义的 active 资源、权限及 active 系统角色 MUST 保留已有 ID 和资料，只插入缺失定义、模板关系及初始主体关系。相同 code 的 scope、资源关联、action、系统角色属性不匹配、对象 disabled 或系统角色含模板外授权时 MUST 整体拒绝，不静默转换、恢复或扩大既有安全语义。

#### Scenario: 已执行过 seed
- **WHEN** 历史数据库已经执行 seed，但初始租户和用户标识未被占用且既有目录与系统角色兼容
- **THEN** 迁移复用既有目录及系统角色 ID，为新初始租户和初始用户创建必要数据，并建立 `default` active 成员与 `tenant_admin` 分配；已有其他用户、租户、角色分配和凭据不变

#### Scenario: 安全语义冲突
- **WHEN** 同一资源 code 的 scope 不同、权限指向错误资源、系统角色被普通角色占名、目录已停用或系统角色存在模板外授权
- **THEN** 数据迁移失败且不修改既有定义或清理既有授权，要求先通过明确的运维修复或前向迁移解决冲突

### Requirement: 冻结标识与后续同步兼容
SQL 新增实体、关系和审计记录 MUST 使用由现有安全发号机制一次性预分配并冻结的正 Snowflake ID；MUST 不使用数据库自增、随机整数或 SQL 自制发号算法。完成初始化后，既有 seed MUST 能按 code 保留目录与系统角色 ID，并继续按既有规则维护目录和模板：停用后续下线的定义并回收模板外授权，重复同步保持稳定。

#### Scenario: 初始化后运行 seed
- **WHEN** 当前版本初始化完成，随后以独立合法 worker_id 连续执行两次相同版本裸 seed
- **THEN** 不重复创建初始租户、用户、目录、角色、角色权限、`default` 成员或成员角色关系，也不新增初始化或同步成功审计；目录、系统角色、`default` 成员关系及其 ID 保持稳定，不生成凭据，密码初始化只发生于显式带参数调用
