# Tasks

## 1. 核心安全接口

- [x] 1.1 在 `crates/core/src/context.rs` 为 `SecurityBackend` 增加 `validate_user`，在 `Security` 增加 User 状态门禁，并按 `authenticate -> validate_user -> establish_verified` 调整 `establish`；为 `DenyAll` 和所有测试后端提供显式实现。验证：`cargo test -p iam-core` 编译并通过默认拒绝测试。
- [x] 1.2 增加核心顺序与错误映射测试，覆盖 `Tenant` 策略将 User 失败收敛为 `TenantDenied`、其他策略透传 `Forbidden`、Public 跳过门禁以及成员解析不在 User 门禁之前调用。验证：`cargo test -p iam-core context::tests` 全部通过。

## 2. 成员服务职责拆分

- [x] 2.1 在 `api/src/member/service.rs` 提取 `resolve_active_membership(user_id, tenant_id)`，只校验 Tenant 为 active 与唯一 active 成员；保留 `resolve_active` 先校验 active User 再委托，并继续将失败映射为 `MemberError::TenantAccessDenied`。验证：`cargo test -p iam-api --test members resolve_active_requires_active_user_tenant_and_membership` 通过。
- [x] 2.2 补充 Tenant disabled、成员 disabled/removed/缺失时 `resolve_active_membership` 均拒绝的测试，确保拆分没有放宽状态条件。验证：对应 `iam-api` 成员测试通过且无新增外键或迁移。

## 3. 生产安全后端

- [x] 3.1 为 `JwtSecurityBackend` 注入 `UserService`，实现 `validate_user` 从数据库检查全局 User 存在且为 active；将 `membership` 改为调用 `resolve_active_membership`，并更新 `api/src/router.rs` 与全部测试构造。验证：`cargo test -p iam-api --lib auth::security` 编译并通过。
- [x] 3.2 增加生产后端测试，覆盖无效 Token 不查询 User、有效 Token 但 User 缺失/disabled 返回 `Forbidden` 且不进入成员解析、active User 配 disabled/removed Tenant 或 Member 返回 `TenantDenied`，以及具名权限仍默认拒绝。验证：`cargo test -p iam-api --lib auth::security` 全部通过。

## 4. HTTP 中间件与集成隔离

- [x] 4.1 修改 `crates/http/src/security.rs` 的授权中间件顺序：认证后先校验 User，仅 `Tenant` 策略再解析 `X-Tenant-ID`，随后解析 Tenant/Member 并构造可信上下文；主体限流和授权保持在既有位置，授权成功后才向请求 Extension 写入 `TenantContext` 与 `Principal`。验证：`cargo test -p iam-http` 编译并通过既有安全测试。
- [x] 4.2 增加 HTTP 测试，覆盖无效 Token 不执行后续阶段、User 拒绝优先于非法 Header 的 400、active 用户非法 Header 不调用成员解析、非 `Tenant` 策略忽略非法 Header、授权拒绝时 Handler 不执行且不暴露可信 Extension。验证：`cargo test -p iam-http --test contracts` 及相关单元测试全部通过。
- [x] 4.3 更新生产路由集成测试 `api/tests/members.rs`、`api/tests/http_api.rs`、`api/tests/auth.rs`，验证 401、User 门禁 403、非法 Header 400、缺失/disabled 租户及 removed 成员 403、具名权限拒绝且目标租户数据行不变。验证：配置测试用 PostgreSQL 后执行 `cargo test -p iam-api --test members --test http_api --test auth`。
- [x] 4.4 在隔离测试中增加门禁失败无业务副作用的断言：disabled User 携带非法或缺失 `X-Tenant-ID`、授权拒绝时 Handler 均不执行，`tenants`/`tenant_members` 与其他业务行不被读取修改。验证：`cargo test -p iam-api --test isolation --test members` 通过。

## 5. OpenAPI 与文档契约

- [x] 5.1 更新 `api/openapi.yaml` 中 `X-Tenant-ID`、Access Token 与安全说明，明确 Token → User → 租户选择 → Tenant/Member → 上下文 → 授权 → SQL 的顺序、错误优先级和非 `Tenant` 策略忽略语义；同步 `api/tests/openapi.rs` 断言。验证：`cargo test -p iam-api --test openapi` 与 `make openapi` 通过。
- [x] 5.2 更新 `docs/http-security.md`、`docs/architecture.md`、`docs/authentication.md`、`docs/members.md` 和 `README.md`，使执行阶段、403/400 优先级、主体限流位置、无状态撤销边界与未来权限/归属扩展点与实现一致。验证：人工核对文档与 OpenAPI/测试场景逐条一致，且不包含内部未实现承诺。

## 6. 全量验证

- [x] 6.1 执行 `cargo fmt --all` 与 `make fmt-check`，验证工作区无格式差异。
- [x] 6.2 执行 `make clippy` 与 `make test`，验证 workspace 全部目标通过 clippy（无警告）和测试（含 PostgreSQL 集成测试）。
- [x] 6.3 执行 `make build`、`make sqlx-check` 与 `make openapi`，验证离线构建、SQLx 元数据一致和 OpenAPI 有效；确认未新增迁移、依赖或外键。
