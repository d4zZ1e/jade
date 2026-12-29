# iam-initialization Specification

## Purpose

定义正式环境首次迁移后的 IAM 基础数据，使初始租户、SQL 无凭据账号、资源权限和系统角色具有可核对的版本基线，并通过显式 seed 完成首个凭据设置，同时保证旧数据不被接管、域隔离以及重复迁移不覆盖运营变更。

## Requirements

### Requirement: 初始生产数据集合
首次数据迁移 MUST 创建一个 active 租户 default、一个 active 全局用户 platform.admin、其平台管理员分配，以及与发布代码一致的资源、权限、platform_admin 和初始租户 tenant_admin 系统角色及显式权限关系。初始用户邮箱 MUST 为非投递占位值 platform.admin@iam.invalid，不表示邮箱已验证。权限 MUST 不含通配符或跨域授予。

#### Scenario: 空业务库完成全部迁移
- **WHEN** 对新数据库成功执行 migrate up
- **THEN** 存在初始租户、初始用户、完整资源权限目录、两个系统角色、模板授权及平台角色分配；目录数据无须额外 seed 才可查询，但初始账号设置密码后才可登录

### Requirement: SQL 与 seed 的凭据边界
初始化 SQL MUST 不插入或修改 user_credentials，不设置明文、占位哈希、空密码或固定默认密码，不依赖部署密码配置。初始用户 MUST 在可信 seed 显式接收密码并设置合法凭据前无法登录。裸 seed MUST 不创建凭据；显式密码参数只初始化缺失凭据，不覆盖已有凭据或恢复平台角色分配。迁移完成或服务 ready MUST 不被解释为已具备可登录管理员。

#### Scenario: 初始用户无凭据
- **WHEN** 初始化完成后启动服务并使用初始用户名及任意密码尝试登录
- **THEN** 该用户没有密码凭据，登录按现有认证契约失败，不签发 Access 或 Refresh Token

#### Scenario: seed 设置首个凭据
- **WHEN** 部署人员完成迁移，提供合法独立 worker_id 及 --initial-admin-password 执行 seed
- **THEN** seed 为 active 初始用户创建缺失凭据，密码仅作为随机盐哈希输入；不需要先登录或手工写凭据 SQL，不开放匿名设置接口

### Requirement: 初始主体保持域隔离
初始化 SQL MUST 不创建 tenant_members 或 tenant_member_roles。初始平台管理员 MUST 不因平台角色获得初始租户的成员资格或租户域授权；后续租户管理能力 MUST 通过已有显式成员及角色分配流程建立。

#### Scenario: 平台身份不能直接使用租户接口
- **WHEN** 初始用户经显式 seed 设置凭据并登录后，直接指定初始租户访问租户管理接口
- **THEN** 请求因缺少 active 成员资格而拒绝；显式建立成员并分配本租户 tenant_admin 后才按既有规则允许

### Requirement: 既有身份冲突不被接管
首次应用该数据版本时，初始 tenant_code、username 或 email 任一被占用，或待插入常量 ID 已用于其他对象，迁移 MUST 整体失败，不覆盖状态、资料、凭据或既有授权，不将已有账号当作初始管理员。错误 MUST 仅包含固定冲突类别与非敏感版本标识。

#### Scenario: 同名对象已存在
- **WHEN** 尚未应用该数据版本的数据库已经存在 default 租户、platform.admin 用户或同邮箱用户，即使其资料与预期相同
- **THEN** migrate up 非零失败，原对象和授权保持原值，本数据版本不记录成功，不留下部分初始化数据

### Requirement: 兼容既有可信目录
与 SQL 快照具有相同稳定语义的 active 资源、权限及 active 系统角色 MUST 保留已有 ID 和资料，只插入缺失定义及模板关系。相同 code 的 scope、资源关联、action、系统角色属性不匹配、对象 disabled 或系统角色含模板外授权时 MUST 整体拒绝，不静默转换、恢复或扩大既有安全语义。

#### Scenario: 已执行过 seed
- **WHEN** 历史数据库已经执行 seed，但初始租户和用户标识未被占用且既有目录与系统角色兼容
- **THEN** 迁移复用既有目录及系统角色 ID，为新初始租户和初始用户创建必要数据，已有其他用户、租户、角色分配和凭据不变

#### Scenario: 安全语义冲突
- **WHEN** 同一资源 code 的 scope 不同、权限指向错误资源、系统角色被普通角色占名、目录已停用或系统角色存在模板外授权
- **THEN** 数据迁移失败且不修改既有定义或清理既有授权，要求先通过明确的运维修复或前向迁移解决冲突

### Requirement: 冻结标识与后续同步兼容
SQL 新增实体、关系和审计记录 MUST 使用由现有安全发号机制一次性预分配并冻结的正 Snowflake ID；MUST 不使用数据库自增、随机整数或 SQL 自制发号算法。完成初始化后，既有 seed MUST 能按 code 保留目录与系统角色 ID，并继续按既有规则维护目录和模板。

#### Scenario: 初始化后运行 seed
- **WHEN** 当前版本初始化完成，随后以独立合法 worker_id 连续执行两次相同版本裸 seed
- **THEN** 不重复创建初始租户、用户、目录、角色或角色权限，目录及系统角色 ID 保持稳定，不生成凭据或租户成员关系；密码初始化只发生于显式带参数调用
