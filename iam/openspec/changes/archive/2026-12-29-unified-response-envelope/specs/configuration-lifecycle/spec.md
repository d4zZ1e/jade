# Spec Delta

## MODIFIED Requirements

### Requirement: 健康探针独立于发号依赖
健康探针 MUST 不依赖 Snowflake 发号器，不经过依赖型限流、认证或租户解析；MUST 保留安全 Header、Panic Recovery 和短超时。每次健康探针请求 MUST 独立生成 UUID v7 `request_id` 并返回统一响应信封：live/ready 成功为 HTTP 200 与 `{"code":200,"message":"success","data":{"status":"alive|ready"},"request_id":"<uuid-v7>"}`，ready 不可用返回 HTTP 503 与无内部细节的统一错误信封（含 request_id、`code: COMMON.UNAVAILABLE`、简短 message、`data: null`）；405 与超时同样使用统一错误信封并保留 Allow 等 Header。

#### Scenario: 发号器停用后探针仍可响应
- **WHEN** 进程内发号器因时钟错误停用
- **THEN** live 仍返回 200 统一成功信封并携带独立 request_id，ready 有界返回 503 统一错误信封并携带独立 request_id，业务请求安全拒绝；数据库中断同样使 ready 返回 503，但不直接停用发号器

### Requirement: JWT Secret 不得泄露
默认与示例配置 MUST NOT 包含可用的固定密钥。配置错误、结构化日志、调试输出、HTTP 响应和审计 MUST NOT 包含 `auth.jwt_secret` 原值；运行时只向认证组件暴露构造后的密钥材料，不通过 `AppState` 或公开 DTO 暴露原始配置字符串。

#### Scenario: 配置哨兵扫描
- **WHEN** 将唯一哨兵设置为 `auth.jwt_secret` 后执行配置加载、配置失败、服务启动与认证请求
- **THEN** 除受控签名过程外，哨兵不出现在 stdout、stderr、统一响应信封、审计或可调试公开类型中
