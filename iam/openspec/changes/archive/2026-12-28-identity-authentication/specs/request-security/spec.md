# Spec Delta

## ADDED Requirements

### Requirement: Access Token 接入认证中间件
生产认证后端 MUST 在现有 Authentication 阶段验证 Bearer Access Token，并在失败时不构造主体、不执行租户解析、主体限流、Authorization 或 Handler。验证成功 MUST 继续经过主体限流与路由授权；客户端自定义身份 Header、`X-Tenant-ID` 或 Refresh Token 均不得替代有效 Access Token。

#### Scenario: 伪造令牌无副作用
- **WHEN** 客户端以伪造 Access Token、有效 Refresh Token、过期 Access Token 或自定义身份 Header 访问受保护路由
- **THEN** Handler 不执行、数据库无业务写入，响应为带可信 request_id 的 401 和 `WWW-Authenticate: Bearer`

#### Scenario: 已验证主体仍受后续检查
- **WHEN** 客户端使用有效 Access Token 访问受保护路由
- **THEN** 认证成功后仍按既有顺序执行主体限流、租户与策略检查以及路由权限授权，令牌本身不跳过任何检查

### Requirement: 登录限流使用可信网络身份
登录专用限流 MUST 使用现有 Trusted Proxy 解析后的 `RequestContext.client_ip`，不得直接信任 `X-Forwarded-For`。账号维度 MUST 使用与用户表一致的规范化 username；限流状态 MUST 有容量上限、清理过期项，并明确仅提供单实例内存保证。

#### Scenario: 不可信转发头不能切换额度
- **WHEN** 非可信对端伪造不同的 `X-Forwarded-For` 并重复登录
- **THEN** 请求仍归入同一可信 client_ip 额度，达到阈值后返回 429

#### Scenario: 状态有界与多实例边界
- **WHEN** 唯一 username 或 IP 键持续增加并超过配置容量，或同一 Refresh/登录凭证被发送到两个实例
- **THEN** 实例不无限增长内存并在容量耗尽时保持限流拒绝，文档明确额度不跨实例共享
