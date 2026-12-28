# snowflake-identifiers Specification

## Purpose

为实体、关联、审计、会话和请求提供统一且可安全交换的正整数标识，避免 JavaScript 精度丢失，并明确单实例部署前提。对时钟异常、序列耗尽、进程重启和 worker 冲突定义明确的失败边界。

## Requirements

### Requirement: 固定标识格式
应用 ID MUST 使用正数 i64 Snowflake，固定 UTC epoch 为 `2026-01-01T00:00:00Z`，布局为符号位 0、41 位毫秒差、10 位 worker、12 位序列；上线后不得变更。数据库使用 BIGINT，JSON/OpenAPI 使用十进制字符串。协议 trace/span、迁移版本、业务编码和密码学随机 Token 不适用本规则。

#### Scenario: 大整数往返
- **WHEN** 大于 JavaScript 安全整数范围的合法 ID 经 JSON、数据库和 API 往返
- **THEN** 数值逐位一致且 JSON 中始终为字符串，不接受 JSON number

#### Scenario: 非法 ID
- **WHEN** 输入 0、负数、溢出、空串、空白、符号、小数或指数表示
- **THEN** 在进入领域逻辑前拒绝输入，不发生截断或隐式转换

### Requirement: 线程安全且显式分配 worker
发号进程 MUST 使用现有 Snowflake 库的线程安全生成器并集中适配，项目内 MUST NOT 重复实现序列分配、位拼装及回拨算法；适配层仅维护 ID 输入输出契约、配置与进程内可用状态。当前 MUST 以单实例运行，部署 MUST 保证 worker 唯一；应用 MUST NOT 引入数据库 worker 锁、续租或持久化高水位。显式分配 0～1023 的唯一 worker_id，包括 Seed；禁止随机或 IP 哈希分配、UUID、数据库自增及随机降级。ID MUST 不被用作授权凭证，也不承诺跨 worker 严格全局递增。

#### Scenario: 并发和跨 worker
- **WHEN** 多线程同时发号且两个独立进程使用不同 worker
- **THEN** 全部成功生成的 ID 为合法正数且无重复

#### Scenario: 单实例更新
- **WHEN** 部署重建使用相同 worker 的服务
- **THEN** 部署先终止旧进程，再在时钟晚于旧进程最后发号时间后启动新进程；应用不自动检测重复 worker

### Requirement: 时钟与重启安全
生成器 MUST 在时钟回拨、序列耗尽、epoch 前时间或时间位溢出时有界等待或失败，禁止重复发号。进程内回拨 MUST 停用生成器并使 ready 失败；序列耗尽可重试。当前不持久化历史，MUST 明确不提供重启期间回拨安全保证；部署 MUST 避免同 worker 同毫秒重建及旧进程重叠。

#### Scenario: 序列耗尽与回拨
- **WHEN** 同毫秒请求超过 4096 个 ID 或时钟低于已发号时间
- **THEN** 只在安全时间内继续发号，否则返回类型化错误，无忙循环及无限等待

#### Scenario: 重启保证的边界
- **WHEN** 同 worker 在同一毫秒重建生成器，或重启时钟回到历史发号时间
- **THEN** 测试与文档明确指出可能重复，应用无历史高水位可用于自动检测；部署不得将此场景视为已获得安全保证

#### Scenario: 发号服务不可用
- **WHEN** 请求入口无法安全生成请求 ID
- **THEN** 服务在副作用前终止当前连接；时钟错误使发号器停用并转入不就绪状态，暂时序列耗尽允许后续重试，不伪造 ID 或继续处理副作用
