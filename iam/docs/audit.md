# 审计接口

AuditEvent 由 api/audit 维护，与运行日志独立，不接受外部请求直接提交事件。事件 id、租户、actor 与资源等实体 ID 使用统一 Snowflake 生成器；`request_id` 是服务端 RFC 9562 UUID v7 关联标识，入库到 `audit_events.request_id UUID`，与实体主键相互独立；时间为 UTC。平台/系统事件可无 tenant_id；租户事件必须包含 tenant_id 和 actor_id。

成功关键操作在同一 SQLx 事务内调用 AuditService::record_success，传入同一个事务连接，然后一起 commit。审计失败必须使业务事务失败；禁止吞掉错误或记录一条普通成功日志替代。

失败业务操作先 rollback，再调用 record_failure 独立事务持久化。记录失败原因使用固定 FailureReason，不接收原始异常字符串。持久化失败显式返回错误并发出 audit.persistence_failed 脱敏告警；本阶段不宣称具备可靠队列。

before_data/after_data 在入库前只保留 code/name/status/version 白名单标量，嵌套对象和数组不被信任，其他字段剔除。事件不受 EnvFilter、运行日志级别或后续采样策略影响。

## 租户与成员审计

租户创建与更新使用平台 actor：`actor_type` 为 `platform`，`actor_id` 来自已验证平台主体，动作为 `tenant.create`、`tenant.update`。成员创建、状态更新与显式恢复使用动作 `member.create`、`member.update`、`member.restore`，成功事件与业务写入处于同一事务，审计失败必须回滚业务。

- 平台成员入口：`actor_type` 为 `platform`，`actor_id` 为平台主体，`tenant_id` 记录路径中的目标租户。
- 租户内成员入口：`actor_type` 为 `tenant`，`tenant_id` 来自可信 `TenantContext`，`actor_id` 为已验证用户身份；不接受请求体或 Header 覆盖。

租户与成员事件的 `before_data`/`after_data` 仅写入白名单标量 `status`，不记录租户 `code`、`name`、username、email、原始 SQL 错误或约束文本。同步幂等的成员 PATCH 不产生成功审计；非法转换与冲突在回滚后独立写入脱敏失败审计，`failure_reason` 仅使用固定枚举。`resolve_active` 的拒绝不产生成员审计或额外泄露原因。
