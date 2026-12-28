# Proposal

## Why

当前系统已经可以管理全局用户和独立 password 凭据，但没有任何可用的登录入口，生产路由也只能以 `DenyAll` 拒绝全部受保护请求。需要补上账号 password 认证和两种 JWT 的签发、刷新及 Access Token 验证闭环，同时严格复用现有凭据验证、HTTP 安全边界与成熟 JWT 库。

## What Changes

- 新增 Public 路由 `POST /api/v1/auth/login`，按规范化 `username` 和 password 验证启用中的全局用户，并签发 Access Token 与 Refresh Token。
- Access Token 有效期固定为 1 天，Refresh Token 有效期固定为 15 天；Access Token 用于 `Authorization: Bearer <token>`，Refresh Token 只能用于 `POST /api/v1/auth/refresh` 换取新的 Access Token。
- 使用现成 `jsonwebtoken` 库完成 JWT 编码、签名、验签和标准时间声明校验，固定 `HS256`；不手写 JWT、Base64URL、HMAC、签名比较或时间校验。
- 在认证配置中增加可配置的 `auth.jwt_secret`，可通过 `APP_AUTH__JWT_SECRET` 注入。`serve` 与 `config check` 要求该值至少 32 字节，密钥不进入默认配置、错误、日志、响应或测试快照。
- 令牌通过 `sub`、`jti`、`iss`、`aud`、`iat`、`exp` 与 `token_type` 表达身份、用途和期限；验证时固定算法、受众和令牌类型，拒绝过期、接口混用及伪造令牌。
- 登录对未知账号、错误 password、停用账号和缺失凭据返回统一错误，并复用 `CredentialService` 完成 Argon2 验证；增加按规范化账号与可信客户端 IP 的双维度有界限流。
- 将 Access Token 验证接入现有 `SecurityBackend`，未携带、格式错误、签名错误、过期或非 Access Token 一律默认拒绝；平台与内部主体权限仍不因持有登录令牌而获得。
- 更新现有 `api-contracts`、`configuration-lifecycle` 和 `request-security` 规格，补齐 OpenAPI、配置文档和真实 PostgreSQL／JWT 集成测试。
- 本变更不包含注册、邮箱登录、Cookie 会话、登出、Refresh Token 轮换、服务端撤销或权限模型；因此无状态令牌在到期前无法因用户停用或改密而立即失效，Refresh Token 在 15 天到期前可重复换取 Access Token。

## Capabilities

### New Capabilities

- `identity-authentication`: 账号 password 登录、JWT 声明与验证、Access/Refresh 生命周期、错误语义、限流及与可信请求上下文的边界。

### Modified Capabilities

- `api-contracts`: 开放 `/api/v1/auth/login` 与 `/api/v1/auth/refresh`，并定义 Public 声明、登录与刷新响应、Bearer 使用方式和认证错误。
- `configuration-lifecycle`: 增加 `auth.jwt_secret` 的分层加载、必填范围校验和不泄露约束。
- `request-security`: 将 JWT Access Token 验证接入认证中间件，并落实登录的账号与 IP 双维度有界限流。

## Impact

- 主要代码位于 `api/src/auth/`、`api/src/user/`、`api/src/credential/`、`api/src/state.rs`、`api/src/router.rs` 和 `crates/cli/src/main.rs`；Access Token 验证适配现有 `iam_core::SecurityBackend`。
- 新增 `jsonwebtoken` 依赖，并复用现有 `secrecy`、`uuid`、`chrono`、Argon2 与 HTTP 安全中间件；不新增数据库表或迁移，不把 JWT 纳入 Snowflake ID 规则。
- 修改 `crates/config`、配置样例、`crates/cli` 的认证组件装配、`api/openapi.yaml`、README 与运维文档。
- 生产组合由 `DenyAll` 改为可验证 Access Token 的认证后端；未知平台/租户授权继续拒绝，避免把“已认证”误当作“有管理权限”。
