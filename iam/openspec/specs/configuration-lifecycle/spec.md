# configuration-lifecycle Specification

## Purpose

为开发、测试和生产提供一致且不泄露密钥的配置及进程生命周期契约。使运维可以独立校验配置、执行迁移和启动服务，并通过健康检查与信号关闭明确判断服务的可用状态。

## Requirements

### Requirement: 配置合并与校验
系统 MUST 按类型默认值、default.toml、环境 TOML、APP_ 环境变量、显式非敏感 CLI 覆盖的顺序加载强类型配置，支持 `__` 嵌套字段。系统 MUST 校验范围及跨字段约束，缺少必填生产配置立即失败，禁止打印完整配置及密钥。

#### Scenario: 覆盖顺序
- **WHEN** 文件与 `APP_DATABASE__MAX_CONNECTIONS` 同时设置同一字段
- **THEN** 环境变量覆盖文件，显式 CLI 覆盖仅影响其声明的非敏感字段，未显式提供的 CLI 默认值不覆盖已有配置

#### Scenario: 非法生产配置
- **WHEN** worker_id 缺失、连接池 min 大于 max 或生产 TLS 校验未启用
- **THEN** 相关命令在产生副作用前以非零退出码失败，并仅输出字段名与脱敏原因

### Requirement: 命令按需加载
二进制 MUST 提供全局 `--env`、`--config-dir` 及 `serve`、`migrate up/status/down --steps`、`seed`、`config check` 子命令，使用 clap derive，所有层级提供 help。命令 MUST 仅加载所需依赖，失败返回非零退出码；serve 不得自动迁移。

#### Scenario: 离线配置检查
- **WHEN** 数据库不可达时执行 help 或提供有效配置执行 `config check`
- **THEN** 命令无需建立数据库连接即可完成，配置检查不显示密钥，help 不要求配置文件存在

#### Scenario: 未迁移数据库启动
- **WHEN** 对未准备好的数据库执行 serve
- **THEN** 不执行 DDL 或自动修复迁移，服务不得报告 ready

### Requirement: 启动与健康检查
系统 MUST 按配置、日志、连接池、服务、路由、监听器顺序启动。`GET /health/live` MUST 仅反映进程存活；`GET /health/ready` MUST 有界检查必要依赖及服务状态，不可用返回 503，不暴露数据库细节。

#### Scenario: 依赖中断
- **WHEN** 已运行服务的 PostgreSQL 断开
- **THEN** live 保持可用，ready 在有界时间内返回 503 和统一错误响应

### Requirement: 健康探针独立于发号依赖
健康探针 MUST 不依赖 Snowflake 发号器，不经过依赖型限流、认证或租户解析；MUST 保留安全 Header、Panic Recovery 和短超时。每次健康探针请求 MUST 独立生成 UUID v7 `request_id` 并返回统一响应信封：live/ready 成功为 HTTP 200 与 `{"code":200,"message":"success","data":{"status":"alive|ready"},"request_id":"<uuid-v7>"}`，ready 不可用返回 HTTP 503 与无内部细节的统一错误信封（含 request_id、`code: COMMON.UNAVAILABLE`、简短 message、`data: null`）；405 与超时同样使用统一错误信封并保留 Allow 等 Header。

#### Scenario: 发号器停用后探针仍可响应
- **WHEN** 进程内发号器因时钟错误停用
- **THEN** live 仍返回 200 统一成功信封并携带独立 request_id，ready 有界返回 503 统一错误信封并携带独立 request_id，业务请求安全拒绝；数据库中断同样使 ready 返回 503，但不直接停用发号器

### Requirement: 限时优雅关闭
系统 MUST 在 SIGTERM 或 Ctrl-C 后标记不就绪、停止接收新请求、限时等待在途请求并关闭连接池；默认关闭期限 15 秒。阻塞及 CPU 密集任务 MUST 不占用 Tokio worker 长时间执行。

#### Scenario: 正常和超时请求关闭
- **WHEN** 存在短请求及超过关闭期限的长请求时收到 SIGTERM
- **THEN** 短请求可完成，长请求不使进程无限等待，池关闭与后台任务退出受总期限约束

### Requirement: JWT Secret 配置与校验
系统 MUST 通过 `auth.jwt_secret` 读取 JWT 签名密钥，并遵循现有配置优先级；环境变量名为 `APP_AUTH__JWT_SECRET`。`serve` 与 `config check` MUST 要求密钥存在且原始字节长度至少为 32，缺失或过短时在启动监听和数据库连接前失败；`migrate` 与 `seed` 不需要该密钥。

#### Scenario: 环境变量覆盖
- **WHEN** 配置文件与 `APP_AUTH__JWT_SECRET` 同时提供不同的合法密钥并加载服务配置
- **THEN** 环境变量值生效，且命令成功输出不包含任一密钥值

#### Scenario: 缺失或过短密钥
- **WHEN** 对缺失、空串或不足 32 字节的 `auth.jwt_secret` 执行 `config check` 或 `serve`
- **THEN** 命令以非零状态失败，仅指出配置字段无效，不启动监听或连接数据库，也不回显密钥内容

#### Scenario: 非认证命令可离线迁移
- **WHEN** 未提供 `auth.jwt_secret` 但其余迁移配置合法时执行 `migrate status`
- **THEN** 配置校验不因认证密钥而失败

### Requirement: JWT Secret 不得泄露
默认与示例配置 MUST NOT 包含可用的固定密钥。配置错误、结构化日志、调试输出、HTTP 响应和审计 MUST NOT 包含 `auth.jwt_secret` 原值；运行时只向认证组件暴露构造后的密钥材料，不通过 `AppState` 或公开 DTO 暴露原始配置字符串。

#### Scenario: 配置哨兵扫描
- **WHEN** 将唯一哨兵设置为 `auth.jwt_secret` 后执行配置加载、配置失败、服务启动与认证请求
- **THEN** 除受控签名过程外，哨兵不出现在 stdout、stderr、统一响应信封、审计或可调试公开类型中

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
