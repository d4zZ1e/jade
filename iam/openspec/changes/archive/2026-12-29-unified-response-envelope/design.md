# Design

## Context

本设计解决 `proposal.md` 所述的响应契约与错误日志问题。当前实现有三个关键边界：

- `crates/http/src/response.rs` 定义 `Success<T>`、`AppError` 与 Problem Details，`security/` 的归一化中间件负责把各种错误改写为 `application/problem+json`。
- 各业务模块的 `error.rs` 自行构造 Problem 响应，并在 `handler.rs` 中返回 201、204 或 `data`/`request_id` 裸成功响应；列表 DTO 各自重复定义 `data`/`pagination`/`request_id`。
- 健康路由在受保护路由之外装配；当前健康响应没有 `request_id`。仓库和服务的底层错误通常在转换为 `*.Internal` 时被丢弃，`crates/observability/src/json.rs` 也只允许少量结构化字段。

约束：保持现有字符串错误码、HTTP 错误状态码、401/405/429 Header 与授权/事务/审计语义；不新增依赖或数据库迁移；不输出原始 SQL、请求体、密码、Token 或 Panic payload；所有 Rust 实现遵循 workspace 的 edition 2024 与现有模块边界。

## Goals / Non-Goals

**Goals:**

- 在 `iam-http` 提供唯一的成功、分页成功与错误信封类型，以及唯一的错误归一化和日志落点。
- 所有成功响应 HTTP 200/业务码 `200`，所有错误响应保持原错误状态码与字符串业务码，响应只保留简短英文 `message`。
- 在错误发生边界按 `request_id` 记录脱敏后的底层错误详情；校验错误记录完整字段明细。
- 让健康探针使用独立生成的 UUID v7 与同一信封，不引入 Snowflake、认证、租户解析或依赖型限流。
- 使 OpenAPI、契约测试和文档与实现由同一套字段断言约束。

**Non-Goals:**

- 不改变现有错误码命名、错误状态映射、授权策略、租户隔离、幂等、事务或审计内容。
- 不提供 Problem Details 或旧成功信封的双写兼容层。
- 不记录原始 backtrace、panic payload、SQL 参数、连接串或请求/响应正文。
- 不修改实体 Snowflake ID、`request_id` 的 UUID v7 类型或数据库 Schema。

## Decisions

### 1. 响应类型集中在 `iam-http`

在 `crates/http/src/response.rs` 定义并导出以下契约类型：

```rust
pub struct Success<T> {
    code: u16,                 // 固定 200，由构造器写入
    message: &'static str,     // 固定 "success"
    pub data: T,
    pub request_id: RequestId,
}

pub struct PaginatedSuccess<T> {
    code: u16,
    message: &'static str,
    pub data: Vec<T>,
    pub pagination: Pagination,
    pub request_id: RequestId,
}

pub struct ErrorEnvelope {
    pub code: String,
    pub message: String,
    pub data: (),
    pub request_id: RequestId,
}

#[derive(Clone, Debug, Serialize)]
pub struct FieldError {
    pub field: String,
    pub code: String,
    pub message: String,
}
```

`Success` 与 `PaginatedSuccess` 通过 `new`/`empty` 构造器设置固定值与 `request_id`；字段私有化避免 Handler 绕过常量。`data: ()` 在 JSON 中序列化为 `null`，无需额外枚举。`FieldError` 不再属于响应 DTO，只作为校验日志的内部明细类型保留。

选择两个成功类型而不是给 `Success<T>` 增加 `Option<Pagination>`：分页是列表响应的必需顶层字段，独立类型可在编译期排除“普通成功响应误带 `pagination`”或“分页响应漏带 `pagination`”。`Pagination` 继续复用现有类型，不新增包装。

列表 Handler 删除各自的 `*ListResponse` DTO，统一返回 `Json(PaginatedSuccess::new(...))`；普通成功使用 `Json(Success::new(...))`，无数据操作使用 `Json(Success::empty(...))`。所有成功响应默认 HTTP 200，Handler 不再构造 `StatusCode::CREATED`、`StatusCode::ACCEPTED` 或 `StatusCode::NO_CONTENT`；创建接口在 200 响应上保留 `Location`。

### 2. 错误响应统一经归一化边界产生

删除 `Problem` 及 `application/problem+json`。在 `iam-http` 提供：

```rust
pub fn error_response(
    status: StatusCode,
    code: impl Into<String>,
    message: impl Into<String>,
    validation: Vec<FieldError>,
) -> Response;

pub async fn finalize_error_response(response: Response, request_id: RequestId) -> Response;
```

`error_response` 是内部响应壳：写入最终状态码、`Content-Type: application/json`、必要的 `WWW-Authenticate`/`Retry-After` 初始 Header，并把 code、短 message 与内部 `validation` 明细放入响应扩展；它不暴露字段明细。`finalize_error_response` 只处理错误状态，使用传入的可信 `request_id` 构造并序列化 `ErrorEnvelope`，移除旧 `Content-Length`，保留 `Allow`、`WWW-Authenticate`、`Retry-After` 以及其他已有 Header。对于没有业务扩展的框架响应（未知路由 404、方法错误 405、body 限制等），按状态映射到现有 `AppError` 默认值。

