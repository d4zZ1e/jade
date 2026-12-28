# Spec Delta

## MODIFIED Requirements

### Requirement: 可信请求上下文
系统 MUST 在服务端完成身份校验后才能构造可信主体和租户上下文。上下文 MUST 仅存在于请求内，含 request_id、可选 trace_id、主体、租户、成员、会话、scope、client_ip、started_at；平台与租户主体必须可区分。`Tenant` 策略 MUST 仅在全局用户、租户和成员均为 `active` 时构造租户上下文，成员 ID MUST 来自唯一成员关系；`X-Tenant-ID` 只可作为选择输入。普通业务不得直接构造可信主体或 TenantContext。

#### Scenario: 租户选择不等于授权
- **WHEN** 已验证用户选择不属于自己的租户，或全局用户、租户、成员任一为 disabled/removed，或未认证请求携带租户/主体 Header
- **THEN** 不生成可信 TenantContext，租户解析按拒绝处理、未认证按 401 处理，后续仓储与 Handler 均不执行

#### Scenario: 有效成员建立租户上下文
- **WHEN** 已认证的 active 全局用户选择自己唯一的 active 成员关系且租户为 active，并通过后续授权
- **THEN** 只在该请求内生成包含该 tenant_id、member_id 与用户身份的 TenantContext，响应和日志不得接受客户端伪造值

### Requirement: Access Token 接入认证中间件
生产认证后端 MUST 在现有 Authentication 阶段验证 Bearer Access Token，并在失败时不构造主体、不执行租户解析、主体限流、Authorization 或 Handler。验证成功 MUST 继续经过主体限流、数据库成员解析与路由授权；客户端自定义身份 Header、`X-Tenant-ID` 或 Refresh Token 均不得替代有效 Access Token 或有效成员关系。

#### Scenario: 伪造令牌无副作用
- **WHEN** 客户端以伪造 Access Token、有效 Refresh Token、过期 Access Token 或自定义身份 Header 访问受保护路由
- **THEN** Handler 不执行、数据库无业务写入，响应为带可信 request_id 的 401 和 `WWW-Authenticate: Bearer`

#### Scenario: 已验证主体仍受后续检查
- **WHEN** 客户端使用有效 Access Token 访问受保护路由
- **THEN** 认证成功后仍按既有顺序执行主体限流、租户归属与策略检查以及路由权限授权，令牌本身不跳过任何检查

#### Scenario: 成员状态实时影响租户上下文
- **WHEN** 用户的成员关系或租户随后变为 disabled/removed，用户再使用尚未过期的 Access Token 发起租户请求
- **THEN** 成员解析在 Handler 前拒绝且不构造 TenantContext，客户端 Header 不能绕过；正在执行的其他请求不声称被即时撤销
