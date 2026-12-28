# Tasks

## 1. 认证配置与依赖

- [x] 1.1 在 Workspace 增加成熟的 `jsonwebtoken` 依赖并复用现有 `uuid`/`secrecy`，仅为 `iam-config`、`iam-api` 启用实际需要的 features；用 `cargo check -p iam-config -p iam-api` 验证依赖图可离线构建，不引入第二套 JWT、HMAC 或签名实现。
- [x] 1.2 在 `iam-config` 增加含 `auth.jwt_secret: Option<SecretString>` 的 `AuthConfig`，接入 `AppConfig`、`APP_AUTH__JWT_SECRET`、`Purpose::Serve | Purpose::Check` 的必填与至少 32 字节校验，以及错误字段脱敏；用 `cargo test -p iam-config` 覆盖默认/文件/env 优先级、缺失、短密钥、`migrate status` 不要求和日志无哨兵。
- [x] 1.3 更新 `configs/default.toml`、`configs/development.toml`、`.env.example` 和 `docs/configuration.md`，确保仓库没有可用固定 secret，并给出本地注入与生产注入说明；用配置模板扫描及按文档执行 `APP_AUTH__JWT_SECRET=... cargo run -p iam-cli -- config check` 验证。

## 2. JWT 声明与库适配

- [x] 2.1 在 `api/src/auth/domain.rs` 定义 `TokenKind`、`TokenClaims`、`TokenPair`、固定 TTL、issuer/audience 与稳定的认证错误语义；用单元测试验证声明字段、两种用途和 `exp - iat` 分别为 86400/1296000 秒，并验证类型不通过 `Debug` 输出 Token。
- [x] 2.2 在 `api/src/auth/token.rs` 使用 `jsonwebtoken` 实现 HS256 签发与按用途验证，固定算法/issuer/audience、必需声明、时间校验和严格 `TokenKind`，不手写 JWT、Base64URL、签名比较或过期判断；用单元测试覆盖有效 Token、篡改签名、错误算法、过期、错误 issuer/audience、Access/Refresh 互换及 `jti` 唯一性。
- [x] 2.3 为签发、解码和验证错误建立不含 Token、声明原文或 `jsonwebtoken` 详细错误的内部映射；用敏感哨兵单元测试确认 Token 与 secret 不进入错误文本、Debug、`tracing` 事件或响应。

## 3. 登录、凭据复用与刷新

- [x] 3.1 扩展 `UserService` 的 crate 内查询入口，按现有 `normalize_username` 规范化后查询 `users`，不导出 repository 或另写规范化规则；用服务单元测试和真实 PostgreSQL 测试验证大小写/空白归一、未知用户与 disabled 状态读取。
- [x] 3.2 扩展 `CredentialService` 的 crate 内登录验证入口：eligible 用户验证真实 Argon2 PHC，未知、停用或缺凭据路径验证固定 dummy PHC，继续把阻塞验证放在 `spawn_blocking`；用真实 PostgreSQL 测试验证正确/错误 password、缺失凭据、停用和不存在账号走单一内部流程，且设置 password 的 12～128 字节规则不变。
- [x] 3.3 在 `api/src/auth/limiter.rs` 实现账号与可信 IP 双维度固定窗口限流，账号 10 次/分钟、IP 30 次/分钟，使用单一短临界区检查和消费，清理过期项并在 `http.rate_limit_capacity` 耗尽时拒绝；用注入时刻的单元测试覆盖第 11/31 次拒绝、窗口恢复、未知账号同额度、容量上限和锁内无异步工作。
- [x] 3.4 在 `api/src/auth/service.rs` 编排登录：输入限流先于查询与 Argon2，成功仅为 active 用户签发一对 JWT，所有失败统一为无效凭据，脱敏安全日志事件不包含原输入；用真实 PostgreSQL 集成测试覆盖登录成功、未知、错误 password、停用、无凭据、限流和敏感哨兵，并确认没有新增数据库迁移或 Token 表。
- [x] 3.5 实现 Refresh 流程：只验证 Refresh 用途 Token，按 `sub` 确认用户仍为 active，只签发新的 86400 秒 Access Token，原 Refresh Token 可重复使用；用真实 PostgreSQL 与 JWT 集成测试覆盖两次刷新、Access Token 冒充 Refresh、过期/篡改/未知/停用用户和不写入数据库。
- [x] 3.6 新增 `docs/authentication.md`，说明登录/刷新示例、Bearer 使用、精确有效期、统一错误、限流及“无状态 Token 不可撤销、不轮换、停用不即时失效”的边界；按文档请求示例核对字段与状态码，并验证不含任何真实或示例可用 secret。

## 4. HTTP 契约、认证中间件与生产装配

- [x] 4.1 在 `api/src/auth/{dto,handler,router,error}.rs` 注册 Public `POST /api/v1/auth/login` 和 `POST /api/v1/auth/refresh`，使用 `SecretString` 请求字段、`deny_unknown_fields`、统一 `Success<T>`/Problem 响应、401 `WWW-Authenticate: Bearer` 和登录 429 `Retry-After`；用 HTTP 契约测试验证响应字段、无 Token 回显、`Cache-Control: no-store`、可信 request_id 与未声明认证路由不出现。
- [x] 4.2 在 `api/src/auth/security.rs` 实现 `JwtSecurityBackend` 并接入 `Services::new`、`build_router` 与 CLI 启动装配：生产后端验证 Access Token，失败在 Handler 前返回 401；成功只产生普通 Authenticated 主体，Platform/Tenant/Internal 无独立授权仍为 403。用真实 HTTP/PostgreSQL 测试验证有效/过期/伪造/Refresh Token、默认拒绝、主体限流与授权顺序，不改变测试用 `build_router_with_security` 的注入能力。
- [x] 4.3 更新 `api/openapi.yaml`，增加两个 Public path、请求/响应 schema、Bearer 语义和相关 400/401/422/429/Problem 契约，不增加 Cookie、query Token 或虚构端点；用 OpenAPI 校验及现有路径/方法/安全声明一致性测试确认实现与文档一致。
- [x] 4.4 更新 `docs/http-security.md`、`docs/architecture.md`、`docs/credentials.md` 与 `README.md` 中过期的“无登录/生产固定 DenyAll”说明，记录认证模块边界、可信 IP 限流、单实例额度与 secret 配置；用文档链接、命令和示例审查确认没有承诺撤销、持久化审计或分布式限流。

## 5. 集成验收

- [x] 5.1 扩展真实 PostgreSQL 认证集成测试与 HTTP 黑盒测试，完整覆盖成功登录、签发后保护路由、刷新、统一失败、账号/IP 限流、配置短 secret、OpenAPI 漂移及 secret/password/Token 哨兵；在缺少真实数据库时保持失败而非跳过，并确认所有测试不依赖生产测试后门。
- [x] 5.2 运行 `cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、OpenAPI 校验和 `make check`；对真实 PostgreSQL 执行迁移状态及集成测试并记录实际结果，任何未执行或被环境阻塞的门禁如实保留未勾选。
