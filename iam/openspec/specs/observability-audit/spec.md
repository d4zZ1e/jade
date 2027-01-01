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

### Requirement: 详细错误日志
每个错误响应 MUST 记录结构化 `http.error` 摘要事件，包含 `request_id`、`status_code`、`error_code` 与简短 `error_message`；字段校验错误 MUST 在同一事件记录完整 `validation_errors`（每个字段的 `field`、`code`、`message`）。内部及依赖失败 MUST 在失败边界另记录与同一 `request_id` 关联的 `http.error.detail`，包含脱敏后的 `stage`、`error_kind`、`source_chain` 及可用的 `sql_state`、`constraint`。4xx 使用 WARN（不统一记为 ERROR），5xx 与映射为 5xx 的依赖异常使用 ERROR；新增字段 MUST 纳入日志白名单，仍遵守敏感信息保护。

#### Scenario: 字段校验错误日志
- **WHEN** 请求触发字段校验失败（例如密码长度、角色字段、状态枚举或分页参数非法）
- **THEN** HTTP 响应只包含简短 message、稳定 code、`data: null` 与 request_id；`http.error` 事件以 WARN 输出相同 request_id、status_code、error_code、error_message 及 `validation_errors` 中每个字段的 field、code、message 明细，且不包含原始密码或其他敏感哨兵值

#### Scenario: 内部错误原因与堆栈日志
- **WHEN** 数据库、密码学、审计、事务或其他内部依赖失败被映射为 500/503/504
- **THEN** `http.error` 以 ERROR 记录 request_id、status_code、error_code 与简短 error_message，`http.error.detail` 以相同 request_id 记录失败阶段、错误类别、来源链及可用的 SQLSTATE 或已知约束名；响应不暴露这些详情，日志不包含 SQL 参数、连接串、请求/响应正文、原始 Panic payload 或堆栈中的敏感值

#### Scenario: 日志级别与请求关联
- **WHEN** 同一请求分别产生普通 4xx 错误、5xx 错误、超时或 Panic 恢复
- **THEN** 每个错误响应均有一条可关联到该请求 request_id 的 `http.error` 摘要日志；普通 4xx 与映射为 4xx 的已知冲突记为 WARN 而不记为 ERROR，5xx、映射为 5xx 的依赖异常、超时与 Panic 记为 ERROR，存在内部细节时 `http.error.detail` 与摘要共享 request_id；access log 仍每次请求只记录一次最终状态与耗时

### Requirement: 审计接口与数据
系统 MUST 提供独立审计接口及持久化实现，不允许采样丢弃。事件 MUST 包含 Snowflake id、request_id、可选租户、actor_type、actor_id、action、resource_type、resource_id、before_data、after_data、result、failure_reason、created_at；前后数据与失败原因必须脱敏且受白名单约束。

#### Scenario: 审计数据库往返
- **WHEN** 持久化平台及租户事件后从真实 PostgreSQL 读取
- **THEN** 标识和 UTC 时间完整保留，租户边界正确，敏感前后数据不被存储，运行日志开关不影响事件

### Requirement: 审计事务语义
成功关键操作 MUST 与审计同事务提交；应用服务失败事件 MUST 在原事务回滚后独立持久化。审计写入失败不得被默默吞掉或以成功日志替代，本阶段 MUST 通过 fixture 验证这些语义。版本化 SQL 数据迁移的失败 MUST 由迁移任务非零退出及脱敏部署日志记录，不要求 SQL 在已回滚事务外另开业务审计事务；该例外 MUST 不适用于 HTTP 管理接口或既有可信 seed 服务的失败审计。

#### Scenario: 失败及审计存储故障
- **WHEN** fixture 操作回滚后记录失败事件，或成功路径审计写入故障
- **THEN** 前者保留失败事件且无业务写入，后者回滚业务并返回失败；独立失败审计故障产生脱敏安全告警且不伪报持久化成功

#### Scenario: SQL 迁移成功审计失败
- **WHEN** 初始化数据迁移已经执行部分 INSERT，但其成功审计写入失败
- **THEN** 整个数据版本回滚，没有残留业务变更、成功审计或成功迁移记录；部署日志记录失败且不得报告初始化完成