各模块 `IntoResponse` 改为调用 `error_response(self.status(), self.code(), self.to_string(), validation)`，不再自行拼 Problem JSON；`AppError` 使用同一函数，`security/middleware.rs` 的 `normalize_errors` 与健康边界调用 `finalize_error_response`。这样 Content-Type、字段集合、Header 保留和错误日志只有一个实现位置。直接调用模块错误 `into_response()` 的测试如在请求管线外断言线格式，应通过 `finalize_error_response` 或路由验证，而不是依赖未归一化响应壳。

`access_log` 不再输出 `http.error`，只输出每次请求一次的 `http.access`；错误摘要由 `finalize_error_response` 在请求 span 内输出，避免普通错误漏记或 5xx 重复记录。中间件顺序不变：`envelope` → `access_log` → `normalize_errors` → Panic Recovery → 业务链，因此最终状态和 `request_id` 均可用。

### 3. 错误详情在失败边界记录，不穿过公共错误类型

错误响应只需要的 code、短 message、status 与校验字段，不需要把 SQLx/加密/事务错误对象一路带到 Handler。为保持模块错误类型简洁并降低泄露面，底层详情在首次可安全观察到的边界记录：

- 仓库的 `map_write_error`、查询/事务 `map_err` 在把 `sqlx::Error` 映射为 `DbError` 前提取 SQLSTATE、受控约束名与错误类别。
- 凭据哈希、审计持久化、Snowflake、连接与事务失败在各自的服务/仓库边界记录阶段、类别与可控来源标签。
- 纯内存不变量失败记录静态 `stage` 与 `kind`，不输出原始错误字符串。
- Panic Recovery 只记录 `stage = "panic.recovery"`、`error_kind = "panic"`，不格式化 Panic payload 或 backtrace；超时记录静态 `timeout` 类别。

在 `iam-http` 定义带私有字段与构造方法的脱敏详情类型，避免任意字符串直接进入日志：

```rust
#[derive(Clone, Debug)]
pub struct ErrorDetail {
    stage: &'static str,
    error_kind: &'static str,
    source_chain: Vec<&'static str>,
    sql_state: Option<String>,
    constraint: Option<String>,
}

impl ErrorDetail {
    pub fn new(stage: &'static str, error_kind: &'static str) -> Self;
    pub fn with_source(self, source: &'static str) -> Self;
    pub fn with_database(
        self,
        sql_state: Option<String>,
        constraint: Option<String>,
    ) -> Self;
    pub fn record(&self, level: tracing::Level);
}
```

`stage`、`error_kind`、`source_chain` 只允许静态标签；`sql_state` 与 `constraint` 只从 `sqlx::error::DatabaseError::code()` / `constraint()` 提取，不读取 `message()`。`record` 输出 `http.error.detail` 事件并携带这些字段；它运行在已有请求 span 内，因此 `request_id` 由 `tracing` 自动关联，无需把 RequestId 传入仓库或服务。`api/src/error.rs` 增加内部辅助函数，集中完成 SQLx/事务/加密/审计等错误到 `ErrorDetail` 的转换和级别选择：已知冲突映射为 4xx 时用 WARN，内部/不可用错误用 ERROR。

每个错误响应由 `finalize_error_response` 输出 `http.error` 摘要，包含 `status_code`、`error_code`、`error_message` 与 `request_id`；存在字段校验错误时，同一事件附加 `validation_errors`（`Vec<FieldError>` 的 JSON 字符串）。4xx 使用 WARN，5xx 使用 ERROR。底层详情事件与摘要在日志系统中按 `request_id` 关联。

不把 `ErrorDetail` 放进所有模块错误枚举并逐层传播：该方案需要改动大量领域错误构造点、增加错误类型体积，也更容易在 `Debug` 或序列化中意外泄露原始错误。当前分层没有保存底层详情，正好可以在丢弃的地方记录，且共享请求 span 已提供关联能力。

### 4. 结构化日志白名单与脱敏

扩展 `crates/observability/src/json.rs` 的 `allowed()`，新增：

- `error_code`、`error_message`
- `validation_errors`
- `stage`、`error_kind`、`source_chain`
- `sql_state`、`constraint`

白名单继续拒绝任意字段；依赖 target 的处理逻辑保持不变，第三方事件仍折叠为 `dependency.event`。`validation_errors` 与 `source_chain` 只从受控结构序列化为字符串，不对任意 `Error` 使用 `Debug`。新增的产出单测与请求契约测试用唯一敏感哨兵覆盖密码、Token、SQL 文本、请求正文与 Panic payload，断言它们不出现在响应和日志中。

### 5. 健康探针的独立请求边界

健康路由仍不接入业务 `protect` 链，而由 `health_boundary` 自己完成请求信封：

