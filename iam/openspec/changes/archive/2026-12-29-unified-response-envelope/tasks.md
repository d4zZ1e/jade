# Tasks

## 1. HTTP 信封与统一归一化

- [x] 1.1 在 `crates/http/src/response.rs` 实现 `Success<T>`、`PaginatedSuccess<T>`、`ErrorEnvelope` 与仅用于日志的 `FieldError`，通过构造器保证成功 `code` 固定为 `200`、`message` 固定为 `"success"`、错误 `data` 为 `null`；补充单元测试断言精确 JSON 字段、无数据成功与分页成功形状，并用 `cargo test -p iam-http --lib` 验证。
- [x] 1.2 在 `iam-http` 实现 `error_response` 与 `finalize_error_response`，删除 `Problem`、`application/problem+json` 与旧 `Problem` 解析逻辑；让 `AppError` 与 `security/middleware.rs` 的错误归一化使用统一错误信封并保留 `WWW-Authenticate`、`Allow`、`Retry-After`；更新 `crates/http/tests/contracts.rs` 覆盖 4xx/5xx、fallback 状态、超时与 Panic，使用 `cargo test -p iam-http --test contracts` 验证。
- [x] 1.3 更新 `crates/http/src/access_log.rs` 与 `crates/http/src/security/`：错误摘要 `http.error` 由统一归一化产生，access log 每次请求只记录一次最终状态与耗时；扩展 `crates/http/tests/access_log.rs` 断言摘要字段与 `http.access` 数量，使用 `cargo test -p iam-http --test access_log` 验证。
- [x] 1.4 更新 `docs/http-security.md` 的统一响应/错误响应契约与 `docs/architecture.md` 的 `Success`/Problem Details 说明，保留健康探针章节待后续任务补充；用 `rg -n "Problem Details|application/problem\\+json|201|202|204"` 检查两份文档不再描述旧契约。

## 2. 错误详情日志与可观测性

- [x] 2.1 在 `crates/observability/src/json.rs` 的白名单中加入 `error_code`、`error_message`、`validation_errors`、`stage`、`error_kind`、`source_chain`、`sql_state`、`constraint`；更新 `crates/observability/src/lib.rs` 的敏感哨兵与依赖事件测试，验证白名单字段可输出、未知字段与 Panic payload 不泄露，使用 `cargo test -p iam-observability --lib`。
- [x] 2.2 在 `iam-http` 实现字段私有的 `ErrorDetail`（静态 `stage`/`error_kind`/`source_chain`，受限的 `sql_state`/`constraint`）及 `record(level)`，输出 `http.error.detail` 并依赖当前请求 span 自动携带 `request_id`；为 Panic、超时与无法映射的框架错误补充静态详情日志，补充单元测试验证仅记录静态标签/数据库元数据、不格式化任意 `Error` 文本，使用 `cargo test -p iam-http --lib` 与 `cargo test -p iam-http --test access_log` 验证。
- [x] 2.3 在 `finalize_error_response` 中记录 `http.error` 摘要并按状态选择 WARN/ERROR；当存在校验详情时在同一事件输出 `validation_errors` 的 field/code/message JSON，响应仍不包含该字段；在 `crates/http/tests/access_log.rs` 或契约测试中加入密码哨兵场景，验证响应无 `errors`、日志含完整校验明细且无哨兵值。
- [x] 2.4 新增内部模块 `api/src/error.rs`，集中从 `sqlx::error::DatabaseError::code()`/`constraint()` 与受控错误类别构造 `ErrorDetail`、记录 `http.error.detail`，禁止读取 SQL 消息、参数或连接串；为 SQL 冲突、连接不可用及加密/审计/事务错误转换编写单元测试，使用 `cargo test -p iam-api --lib` 验证。
- [x] 2.5 更新 `docs/logging.md`，说明 `http.error`、`http.error.detail`、`http.access` 的字段、级别、`request_id` 关联方式与脱敏边界；核对文档中的 JSON 字段名与白名单一致。

## 3. 业务模块响应与错误边界