### Requirement: 授权配置审计
角色创建、更新、删除、角色权限授予/撤销以及成员或平台用户角色分配/取消 MUST 记录稳定审计动作。成功事件 MUST 与业务写入同事务提交；应用服务授权失败或事务回滚后 MUST 独立记录脱敏失败事件，版本化 SQL 迁移失败适用迁移任务的脱敏部署记录。审计 MUST 包含可信 actor、所属平台或租户域及受影响角色/授权资源标识；SQL 初始化成功事件 MUST 使用 system actor，不伪造已登录管理员，其中 `default` 的 `member.create` 与租户域 `role.assign` MUST 带目标 `tenant_id`。平台 HTTP 接口 MUST NOT 产生跨租户成员或租户角色管理事件；本地可信 `seed --tenant-admin-tenant-id ... --tenant-admin-user-id ...` 引导租户管理员时 MUST 使用 `actor_type = system`、`actor_id IS NULL` 与目标 `tenant_id`。

#### Scenario: 平台与租户 actor 归属
- **WHEN** 平台管理员修改平台角色，或租户管理员修改本租户角色与成员角色分配
- **THEN** 平台事件使用 actor_type = platform 且不伪造租户上下文；租户事件使用 actor_type = tenant、可信 tenant_id 和已验证用户 actor_id，不接受请求覆盖

#### Scenario: seed 租户管理员引导审计
- **WHEN** 本地可信 seed 为新租户建立首个 active 成员并授予 `tenant_admin`
- **THEN** 实际新增时分别以 `actor_type = system`、`actor_id IS NULL`、`tenant_id` 为目标租户记录 `member.create` 与 `role.assign` 成功事件；幂等重复不重复写成功审计，disabled/removed 成员被拒绝并记录 `tenant.bootstrap` 失败事件

#### Scenario: 成功与失败事务路径
- **WHEN** 角色授权成功提交，或业务写入后成功审计失败，或角色冲突在事务前被拒绝
- **THEN** 成功时业务与审计同时存在；审计失败时业务完全回滚；应用服务的冲突失败事件在回滚后独立存在，三者均不产生伪报成功记录

#### Scenario: 初始化授权系统审计
- **WHEN** SQL 数据迁移新增初始租户、用户、目录、系统角色、角色权限、初始平台管理员分配、`default` 成员及 `tenant_admin` 分配
- **THEN** 实际新增关系（`202612310001` 写入 71 条，含 `iam.initialize`）具有稳定动作、system actor、准确目标 ID 与相应域，`default` 成员和租户域角色事件带目标 `tenant_id`；快照仅含批准字段，不包含凭据、完整 SQL 或占位邮箱

#### Scenario: 租户总览权限迁移审计
- **WHEN** `202701010001` 新增 `iam:overview` 资源、`iam:overview:read` 权限并为既有 `tenant_admin` 系统角色补授该权限
- **THEN** 写入 1 条 `catalog.resource.sync`、1 条 `catalog.permission.sync`（`tenant_id IS NULL`），并为每个既有 `tenant_admin` 写入 1 条带目标 `tenant_id` 与角色 `resource_id` 的 `role.permission.grant` system 成功事件；新库默认租户完整迁移共 74 条审计，payload 仅含批准标量键且不含描述或 SQL

### Requirement: 授权审计白名单
授权审计的 `before_data`/`after_data` MUST 仅保留经批准的标量快照，例如 `code`、`name`、`status`、`version` 和权限编码；MUST NOT 保存完整请求体、扩展属性、权限目录备注中的自由文本、凭据、Token、Cookie 或原始 SQL 与约束错误。

#### Scenario: 未知字段与敏感哨兵
- **WHEN** 角色或授权请求携带未知字段、超长自由文本或唯一敏感哨兵并进入成功或失败审计路径
- **THEN** 审计中不出现哨兵或自由文本，只保留白名单标量与固定失败原因，仍可通过 request_id、actor 与资源 ID 关联事件
