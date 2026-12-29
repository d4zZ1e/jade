# Spec Delta

## ADDED Requirements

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
