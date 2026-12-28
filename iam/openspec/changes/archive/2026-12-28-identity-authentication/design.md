# Design

## Context

现有 `users` 保存全局身份，`user_credentials` 独立保存 Argon2id password 验证器，`CredentialService::verify_password` 已能验证凭据但尚未对外提供登录流程。`crates/core` 的 `SecurityBackend`、`IdentityEvidence` 与 HTTP Authentication 阶段已经存在，生产 `build_router` 当前固定装配 `DenyAll`。配置由 `iam-config::AppConfig` 分层加载，启动装配位于 `crates/cli/src/main.rs`。

本变更不新增数据库结构。Access Token 是自包含身份凭证，Refresh Token 只用于换取新的 Access Token；两者均使用现成 `jsonwebtoken` 库签名和验签。需求见 `specs/identity-authentication/spec.md`，动机见 `proposal.md`。

## Goals / Non-Goals

**Goals:**

- 用最小新增层次完成 password 登录、Refresh 和 Access Token 验证，不在 `auth` 模块复制用户查询、password 验证或 HTTP 安全机制。
- 将 `auth.jwt_secret` 保持在 `SecretString` 与认证组件内部，固定 HS256、声明校验和 Token 用途。
- 生产认证后端从 `DenyAll` 切换为可验证 Access Token，同时继续对没有独立授权依据的 Platform、Tenant、Internal 路由默认拒绝。
- 登录限流状态有界、使用可信 IP、在昂贵 Argon2 验证前执行，且不依赖多实例共享存储。

**Non-Goals:**

- 不实现注册、邮箱登录、找回或修改 password、登出、Refresh Token 轮换/消费、撤销列表、会话表或权限模型。
- 不实现密钥多版本轮换；更换 `auth.jwt_secret` 会使当前全部 Token 失效。
- 不把认证事件新增为持久化审计事实；沿用脱敏结构化安全日志，不改变既有审计事务语义。
- 不将已签发 Access Token 的每次请求做成用户状态查询；停用检查和 Refresh 资格在登录及刷新时执行。

## Decisions

### 1. 模块与装配

沿用 `api/src` 的扁平模块布局，在 `api/src/auth/` 增加 `domain.rs`、`service.rs`、`token.rs`、`security.rs`、`limiter.rs`、`dto.rs`、`handler.rs`、`router.rs`、`error.rs`。用户与凭据服务仍拥有数据访问和密码学验证，`AuthService` 只编排登录、刷新及 Token 签发。

`UserService` 增加仅供 crate 内认证调用的规范化与 username 查询入口；规范化复用现有 `normalize_username`，不另写第二套规则。`CredentialService` 增加仅供认证调用的登录验证入口：对 eligible 用户验证其真实 PHC 值，对不存在、停用或缺少凭据的候选使用由凭据模块持有的固定 dummy PHC 值完成一次等价 Argon2 验证。这样未知账号和错误 password 的主要计算成本一致，且 Argon2 细节仍只存在于 `credential` 模块。设置 password 时的 12～128 字节规则不变；登录对任意有界输入只返回统一认证失败，不因长度提前给出凭据规则提示。

`Services::new` 接收 `SecretString` 并构造私有 `AuthService`，CLI 从 `AppConfig.auth.jwt_secret` 转入；`AppState` 不公开 Secret 或可调试的 JWT key。生产 `build_router` 使用 `Services` 内的认证组件构造 `JwtSecurityBackend`，现有 `build_router_with_security<B>` 继续供测试替换安全后端。`JwtSecurityBackend` 实现现有 `SecurityBackend`：

- `authenticate` 仅解码并验证 `access` Token，成功返回 `IdentityEvidence { user_id, session_id: None, platform: false, internal: false }`。
- `membership` 返回 `TenantDenied`；`authorize` 只允许 `PrincipalScope::Authenticated` 且空权限的通用已认证路由，对 Platform、Tenant、Internal 和其他具名权限返回 `Forbidden`。

不新增认证 trait。JWT 编解码和限流是具体依赖，只有现有 `SecurityBackend` 是启动边界需要的抽象；额外接口只会增加测试与生产分叉。

### 2. 现有库与 Token 类型

Workspace 增加 `jsonwebtoken`，由它负责 JWS 编码、HS256 签名、Base64URL、JSON 声明和 `exp`/`aud`/`iss` 校验；项目只实现声明映射、密钥配置和失败映射。不得自行实现签名比较、JWT 解析或过期判断。实现时选择与 stable Rust 兼容的已发布版本并锁定于 `Cargo.lock`，算法固定为 `Algorithm::HS256`。

认证内部需要以下类型，而非把用途和时间散落为字符串：

