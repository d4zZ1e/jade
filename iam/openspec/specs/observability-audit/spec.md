# observability-audit Specification

## Purpose

为故障诊断、安全追踪和合规审计提供可关联且保护敏感信息的记录。区分可观测性日志与必须持久化的审计事实，确保异步请求关联正确，关键操作不会因日志采样或事务失败丢失审计语义。

## Requirements

### Requirement: 结构化关联日志
日志 MUST 输出 stdout，生产使用 JSON、开发可读格式，支持级别过滤，时间为 UTC。标准字段 MUST 包括 service、environment、version、event、message，并在请求事件中包括 request_id、method、route、status_code、duration_ms；可用时包含 trace_id、tenant_id、user_id、member_id，未知身份字段省略。普通 4xx 不统一视为 ERROR。

#### Scenario: 异步与异常请求关联
- **WHEN** 并发请求包含成功、权限拒绝、超时和 Panic
- **THEN** 每次请求日志关联各自 ID，Access Log 记录最终状态与耗时，route 使用模板而非敏感原始 URL，异步调用不串用上下文

### Requirement: 敏感信息白名单
运行日志、安全日志、错误和 Panic 记录 MUST 使用字段白名单，不得包含密码、Token、Cookie、Authorization、API Key、连接串、完整请求响应体和敏感 SQL 参数。Debug 与错误链 MUST 同样脱敏。

#### Scenario: 敏感哨兵扫描
- **WHEN** 将唯一敏感哨兵放入请求头、body、URL、配置、SQL 参数和 Panic payload 后捕获日志及错误输出
- **THEN** 所有输出均不包含哨兵值，仍有可定位事件、请求 ID 和脱敏失败类型

### Requirement: 审计接口与数据
系统 MUST 提供独立审计接口及持久化实现，不允许采样丢弃。事件 MUST 包含 Snowflake id、request_id、可选租户、actor_type、actor_id、action、resource_type、resource_id、before_data、after_data、result、failure_reason、created_at；前后数据与失败原因必须脱敏且受白名单约束。

#### Scenario: 审计数据库往返
- **WHEN** 持久化平台及租户事件后从真实 PostgreSQL 读取
- **THEN** 标识和 UTC 时间完整保留，租户边界正确，敏感前后数据不被存储，运行日志开关不影响事件

### Requirement: 审计事务语义
成功关键操作 MUST 与审计同事务提交；失败事件 MUST 在原事务回滚后独立持久化。审计写入失败不得被默默吞掉或以成功日志替代，本阶段 MUST 通过 fixture 验证这些语义。

#### Scenario: 失败及审计存储故障
- **WHEN** fixture 操作回滚后记录失败事件，或成功路径审计写入故障
- **THEN** 前者保留失败事件且无业务写入，后者回滚业务并返回失败；独立失败审计故障产生脱敏安全告警且不伪报持久化成功
