# 审计接口

AuditEvent 由 api/audit 维护，与运行日志独立，不接受外部请求直接提交事件。所有 ID 使用统一生成器，时间为 UTC。平台/系统事件可无 tenant_id；租户事件必须包含 tenant_id 和 actor_id。

成功关键操作在同一 SQLx 事务内调用 AuditService::record_success，传入同一个事务连接，然后一起 commit。审计失败必须使业务事务失败；禁止吞掉错误或记录一条普通成功日志替代。

失败业务操作先 rollback，再调用 record_failure 独立事务持久化。记录失败原因使用固定 FailureReason，不接收原始异常字符串。持久化失败显式返回错误并发出 audit.persistence_failed 脱敏告警；本阶段不宣称具备可靠队列。

before_data/after_data 在入库前只保留 code/name/status/version 白名单标量，嵌套对象和数组不被信任，其他字段剔除。事件不受 EnvFilter、运行日志级别或后续采样策略影响。