- [x] 3.1 在 `api/tests/common/mod.rs` 新增统一成功、分页成功与统一错误信封断言辅助函数（保留现有辅助函数以避免中途破坏旧测试），使用 `cargo test -p iam-api --no-run` 验证测试代码可编译。
- [x] 3.2 适配 `api/src/auth/{error,handler,service}.rs`：成功使用 `Success` 与 HTTP 200，错误使用 `error_response`/统一错误信封，保留 401 `WWW-Authenticate` 与 429 `Retry-After`，并在刷新/签发内部失败边界记录脱敏 `ErrorDetail`；更新 `api/tests/auth.rs` 与 `docs/authentication.md`，使用 `cargo test -p iam-api --test auth` 验证。
- [x] 3.3 适配 `api/src/user/{handler,error,dto,repository,service}.rs`：创建返回 HTTP 200+`Location`，删除本地 `UserListResponse` 并改用 `PaginatedSuccess`，校验错误详情仅写日志，仓库/服务在数据库冲突、事务与 Snowflake 失败边界记录 `ErrorDetail`；更新 `api/tests/users.rs` 与 `docs/users.md`，使用 `cargo test -p iam-api --test users` 验证。
- [x] 3.4 适配 `api/src/credential/{handler,error,repository,service}.rs`：PUT 创建/轮换与 DELETE 均返回 200 统一信封（DELETE `data: null`），移除 201/204 与响应 `errors`，在 Argon2、数据库和事务失败边界记录脱敏详情；更新 `api/tests/credentials.rs` 与 `docs/credentials.md`，使用 `cargo test -p iam-api --test credentials` 验证。
- [x] 3.5 适配 `api/src/tenant/{handler,error,dto,repository,service}.rs`：创建返回 200+`Location`，删除本地 `TenantListResponse` 并改用 `PaginatedSuccess`，列表与错误响应符合新信封，在数据库/事务/审计边界记录详情；更新 `api/tests/tenants.rs` 与 `docs/tenants.md`，使用 `cargo test -p iam-api --test tenants` 验证。
- [x] 3.6 适配 `api/src/member/{handler,error,dto,repository,service}.rs`：创建/恢复/成员角色写操作成功均返回 200，删除本地 `MemberListResponse` 并改用分页信封，403/404/409/422 保留原状态码与字符串业务码并在失败边界记录详情；更新 `api/tests/members.rs` 与 `docs/members.md`，使用 `cargo test -p iam-api --test members` 验证。
- [x] 3.7 适配 `api/src/resource` 与 `api/src/role` 的 `handler.rs`、`error.rs`、`dto.rs`、`repository.rs`、`service.rs`：所有成功响应（含角色创建、grant、revoke、assign 与目录读取）改为统一信封与 HTTP 200，移除 201/204 及本地列表响应结构，保留 `ROLE.VERSION_CONFLICT` 的 412、系统角色保护与权限错误码，并在数据库/事务/审计边界记录详情；更新 `api/tests/authorization_http.rs` 与 `docs/authorization.md`，使用 `cargo test -p iam-api --test authorization_http` 验证。

## 4. 健康探针统一信封

- [x] 4.1 重构 `api/src/health/mod.rs`：`health_boundary` 为每个请求直接生成 UUID v7、建立带 `request_id` 的 span、注入 `Extension<RequestId>`，`live`/就绪 `ready` 返回带独立 `request_id` 的 `Success`；不可用、超时、Panic 与 405 经统一 finalizer 输出错误信封并保留 `Allow`、安全 Header 与 `x-request-id`，不接入 Snowflake、认证、租户解析或依赖型限流；重写 `api/tests/health.rs` 验证成功/失败信封、Header 一致性、并发唯一 ID 与无内部详情泄露，使用 `cargo test -p iam-api --test health`。
- [x] 4.2 更新 `docs/http-security.md` 的健康探针章节，删除“无 request_id/Problem”的旧例外并说明独立 ID 与边界；补充健康 ready 数据库失败、超时、Panic 的 `http.error`/`http.error.detail` 日志与 405 `Allow` 断言，使用 `cargo test -p iam-api --test health` 验证。

## 5. OpenAPI、跨模块测试与 CLI

- [x] 5.1 更新 `api/openapi.yaml`：所有成功响应固定 200（移除 201/202/204），成功 schema 增加固定 `code: 200`、`message: "success"` 与顶层分页，分页/空数据/健康 schema 覆盖新契约；删除 `Problem`、`FieldError`、`HealthProblem`，新增 `ErrorEnvelope`，所有错误响应改为 `application/json` 并保留必要 Header；使用 `make openapi` 验证 OpenAPI 3.1 合法。
- [x] 5.2 重写 `api/tests/openapi.rs` 的 schema、状态码、Content-Type、健康探针、分页与 Header 断言，确保路由/响应/OpenAPI 一一对应；使用 `cargo test -p iam-api --test openapi` 验证。
- [x] 5.3 更新剩余跨模块契约测试 `api/tests/http_api.rs`、`api/tests/isolation.rs` 与 `api/tests/common/mod.rs`，将所有旧 Problem/201/202/204/裸成功响应断言改为统一信封，并清理旧 `problem_code` 等命名；使用隔离测试数据库运行 `cargo test -p iam-api --test http_api --test isolation` 验证。
- [x] 5.4 更新 `crates/cli/tests/seed.rs` 中对创建/删除接口的 201/204 期望为 200 与统一响应体断言，使用 `cargo test -p iam-cli --test seed` 验证。

## 6. 全量集成验证

- [x] 6.1 执行 `cargo fmt --all --check` 与 `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`，修复所有格式与 lint 问题并确认命令通过。
- [x] 6.2 启动隔离测试数据库（`sh scripts/test-db.sh start` 并设置对应 `DATABASE_URL`），执行 `SQLX_OFFLINE=true cargo test --workspace --locked`、`cargo sqlx prepare --workspace --check` 与 `make openapi`，确认全量测试、离线元数据与 OpenAPI 校验通过。
- [x] 6.3 在 `docs/verification.md` 末尾追加本次变更的当前实现验证记录（日期、环境、命令与结果），保留历史记录不重写；用 `rg` 检查当前契约文档中不再残留旧 Problem Details/201/204 描述后完成交付。
