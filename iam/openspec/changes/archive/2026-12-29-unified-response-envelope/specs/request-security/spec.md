# Spec Delta

## MODIFIED Requirements

### Requirement: 中间件顺序及错误装饰
入站逻辑顺序 MUST 为 Request ID、Access Log、Panic Recovery、Trusted Proxy、Security Headers、CORS、Body Limit、Timeout、IP 限流、Authentication、Tenant Context、主体限流、Authorization、Handler。Access Log MUST 包裹 Recovery；全部正常及错误响应（含健康探针）MUST 含服务端生成的 UUID v7 Request ID、统一响应信封与必要安全 Header，回显输入不得覆盖可信 ID；健康探针不经过依赖型限流、认证或租户解析。

#### Scenario: 异常路径及实际顺序
- **WHEN** 测试正常、404、405、Panic、超时和过大 body 请求
- **THEN** 观测到声明的顺序，每个响应携带一致 UUID v7 Request ID、安全 Header 及统一成功/错误信封，Panic 响应不包含堆栈或敏感 payload

#### Scenario: 健康探针同样携带可信请求 ID
- **WHEN** 请求 `/health/live` 或 `/health/ready`
- **THEN** 响应生成独立 UUID v7 request_id 并写入统一信封与 x-request-id Header，不执行认证、租户解析或依赖型限流
