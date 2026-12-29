# Proposal

## Why

当前 API 成功响应仅包含 `data`/`request_id` 并使用 200/201/202/204 多种 HTTP 状态，错误响应使用 `application/problem+json` Problem Details，携带 `type`、`title`、`status`、`detail`、`code`、`errors` 等字段。该契约既不适合前端以统一结构消费响应，也会在响应中暴露过多错误细节，而真正便于排查的字段校验错误、底层失败原因与 `request_id` 关联却没有完整进入结构化日志。需要统一响应信封、固定成功 HTTP 200、收敛错误响应为简短信息，并将详细错误保留在日志中。

## What Changes

- **BREAKING** 统一成功响应信封：`{"code": 200, "message": "success", "data": ..., "request_id": "<uuid-v7>"}`；成功场景的 HTTP 状态码全部固定为 200（替代现有 201/202/204），创建类接口可继续携带 `Location`；无返回数据的操作 `data` 为 `null`；分页列表在信封中保留顶层 `pagination` 字段（`code`、`message`、`data`、`pagination`、`request_id`）。
- **BREAKING** 统一错误响应信封：`{"code": "USER.NOT_FOUND", "message": "user not found", "data": null, "request_id": "<uuid-v7>"}`，Content-Type 统一为 `application/json`；不再返回 Problem Details 的 `type`、`title`、`status`、`detail` 与字段 `errors`；错误码沿用现有字符串业务码（`MODULE.ERROR_NAME`），错误响应保留对应 HTTP 错误状态码及 `WWW-Authenticate`、`Retry-After`、`Allow` 等 Header。
- **BREAKING** 健康探针 `/health/live`、`/health/ready` 纳入统一信封：每次健康检查生成独立的 UUID v7 `request_id` 并包含在响应体与 `x-request-id` Header 中，成功返回 200 统一信封，失败保留 503/405/504 等 HTTP 状态并返回统一错误信封；仍不依赖 Snowflake 发号器、认证、租户解析或依赖型限流。
- 错误响应仅返回现有英文简短描述（如 `user not found`、`validation failed`）；字段级校验错误、底层错误来源/原因链（错误堆栈）统一记录到带 `request_id` 的结构化日志中：4xx 使用 WARN，5xx 使用 ERROR，并继续遵守日志字段白名单与敏感信息脱敏。
- 同步更新 `api/openapi.yaml`、接口文档、OpenSpec 规格与 HTTP/OpenAPI 契约测试；不新增依赖、不新增数据库迁移，不改变授权、租户隔离、事务与审计语义。

## Capabilities

### New Capabilities

无。

### Modified Capabilities

- `api-contracts`: 统一成功/错误/健康响应信封，成功固定 HTTP 200 与业务码 `200`，移除 Problem Details 与响应字段 `errors`，错误码与 HTTP 错误状态保留，OpenAPI 与 Header 契约更新。
- `observability-audit`: 新增带 `request_id` 的详细错误日志要求，记录字段校验错误与脱敏后的错误来源/原因链，扩展结构化日志白名单并保持敏感信息保护。
- `configuration-lifecycle`: 健康探针改为统一信封并生成独立 `request_id`，移除“不生成 request_id / 无 request_id Problem Details”例外。
- `request-security`: 响应统一包裹与错误装饰约定更新，健康探针同样携带服务端 UUID v7 `request_id` 与统一信封。
- `identity-authentication`: 登录/刷新成功与失败响应改为统一信封，失败不再以 `title`/`detail` 区分而使用简短 `message`。
- `user-management`: 用户创建成功改为 HTTP 200 统一信封，422 校验错误不再在响应返回字段 `errors`，错误响应统一为短 `message` + 日志记录详情。
- `user-credentials`: 凭据 GET/PUT/DELETE 成功统一为 HTTP 200 统一信封（DELETE `data: null`），422 校验错误不再在响应返回字段 `errors`。
- `tenant-management`: 租户创建成功改为 HTTP 200 统一信封，相关错误响应采用统一简短错误信封。

## Impact

- Rust 代码：`crates/http/src/response.rs`、`request.rs`、`security/`、`access_log.rs` 统一成功/错误信封、健康与错误日志边界；`api/src/{auth,user,credential,tenant,member,resource,role}/` 的 `error.rs`、`handler.rs`、`dto.rs` 适配新信封与 HTTP 200；`api/src/health/mod.rs` 纳入统一信封与 `request_id`；`crates/observability/src/json.rs` 扩展错误日志字段白名单；`api/src/{user,credential,tenant,member,role,resource}/repository.rs` 与相关服务保留脱敏的底层错误详情供日志记录。
- API 与客户端：`api/openapi.yaml` 全部成功/错误 schema、状态码（201/204 -> 200）、错误响应与健康探针变更；错误响应 Content-Type 从 `application/problem+json` 变为 `application/json`。按用户确认直接替换现有 `/api/v1` 响应契约，不保留 Problem Details 兼容层。
- 测试与文档：更新 `crates/http/tests/{contracts,access_log}.rs`、`api/tests/{common,http_api,auth,health,openapi,tenants,members,credentials,users,authorization_http,isolation}.rs`、`crates/cli/tests/seed.rs`、`crates/observability` 单元测试；更新 `docs/http-security.md`、`docs/logging.md`、`docs/authentication.md`、`docs/users.md`、`docs/tenants.md`、`docs/members.md`、`docs/credentials.md`、`docs/authorization.md`、`docs/architecture.md` 与 `docs/verification.md`。
- 依赖与数据库：不新增依赖，不新增迁移；请求 ID 仍为 `iam_http::RequestId`（UUID v7），实体主键不变。
