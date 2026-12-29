# Spec Delta

## ADDED Requirements

### Requirement: seed 密码参数及按需执行
seed MUST 提供可选命令行参数 --initial-admin-password <password>，该值只用于初始管理员凭据服务，不作为通用配置覆盖、不设默认值、不从迁移文件读取。该参数 MUST 与 --platform-admin-user-id 互斥，避免将凭据目标与角色分配目标混淆；两个选项分别执行时保留各自语义。无新参数的既有命令 MUST 保持兼容，seed 仍要求独立 worker_id、完整迁移和数据库配置，不要求 JWT 密钥，不启动 HTTP。

#### Scenario: 显式设置初始密码
- **WHEN** 有效数据库和独立 worker_id 已配置，未提供 JWT，执行带合法初始密码的 seed
- **THEN** 命令先校验输入，再运行既有目录/角色同步和可选凭据初始化，不因 JWT 缺失失败，不将密码写入 AppConfig 或输出

#### Scenario: 原有参数不改变凭据目标
- **WHEN** 单独执行 seed --platform-admin-user-id <id> 或裸 seed
- **THEN** 不初始化密码凭据；同时提供两个管理员相关选项时，在连接数据库和业务副作用前返回脱敏参数冲突错误

### Requirement: CLI 密码校验与输出保护
密码参数 MUST 按原始 UTF-8 字节校验 12～128 字节，不 trim；缺值、重复值、非法长度、冲突选项或未知参数失败 MUST 非零退出，应用输出 MUST 不回显密码、整个 argv 或验证器。CLI 参数结构 MUST 避免敏感 Debug，help MUST 无需配置或数据库即可显示用法且不显示真实参数值。

#### Scenario: 参数错误不回显
- **WHEN** 在合法密码、缺值、重复参数、错误位置或未知参数场景中放入唯一敏感哨兵
- **THEN** stdout、stderr、应用日志、Panic 和审计都不含哨兵；非法输入在连接数据库及目录同步前失败

#### Scenario: 成功输出白名单
- **WHEN** 初始化创建成功或凭据已经存在
- **THEN** 命令只报告固定创建/已存在状态和白名单 ID，不输出输入密码、凭据哈希或完整参数结构