1. 每个请求直接调用 `RequestId::now_v7()`，不触发 Snowflake，不接受输入 `X-Request-ID`。
2. 将 `RequestId` 放入请求扩展与带 `request_id` 的 span；`live`/`ready` 通过 `Extension<RequestId>` 取得它。
3. `live` 与就绪的 `ready` 返回 `Json(Success::new(json!({ "status": ... }), request_id))`。
4. 不可用返回 503，超时返回 503，错误路径先记录静态 `http.error.detail`，再由 `finalize_error_response` 生成统一错误信封；405 在归一化前保留 `Allow`。
5. 边界最后设置 `x-request-id` 与安全 Header，并保持原有的 1 秒超时和 Catch Panic。

健康失败仍不依赖认证、租户、限流或 Snowflake 发号；就绪检查原有的 `services.is_ready()` 与数据库探活语义不变。业务路由的超时仍是 504，健康自身超时沿用 503，二者均使用统一错误信封。

### 6. 模块依赖与改动范围

- `iam-http`：负责信封类型、错误响应壳、统一归一化/日志、健康可复用的 finalizer，以及请求/认证上下文与通用标识；不依赖业务模块。
- `iam-database`：保持无 IAM 业务规则；SQLSTATE/约束的提取放在 API 仓库辅助层，避免让数据库 crate 依赖 HTTP 或日志策略。
- `api`：模块错误映射到 `error_response`，Handler 返回统一成功类型，健康边界生成独立 ID；新增内部错误日志辅助与最小化日志调用，不改变服务/事务语义。
- `iam-observability`：只扩展白名单，不改变日志格式、JSON 字段层级或依赖事件折叠规则。

### 7. OpenAPI 与测试契约

`api/openapi.yaml` 删除 `Problem`、`FieldError`、`HealthProblem`，新增 `ErrorEnvelope` 及健康成功 schema。所有成功 schema 固定 `code: 200`、`message: "success"` 并引用 `RequestId`；分页 schema 在顶层要求 `pagination`；无数据成功 schema 的 `data` 为 null。所有错误响应改为 `application/json` + `ErrorEnvelope`，参数校验和内部错误不再声明 `errors`。路径响应删除 201/202/204：创建与角色授权使用 200（创建类保留 `Location` 文档说明），删除/撤销/分配关系使用 200 且 `data` 为 null。健康端点返回 200 的 `HealthSuccess`，503/405 等返回 `ErrorEnvelope`。

测试按层更新：`crates/http/tests/contracts.rs` 验证所有状态和 Header（401 `WWW-Authenticate`、405 `Allow`、429 `Retry-After`、创建 `Location`）、四字段错误体、无 `errors`、无 `application/problem+json`；`crates/http/tests/access_log.rs` 与 observability 单测验证 `http.error`/`http.error.detail`/`access_log` 的关联与脱敏；`api/tests/health.rs` 验证每个探针独立 UUID v7 与 Header/body 一致；各 API 与 CLI 测试更新成功状态、列表分页与错误响应断言；`api/tests/openapi.rs` 断言 schema/状态/Content-Type 一一对应。

## Risks / Trade-offs

- **破坏现有客户端**：201/204 与 `data`/`request_id` 裸成功响应、Problem Details 均被替换 → 按 proposal 明确不保留兼容层，必须同步更新 OpenAPI、SDK/前端和所有契约测试，并在发布说明中标注 `/api/v1` 破坏性变更。
- **日志泄露敏感数据**：底层错误可能带 SQL 参数、连接串或 payload → `ErrorDetail` 只接受静态标签与数据库 SQLSTATE/约束名；日志字段白名单、哨兵测试和“不输出原始错误 Debug”共同约束。
- **底层详情丢失**：若仍直接 `.map_err(|_| Error::Internal)` 而不先记录，日志只有摘要 → 任务逐项覆盖仓库、服务、审计、超时与 Panic 边界，并用真实错误路径测试验证 `http.error.detail` 存在。
- **健康探针与业务请求 ID 混淆**：复用业务中间件会引入依赖或破坏健康隔离 → 健康边界独立生成 UUID v7、独立 span，并断言并发请求 ID 唯一且不受输入 Header 影响。

## Migration Plan

1. 与前端/调用方约定同一发布窗口；先合入契约、OpenAPI、实现与契约测试，再按 `api/openapi.yaml` 生成或更新客户端。
2. 部署新二进制。无数据库迁移、无数据回填、无新增依赖；健康探针的 HTTP 状态语义保持 200/503，探针配置通常无需调整，但依赖响应体的监控面板需改用信封字段。
3. 验证生产/测试环境的 `x-request-id` 与响应 `request_id` 一致、错误响应无内部详情、日志可通过 `request_id` 关联详情事件，以及 OpenAPI 严格校验通过。
4. 回滚只需回退应用二进制与 OpenAPI/客户端版本；由于没有 Schema 或持久化格式变化，不存在数据迁移回滚。
