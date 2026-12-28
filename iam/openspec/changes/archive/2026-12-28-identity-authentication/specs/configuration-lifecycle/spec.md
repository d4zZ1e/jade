# Spec Delta

## ADDED Requirements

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
- **THEN** 除受控签名过程外，哨兵不出现在 stdout、stderr、Problem Details、审计或可调试公开类型中
