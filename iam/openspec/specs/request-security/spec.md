# request-security Specification

## Purpose

为所有 HTTP 请求提供默认拒绝且可验证的身份、租户与授权边界，避免客户端 Header 被当作可信身份。统一请求保护机制及错误路径，使未实现业务鉴权的工程底座仍具备明确的安全行为。

## Requirements

### Requirement: 路由显式安全声明
每条路由 MUST 声明 Public、Authenticated、Platform、Tenant 或 Internal 策略；未声明路由不得开放，鉴权未实现的受保护路由 MUST 默认拒绝。Internal 不得仅凭路径或私网地址免认证。健康检查 MUST 显式为 Public，未匹配路由仍返回统一 404。

#### Scenario: 默认拒绝与无副作用
- **WHEN** 测试装配受保护或未声明策略的路由，并提供伪造 Bearer 与 X-Tenant-ID
- **THEN** 受保护路由拒绝且 Handler 不执行，未声明路由构建失败或不可访问，不产生业务副作用

### Requirement: 可信请求上下文
系统 MUST 在服务端完成身份校验后才能构造可信主体和租户上下文。上下文 MUST 仅存在于请求内，含 request_id、可选 trace_id、主体、租户、成员、会话、scope、client_ip、started_at；平台与租户主体必须可区分。普通业务不得直接构造可信主体或 TenantContext。

#### Scenario: 租户选择不等于授权
- **WHEN** 已验证用户选择不属于自己的租户，或未认证请求携带租户/主体 Header
- **THEN** 不生成可信 TenantContext，分别按租户拒绝或未认证处理，后续仓储不可执行

### Requirement: 中间件顺序及错误装饰
入站逻辑顺序 MUST 为 Request ID、Access Log、Panic Recovery、Trusted Proxy、Security Headers、CORS、Body Limit、Timeout、IP 限流、Authentication、Tenant Context、主体限流、Authorization、Handler。Access Log MUST 包裹 Recovery；除独立健康探针外，正常及错误响应 MUST 含服务端 Snowflake Request ID 与必要安全 Header，回显输入不得覆盖可信 ID。

#### Scenario: 异常路径及实际顺序
- **WHEN** 测试正常、404、405、Panic、超时和过大 body 请求
- **THEN** 观测到声明的顺序，每个响应携带一致 Request ID、安全 Header 及统一错误格式，Panic 响应不包含堆栈或敏感 payload

### Requirement: 超时与请求体限制
普通请求默认 MUST 限时 30 秒，JSON body 最大 2 MiB；超时返回 504，超限返回 413。HTTP 取消不得被当作数据库副作用已回滚的保证。

#### Scenario: 已知与流式 body 超限
- **WHEN** Content-Length 声明超限或 chunked body 实际超过上限
- **THEN** 都返回 413 且不调用业务服务，不因仅检查声明长度而绕过限制

### Requirement: CORS 与可信代理
CORS MUST 默认不允许跨域，仅允许显式配置的来源、方法和 Header；有效预检 MUST 在业务鉴权前处理。client_ip MUST 默认取连接对端，只在明确可信代理链规则下解析转发头。生产 MUST 使用 HTTPS 与 HSTS；启用 Cookie 认证时 MUST 提供 CSRF 防护。

#### Scenario: 预检和代理伪造
- **WHEN** 允许来源发送预检，或不可信对端伪造 X-Forwarded-For
- **THEN** 预检按配置响应且不要求业务身份，伪造头不改变实际 client_ip，未允许来源不获得跨域许可

### Requirement: 有界限流
系统 MUST 在认证前按可信 client_ip 限流、认证后按主体限流，普通 API 默认每主体每秒 100 次；限流返回 429 和适当 Retry-After。内存实现 MUST 限制状态数量并清理过期项；多实例部署 MUST 明示其非全局保证。后续登录路由 MUST 增加账号与 IP 双维度限流。

#### Scenario: 限流隔离与恢复
- **WHEN** 某主体或 IP 耗尽额度，另一个主体或 IP 发起请求，随后窗口恢复
- **THEN** 超额者收到统一 429，其余请求不错误共享主体额度，窗口恢复后可继续访问且状态内存有界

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