- `TokenKind`：`Access` / `Refresh`，序列化为 `access` / `refresh`，用于签发时选受众和验证后拒绝接口混用。
- `TokenClaims`：可序列化 JWT payload，含 `iss`、`aud`、`sub`、`jti`、`iat`、`exp`、`token_type`；不含资料字段。该结构是外部协议映射，标准元组无法稳定表达具名字段。
- `TokenPair`：持有两个 `SecretString`，仅供签发流程和 DTO 显式 expose；不实现 `Debug`，避免普通日志或错误链输出 Token。两个 Token 分别需要存在，使用命名结构比 `(SecretString, SecretString)` 更难意外交换。
- `AuthService`：持有已验证的签发/解码密钥材料、共享 `LoginLimiter` 与用户/凭据服务句柄，暴露登录、刷新及只供认证后端使用的 Access 验证方法。不引入通用 `Clock` trait；TTL 是常量并以 `Utc::now()` 生成，过期测试用同库生成时间已过期的 Token。

固定常量为 `ACCESS_TOKEN_TTL_SECS = 86_400`、`REFRESH_TOKEN_TTL_SECS = 1_296_000`、`JWT_ISSUER = "iam-api"`；Access 与 Refresh 的 `aud` 分别为 `iam-api` 和 `iam-refresh`。`jti` 使用现有 `uuid` 的 UUID v7 字符串；它不是应用实体 ID，不改为 Snowflake。

签发先用同一个整数秒 `iat` 计算 `exp`，分别按用途编码。验证器按用途各自构造 `jsonwebtoken::Validation`：固定 HS256、要求标准声明、设置 issuer/audience、关闭不属于本流程的宽松校验；解码后再核对严格的 `TokenKind`，不信任 Token Header 的 `typ`。两种 Token 共用配置密钥，但受众和 `token_type` 双重隔离，Refresh Token 不能通过 Access 验证。

### 3. 登录、刷新与状态边界

`POST /api/v1/auth/login` 的 DTO 只含 `username: String` 与 `password: SecretString`，拒绝未知字段。流程为：提取有界输入 → 规范化并检查账号/IP 限流 → 查询用户名候选 → 由凭据服务执行一次真实或 dummy Argon2 验证 → 仅当 active、存在真实凭据且验证成功时签发 Token。成功后才能从用户 `id` 构造 `sub`；DTO 不接触凭据验证器。

数据库连接错误映射为脱敏 5xx；未知、停用、缺凭据与错误 password 在外部统一为 `AUTH.INVALID_CREDENTIALS`。用户名规范化在限流与查询前完成；不能先查数据库再限流，否则无效账号会绕过配额或被不同响应识别。限流键采用规范化 username 与 `RequestContext.client_ip`，无效用户名也可先按同一输入规则归入有限长度键，但最终仍返回统一认证失败。

`POST /api/v1/auth/refresh` 只接受 `refresh_token: SecretString`。先验证 Refresh JWT 与声明，再按 `sub` 查询仍存在的 active 用户，成功后只签发 Access Token。刷新只新增一次访问令牌，不写入数据库、不记录已用 `jti`，所以相同 Refresh Token 可重复使用直到 `exp`。这是无状态设计的有意结果，不在实现中伪装成一次性 Token。

Access Token 认证只做本地密码学与声明验证，不查询用户状态；停用用户不会登录或刷新，但此前签发的 Access Token 最多继续有效 1 天。若未来需要即时停用、改密失效或登出，需要另行引入受控撤销/版本状态；不能只靠 JWT 声明解决。文档与运行提示必须明确此边界。

### 4. Secret 配置与密钥生命周期

`iam-config` 增加 `AuthConfig { jwt_secret: Option<SecretString> }`，嵌入 `AppConfig`。使用可选值是因为 `migrate`、`seed` 无需认证配置；`Purpose::Serve | Purpose::Check` 校验必须为 `Some` 且 `expose_secret().as_bytes().len() >= 32`，不做 trim 或 Unicode 规范化。`APP_AUTH__JWT_SECRET` 沿用 Figment 的 `__` 嵌套规则覆盖文件值。

`AppConfig` 不增加 `Debug`，默认与示例 TOML 不包含可用密钥，`.env.example` 只展示变量名和占位说明。错误仍只返回字段名。CLI 在装配时把 `SecretString` 移入认证组件；`jsonwebtoken` 内部 key 不保证清零，因此以不可日志化的私有所有权和进程生命周期边界防护，不声称库内内存可验证擦除。更换 secret 后新进程拒绝旧 Token；滚动发布多个实例时必须先共享同一 secret，不能混用旧新值。

### 5. 限流、并发与错误

