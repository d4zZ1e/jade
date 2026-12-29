# 日志规范

tracing-subscriber 输出 stdout，生产 JSON、开发可读格式，EnvFilter 控制级别。记录 service/environment/version、event、UTC 时间、level、message；请求 span 关联 request_id、method、模板 route，结束记录 status_code/duration_ms，验证成功后才记录身份字段。未知身份字段省略。普通 4xx 不统一记为 ERROR。

受保护路由由独立 `access_log` 中间件在错误归一化及 Panic Recovery 外只记录一次最终响应；它位于请求 ID 上下文和请求 span 内。健康探针按安全规格走独立链路，不附带依赖型访问日志。

禁止记录密码、Token、Cookie、Authorization、API Key、数据库连接串、原始 URL 参数、完整请求响应体、敏感 SQL 参数或 Panic payload。数据库错误转换成固定类别，配置错误只含字段名；不得直接 Debug 配置、请求和凭证模型。新增 instrument 必须 skip_all 或显式 skip 敏感参数，再补白名单字段。serde skip_serializing 不能替代 Debug 脱敏。

异步调用使用 Instrument future/span，禁止跨 await 保留 entered guard。panic hook 仅记录固定事件和代码位置，不打印 payload/backtrace。审计不依赖运行日志过滤级别，见 audit.md。

JSON 与开发可读格式共享相同字段白名单；第三方依赖事件只保留可信请求 span，替换其原始字段/消息为 dependency.event，防止数据库 NOTICE 或 IO 消息泄露参数。所有记录补齐 event/message 与服务环境版本元信息。

每个错误响应记录一条 `http.error`：包含 request_id、status_code、error_code 和简短 error_message，4xx 为 WARN，5xx 为 ERROR。校验失败附加 validation_errors JSON 字符串，其中保留每个字段的 field/code/message，绝不包含输入值。

失败边界另记录 `http.error.detail`，以同一请求 span 的 request_id 关联摘要；字段为静态 stage、error_kind、source_chain JSON 字符串，以及可用的 sql_state 和 constraint。日志只提取数据库错误类型、SQLSTATE 和约束标识，不打印数据库消息、SQL 参数、连接串或原始错误 Debug。Panic 和超时只记录受控类别。上述字段均纳入日志白名单。
