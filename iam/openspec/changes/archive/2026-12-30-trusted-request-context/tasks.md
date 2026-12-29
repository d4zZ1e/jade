# Tasks

## 1. 令牌声明与作用域提取

- [x] 1.1 在 `api/src/auth/domain.rs` 的 `TokenClaims` 新增可选 `tenant_id: Option<String>` 字段；登录选择租户时 Access Token 与 Refresh Token 写入相同值，未选择时两者均不写入，验证：单元测试断言两种 Token 的 `tenant_id` 一致或同时不存在
- [x] 1.2 扩展 `JwtCodec` 的签发与验签：`issue_pair`/`issue_access` 接受可选租户 ID 并写入声明，`verify_access` 与 `verify_refresh` 在解码后解析 `tenant_id` 为可选 `SnowflakeId`，非法值返回 `TokenError::Invalid`，验证：`cargo test -p iam-api token` 覆盖缺失声明、非法声明与正常声明三种情况
- [x] 1.3 扩展 `iam_http::context::IdentityEvidence` 与 `Identity`，增加可选 `tenant_id: Option<SnowflakeId>` 字段并提供只读访问方法，验证：`cargo test -p iam-http` 编译通过且既有上下文测试保持通过

## 2. 登录期租户作用域确定

- [x] 2.1 在 `api/src/auth/dto.rs` 的 `LoginRequest` 增加可选 `tenant_id` 字段（`deny_unknown_fields` 保持），非法格式返回 400 `COMMON.BAD_REQUEST`，验证：`cargo test -p iam-api auth` 覆盖合法与非法 `tenant_id`
- [x] 2.2 实现登录期租户作用域选择：提供 `tenant_id` 时校验租户为 active 且存在唯一 active 成员关系；未提供时直接签发无租户作用域令牌，不查询成员关系、不自动绑定租户，验证：新增测试断言显式选择成功、无成员关系选择失败、未指定时得到无作用域令牌且用户多个成员关系不影响登录
- [x] 2.3 登录失败语义收敛：指定租户不可用时返回与账号失败一致的 401 `AUTH.INVALID_CREDENTIALS` 统一错误信封，验证：测试断言该失败与密码错误的响应状态、code 与 message 一致
- [x] 2.4 平台管理员登录：无任何租户成员关系但具有 active 平台角色的用户登录成功并获得无租户作用域令牌，验证：新增测试断言登录成功且令牌不含 `tenant_id`
- [x] 2.5 刷新流程沿用 Refresh Token 携带的租户作用域续签（缺失则保持缺失），请求体携带 `tenant_id` 按未知字段返回 400，验证：测试断言刷新后的 Access Token 作用域与 Refresh Token 一致，无作用域 Refresh Token 刷新后仍无作用域

## 3. 中间件改为令牌驱动作用域

- [x] 3.1 修改 `crates/http/src/security/routing.rs` 的 `authorize` 中间件：移除 `x-tenant-id` 解析，租户作用域改从 `identity.tenant_id()` 读取，`Tenant` 策略缺少作用域时在成员查询前返回 401，验证：`cargo test -p iam-http contracts` 中租户场景按新顺序通过
- [x] 3.2 调整 `Security::establish`、`establish_verified` 与 `verify` 的签名，移除外部传入的租户参数，作用域统一由 `Identity` 承载，验证：`cargo test -p iam-http` 全部通过，`cargo build` 无未使用参数告警
- [x] 3.3 确认 `Platform` 策略分支不依赖令牌的 `tenant_id`：无作用域令牌与带作用域令牌均按 active 平台资格与平台域权限判定，且不构造 `TenantContext`，验证：`cargo test -p iam-http` 新增用例断言两种令牌访问平台路由结果一致，且不调用 `membership`
- [x] 3.4 从 CORS 允许 Header 列表移除 `X-Tenant-ID`，并使携带该 Header 的请求不再触发 400，验证：`cargo test -p iam-http` 新增用例断言非法 `X-Tenant-ID` 不改变响应状态
- [x] 3.5 更新 `crates/http/tests/contracts.rs` 与 `crates/cli/tests/seed.rs` 中依赖 `X-Tenant-ID` 的用例，改用令牌携带作用域，验证：`cargo test -p iam-http -p iam-cli` 全部通过

## 4. 生产后端与授权域

- [x] 4.1 修改 `api/src/auth/security.rs` 的 `JwtSecurityBackend::authenticate`：返回携带可选租户作用域的 `IdentityEvidence`，验证：`cargo test -p iam-api security` 中新增用例断言令牌作用域被透传
- [x] 4.2 验证平台主体独立校验：平台管理员无租户作用域令牌可访问平台路由，缺少 active 平台资格时拒绝，平台身份访问无成员关系的租户路由被拒绝，验证：`cargo test -p iam-api security` 新增对应用例
- [x] 4.3 验证租户授权域取自令牌作用域，平台域目标仍只来自路径 `tenant_id`，验证：`cargo test -p iam-api --test authorization_http --test isolation` 中跨租户令牌访问其他租户资源被拒绝

## 5. 契约与文档

- [x] 5.1 更新 `api/openapi.yaml`：登录请求体新增可选 `tenant_id`，移除 `X-Tenant-ID` 参数，更新安全说明与错误码描述，并说明平台路由不依赖令牌租户作用域，验证：`cargo test -p iam-api --test openapi` 通过
- [x] 5.2 更新 `docs/authentication.md` 与 `docs/http-security.md`：说明令牌承载可选租户作用域、未选租户即无作用域的登录规则、平台管理员验证流程与移除 `X-Tenant-ID` 后的行为，验证：文档中的请求示例与实际 API 契约一致
- [x] 5.3 更新 `docs/members.md` 与 `README.md` 中的租户选择与请求流程描述，验证：文档不再描述以 `X-Tenant-ID` 选择租户

## 6. 集成验证

- [x] 6.1 运行 `cargo fmt --all --check` 与 `cargo clippy --workspace --all-targets -- -D warnings`，验证：无格式差异与 clippy 告警
- [x] 6.2 运行 `cargo test --workspace`，验证：全部测试通过，且新增的租户作用域签发、提取、门禁顺序、平台管理员与跨租户隔离用例均被覆盖