`LoginLimiter` 用单个短临界区 `std::sync::Mutex` 管理账号与 IP 两类固定时间窗口桶，键和窗口内计数在当前窗口外清理；总条目数受现有 `http.rate_limit_capacity` 上限约束，容量耗尽时 fail closed。检查与消费两个维度在同一临界区内完成，避免一个维度已扣但另一个拒绝；必须检查当前时刻是否超过账号 10 次/60 秒或 IP 30 次/60 秒。锁内不执行 `await`、数据库或 Argon2，也不跨请求保存 `RequestContext`。该状态仅随进程存在，单实例有界；多实例各自计数并在文档明示，不宣称全局额度。

登录 JSON 提取及既有 IP 前置限流仍先由 HTTP 层执行；认证专用限流随后在服务查询和 Argon2 前执行。可信代理层已把 `RequestContext.client_ip` 解析为可信来源，认证代码不读取原始转发 Header。Argon2 继续通过 `tokio::task::spawn_blocking` 在现位置运行，不占 Tokio worker；JWT HS256 小报文编码/验签在当前异步任务内完成。

保持 `Problem` 格式。认证模块映射 `INVALID_CREDENTIALS`、`INVALID_REFRESH_TOKEN` 为无内部原因的 401 并设置 `WWW-Authenticate: Bearer`；登录专用 429 保存准确的 `Retry-After` 秒数并复用统一字段结构。现有中间件认证失败仍使用 `AUTH.AUTHENTICATION_REQUIRED`。`jsonwebtoken` 的过期、签名、受众、格式等错误只在内部归为统一失败，不进入响应、Debug 或日志；数据库未知错误不泄露 SQLSTATE 原文。

### 6. 传输契约、测试与边界

登录与刷新均为 Public 业务路由，不需要 Access Token；其他路由才通过 `Authorization: Bearer` 使用 Token。响应经现有 `Success<T>` 包裹，Token 只在成功响应中出现一次，现有全局安全 Header 已提供 `Cache-Control: no-store`。OpenAPI 增加请求/响应 schema、`security: []`、两个路径及稳定错误，不新增 Cookie、查询参数 Token 或自定义身份 Header。

测试分三层：

1. 纯单元测试：声明字段/时限/用途、固定算法和受众、篡改/过期/interchange 拒绝、限流双维度/窗口恢复/容量上限、Secret 不进入 `Debug`。
2. 真实 PostgreSQL 集成测试：复用现有测试用户与凭据 fixture，覆盖成功、未知、停用、无凭据、错误 password、刷新重复使用、Refresh 作为 Access 拒绝和敏感哨兵；不新增迁移，不为测试添加生产后门。
3. HTTP 契约测试：验证 Public 声明、响应 DTO、401/429 Header、request_id、OpenAPI 与路由清单一致，以及有效 Access Token 能通过认证但仍不能绕过用户/凭据路由的 403 授权边界。

不进行真实时间等待来测试 1 天/15 天过期；使用同一 `jsonwebtoken` 库与测试 secret 构造相对当前时间已过期的 Token，仅验证本系统对库结果的拒绝与映射，不重复验证第三方 JWT 算法正确性。

## Risks / Trade-offs

- [无状态 Access/Refresh Token 无法撤销] → 明确 1 天/15 天窗口、无登出/轮换，并要求后续高风险场景另行增加撤销模型；不在本变更中声称即时失效。
- [Refresh Token 可重复使用] → 接受它是无消费状态的长期凭证；只允许换 Access Token，不能访问业务路由，15 天到期即失效。
- [共享 HS256 secret 的轮换会中断所有 Token，且库内 key 不保证清零] → 启动前统一注入、同步部署，禁止日志/调试暴露；多实例滚动必须先共享同一 secret。
- [登录账号维度额度可能被用于暂时阻断特定账号] → 额度很小且仅内存一小时窗口，不持久锁定；同时保留 IP 维度和 Argon2 成本，容量有界并 fail closed。
- [JWT 依赖与验证选项配置错误会形成算法或用途漏洞] → 固定 HS256 与两种用途各自的验证器，不读取调用者可指定算法；用篡改、过期和互换 Token 测试覆盖。
- [Access 认证不查询当前用户状态] → 文档明确刷新和重新登录才检查 active；若需要即时停用则应扩展设计，不能只修改文档假定其成立。

## Migration Plan

1. 先为每个部署环境准备至少 32 字节的高熵 `auth.jwt_secret`，通过只读配置或 Secret 环境变量注入；不提交默认值。
2. 发布包含 JWT 校验与认证路由的版本。`serve` 在连接数据库和监听前验证 secret；旧版本中没有已签发 JWT，因此首次启用无需迁移数据。
3. 客户端从登录响应保存两种 Token，只把 Access Token 放入 `Authorization: Bearer`，到期前用 Refresh 换取新的 Access Token。
4. 回滚到只含 `DenyAll` 的旧版本会停止接受新 Token，但无 schema 或数据回滚；若必须更换 secret，所有客户端需重新登录。
