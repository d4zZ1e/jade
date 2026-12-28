# HTTP 安全机制

业务路由必须进入私有字段 PolicyRouter，使用 policy_route 返回的 PolicyMethodRouter 显式声明 Public、Authenticated、Platform、Tenant 或 Internal。生产鉴权适配器 DenyAll：业务认证尚未实现，受保护路由不开放。Internal 同样要求验证。api 聚合实际路由，测试用路由不进入生产。TenantContext 无公开构造/反序列化入口，X-Tenant-ID 只作为选择输入。

请求进入时生成服务端 Snowflake Request ID，不回信客户端伪造值。顺序为 Request ID、独立 Access Log、Recovery、可信代理、安全 Header、CORS、Body Limit、Timeout、IP 限流、认证、租户归属、主体限流、授权、Handler。Access Log 位于错误归一化与 Recovery 外，记录最终响应且每次请求只输出一个 `http.access`；错误收尾补齐 Request ID/安全 Header/CORS，Panic 不返回 payload。发号无法安全继续时在处理副作用前关闭响应流，不使用假 ID。

健康探针是明确例外：不发号，不经过依赖型限流和认证；保留安全 Header、Recovery、短超时。live 仅表明进程活着，ready 检查数据库、进程内发号状态和生命周期，失败返回无 request_id 的脱敏 Problem Details。

CORS 默认不允许跨域。启用时 origin 必须精确列出，合法 OPTIONS 预检在认证前返回。客户端 IP 默认来自连接对端；只有对端在 trusted_proxies 内才解析 X-Forwarded-For，从右向左剥离可信代理，第一跳不可信地址作为客户端，非法或过长头退回对端。禁止直接信任请求提供的 IP。

生产在可信代理终止 HTTPS，设置 https_proxy=true 并限定代理网段/应用网络入口，启用 HSTS。未提供 Cookie 认证，后续引入时必须同时提供 CSRF 防护。

内存限流每实例独立：IP 与主体预算分离，主体预算在该实例全部路由间共享，过期清理且状态数量有上限。多副本不提供全局配额；后续登录增加账号/IP 双维度。限流 429 和 Retry-After，超时 504，body 超限 413。HTTP 取消不保证数据库副作用回滚，必须配合显式事务及 statement_timeout。

API 错误使用 application/problem+json 与稳定 MODULE.ERROR_NAME code；Json/Query/Path rejection 和 404/405 均统一，405 保留 Allow，401 返回 WWW-Authenticate。ID 为十进制字符串，时间 RFC3339 UTC，枚举 snake_case；金额使用十进制字符串或最小单位整数；DTO 必须使用白名单，凭证模型不直接序列化。PATCH 用 Missing/Null/Value 三态，破坏性变更升级 API 版本。
