# Design

## Context

动机见 [proposal.md](proposal.md)。实查根 `Cargo.toml` 为 `iam` 单 package、edition 2024、无依赖；`src/lib.rs` 为空，`src/main.rs` 仅占位入口；已有 Cargo.lock，没有业务、测试、部署文件。`src/lib.rs` 和 `src/main.rs` 有未提交改动，`phase-01-foundation.md` 与 OpenSpec 配置尚未跟踪，实施不得覆盖这些改动。当前没有已发布规格；本次九份规格全部为新增能力。

需求基线为本次用户提供的 Phase 01 说明，实施契约保存在九份规格和任务中。目录示例中的 `api-server/` 视为当前仓库根，不再套一层目录。规划不宣称依赖版本、SQLx API 或容器构建已验证。

## Goals / Non-Goals

**Goals:** 建立模块化单体、可信上下文、失败关闭的安全底座；将不依赖业务 CRUD 的 P0 用 fixture 和基础设施测试闭环；生产账号、迁移、发号与恢复均具备可执行验证路径。

**Non-Goals:** 不生成无实际职责的空领域层；auth/user/tenant/member/role/permission/resource 只预留模块入口及组织约束。只实现 audit 的基础持久化，不实现业务授权、登录和 CRUD。测试路由与租户模型不注册到生产 Router。无需搭建 P1 托管 CI/CD，提供其可复用门禁命令即可。

## Decisions

### 1. Workspace 与模块职责

采用 edition 2024 virtual Workspace，显式 `members = ["crates/*", "api"]`，resolver 选择与该 edition 兼容的值；统一 package、dependencies、lints，成员继承并提交唯一 Cargo.lock。以实际 stable 编译结果锁定版本及最小支持工具链，不预填未经验证版本。

| 包/目录 | 职责 | 项目依赖 |
|---|---|---|
| iam-cli / crates/cli | 唯一 api-server 二进制、clap、装配、信号、命令退出 | api/config/database/observability/http/core |
| iam-config | Figment、强类型配置、校验 | core 按需 |
| iam-core | Snowflake、可信上下文、安全接口及公共领域语义 | 无其他项目 crate |
| iam-database | PgPool、SQLx Migrator、只读版本检查、数据库通用错误 | 无运行时项目依赖；测试依赖 core |
| iam-observability | tracing、字段白名单、panic hook | core 按需 |
| iam-http | 通用中间件、提取器、分页与响应映射 | core |
| iam-api / api | AppState、路由聚合、业务模块、audit repository | http/core/database |

选择单业务 library 而非每业务 crate，以较少构建与接口成本维持模块化。router/handler → service → domain，repository 实现 domain 接口；业务 DTO、权限声明及错误留在各模块，domain 禁止依赖 Axum/SQLx。模块默认私有，mod.rs 只导出必要服务，禁止跨模块 repository。SQLx 使用只出现在 repository 与基础设施代码；跨模块事务在 api 应用服务协调，领域不持有 SQLx 类型。

`AppState { services: Arc<Services> }` 由 api 定义；`Services` 存放本阶段实际可用依赖，不放未来空服务。cli 调用 api 暴露的装配和 `build_router(state, security, http_options)` 接口，具体签名随已锁定 Axum 版本落地；state 与安全/HTTP 选项分开便于替换测试依赖。PgPool 自带克隆共享，禁止再套 Mutex；身份只放请求 Extensions。

### 2. 配置与命令

使用 Figment Serialized → default.toml → `<env>.toml` → `Env::prefixed("APP_").split("__")` → 仅显式传入的非敏感 CLI overrides。`AppConfig` 及 server/database/snowflake/log/http 分组结构用于类型与跨字段校验，普通 Map 无法保障这些约束。敏感字段不 derive 完整 Debug，错误仅输出字段路径及原因。环境名限制为安全文件名，禁止通过 `--env` 穿越配置目录。明确要求的配置文件缺失报错，development 文件随工程提供。

clap Parser/Subcommand/Args 定义命令；非敏感覆盖用 Option 区分未指定，禁止密码/连接串 CLI 参数。help 不加载配置；config check 只 extract/validate；migrate 仅加载数据库与迁移配置，不要求发号 worker；serve、需要生成 ID 的 seed 才初始化进程内发号器。所有命令失败非零退出，tracing 前错误使用脱敏 stderr。

校验端口、正超时、连接池 min≤max、worker 范围、CORS origin、代理网段、生产 JSON/TLS/HTTPS 配置。默认 host 0.0.0.0、port 8080、关闭 15 秒、max_connections 25、acquire 5 秒、普通请求 30 秒、body 2 MiB、每主体 100/s；worker_id 无默认值。其他池参数及 IP 限流预算在配置中明确提供合理开发值并写入文档。offset 上限初始 100000，使用 checked 算术，按配置可调。

生产 HTTPS 采用明确可信反向代理终止 TLS，应用只接受部署网络内转发；生产数据库单独启用证书及主机名校验。Compose 默认是开发环境，不以本地无 TLS 配置冒充生产配置。

### 3. Snowflake：现有库与单实例部署约定

2026-12-28 按用户最新范围收敛为单实例，不考虑多机或多实例；部署负责显式 worker 唯一。删除 WorkerGuard、专用 advisory lock 连接、持久化区间、高水位续租和后台协调任务，不以本地文件或其他租约替代。此范围调整取代原设计中跨重启回拨自动保护的要求。

`SnowflakeId(i64)` 保留正整数校验、十进制字符串 serde 与 BIGINT 适配；core 不引入 SQLx。Snowflake 算法统一使用 flakemint，固定 2026-01-01 UTC epoch 和 41/10/12 位布局，回拨策略为 Error，调用非等待 try_next_id。序列耗尽返回可重试错误；时钟错误停用进程内生成器，ready 随之失败。库负责并发、序列、位拼装及回拨检测，项目不重复实现算法。

cli 创建一个生成器，通过 Arc 在进程共享。运行时不访问数据库以协调发号，数据库故障不再触发发号续租失败；ready 仍检查数据库依赖。部署保证先停止旧进程再启动新进程，新进程第一次发号时钟晚于旧进程最后发号时钟；同一 worker、同一毫秒重建生成器可能重复。没有持久化历史，因此不保证重启期间时钟倒退安全，也不能靠固定延迟证明安全；部署发现时钟异常时须暂停启动并确认安全时间。

保留已应用 foundation 迁移原文，新增 202612280002 清理旧 worker 表及函数；部署先停止旧版再迁移。down 恢复结构与零值槽位，历史高水位必须通过旧备份和完整发号上界另行恢复，不能将零值当作安全回退依据。SQLx 自身迁移锁保持默认行为，与已移除的 worker 锁职责不同。

测试覆盖库的可控时钟、并发唯一性、不同 worker、序列耗尽与回拨；明确测试同毫秒重建可能重复这一限制。PostgreSQL 验证 BIGINT 往返、无 worker 表也可启动、数据库断开不影响进程内发号、迁移清理及只读启动检查；部署与恢复约定见 docs/snowflake.md。

### 4. 可信上下文与安全装配

core 的私有字段 `Principal` 配合 `PrincipalScope` 枚举区分平台与租户主体，避免普通模块重组公开枚举 payload 提升 scope；`TenantContext` 私有字段，只提供读取接口。原始租户选择输入用普通可校验 ID，不将其命名为可信上下文。`RequestContext` 承载请求级关联与验证结果，started_at 使用 Instant，业务时间采用 chrono UTC。

信任入口由 core 内部验证编排创建上下文：启动装配注册验证身份、成员归属和权限的适配器，普通 service/handler 只拿到验证完成的对象。适配器返回校验结果，由 core 内部构造私有上下文；不导出 `new(tenant_id)`、任意 Deserialize、公开字段或生产 test constructor。适配器注册权属于 cli 装配信任边界，而非请求或普通业务服务。测试 fake 通过同一验证接口注入，不绕过生产入口；compile-fail doctest 验证普通调用者无法直接构造上下文。

`Authentication`、租户解析、`Authorization` 接口只在替换真实实现/测试实现所需边界引入 trait 或函数参数，不建设通用策略引擎。验证接口携带验证结果而非业务 DTO，采用泛型异步接口或锁定版本可用的 Send future，避免无必要的 trait object/async-trait 依赖。P0 生产适配器统一拒绝；没有 Token 校验实现就没有可信身份。显式 RoutePolicy 枚举及私有字段 PolicyRouter/PolicyMethodRouter 使每条业务路由必须声明安全分类；普通 Router 不能进入 protect，编译失败测试防止遗漏策略。两个包装类型用于执行安全不变量，普通 Router 类型无法表达该约束；健康检查 Public，其余类型在测试路由验证 401/403，Internal 同样拒绝。

### 5. 中间件与统一响应边界

用 ServiceBuilder 和 from_fn_with_state 装配规格规定的逻辑入站顺序，通过测试事件序列验证实际嵌套，而不凭 Router::layer 调用顺序推断。原始 X-Request-ID 不成为可信 ID；服务端生成新 Snowflake 并在响应头/体中一致使用。traceparent 保留协议格式并验证长度，未接入 OTel 不伪称分布式 Trace 已实现。

`crates/http/src/access_log.rs` 提供独立 Access Log 中间件，位于请求上下文层之内、错误归一化与 Recovery 之外；它在所有内层完成后只记录一次最终状态与耗时，并从安全请求 span 继承模板 route 和已验证身份。Security Headers 虽在 Recovery 内，外层响应收尾仍对恢复生成的错误补齐安全 Header、request_id 及必要 CORS Header，防止 panic 绕过装饰。可失败 Tower 服务通过 HandleErrorLayer 转为内部错误标记；Json/Query/Path 用通用提取器适配 rejection。fallback/method_not_allowed 和 timeout/limit 均走相同 Problem 响应收尾，保留 Allow、WWW-Authenticate、Retry-After。

http 的 `AppError`/Problem 类型只含稳定公共错误语义，不持有 sqlx::Error。database 把 SQLSTATE+已知约束转换成基础错误类别，api 按模块映射稳定业务 code，未知 DB 原因只向脱敏日志传递。采用携带请求上下文的响应转换入口及外层收尾补齐可信 request_id，不能假设 IntoResponse 能读取 Extensions。

内存限流使用有界 keyed 状态与过期清理，IP 来自 ConnectInfo；仅可信代理允许按从右向左剥离可信跳规则处理转发链。多实例仍为每实例预算，部署文档禁止声称有全局配额。后续登录才接账号维度限流；P0 不开放登录。CORS 默认关闭，显式允许项支持合法预检且不执行鉴权；Cookie 不启用，未来启用必须同时实现 CSRF。

健康探针采用用户确认的显式例外，路由、Handler 与边界处理集中在 `api/src/health/`，由 `api/src/router.rs` 聚合。`/health/live` 与 `/health/ready` 在业务中间件链外注册，均不生成 request_id，不应用依赖型限流、认证或租户解析；保留无外部依赖的安全 Header、Recovery 和短超时。live 仅判断进程存活；ready 检查数据库、进程内发号状态与生命周期，失败返回不含 request_id 的脱敏 Problem Details。其他业务响应仍执行完整 ID 与安全契约。

### 6. SQL、迁移及事务

SQLx 选择 PostgreSQL/Tokio/chrono/migrate/宏与支持证书验证的 TLS features，在实施中核实精确 feature 名及 API。PgPoolOptions 显式配置全部池参数，连接后设置 statement_timeout；pool 不自动执行迁移。数据库运行账号不可拥有对象或 DDL 权限，不使用 superuser，迁移账号独立；新对象授权与默认权限在部署 SQL 中声明。

固定 SQL 使用 query!/query_as!，动态查询用 QueryBuilder+push_bind 和静态排序映射。对实际固定查询提交 .sqlx，离线编译用 SQLX_OFFLINE=true。准备元数据时先迁移真实数据库，测试 fixture 的 schema 与生产迁移分开准备；若宏引用测试表，必须在专用 prepare 数据库加载 fixture 并纳入文档命令，不能让生产迁移包含 roles/users 等测试表。

api 应用服务拥有 SQLx Transaction；repository 接收 `&mut PgConnection` 或等效 executor，传 `&mut *tx` 共享连接。领域仓储接口不暴露 SQLx，事务协调留在应用/repository 组合层，不增加通用 UnitOfWork 框架。写操作检查 rows_affected，错误显式 rollback 或依赖 drop rollback；取消请求后用第二连接确认无未提交副作用。

最新迁移后的生产 schema 仅包含 audit_events 和 SQLx 迁移元数据；历史 worker 表由后续清理迁移删除；业务租户/角色/成员模型只存在于独立 fixture。Audit 的业务定义及 repository 在 api/audit，database 仅提供通用数据库能力。sqlx::migrate! 从根 migrations 嵌入，构建变更追踪保证文件变化重新构建。

status 从 SQLx Migrator 和 `_sqlx_migrations` 获取版本/dirty 状态；down 使用其 undo 能力、正 steps 及 SQLx 锁，不编写第二套引擎。生产 down 要求 `--confirm-production` 和 `--recovery-plan <path>`；执行前验证计划存在且目标迁移可回滚。不可逆或部分失败按文档恢复，不把多步回滚谎称原子操作。Seed 独立于结构迁移，生产无初始化业务数据时 no-op；开发幂等数据仅存在于测试/显式开发 fixture 流程。

### 7. DTO、OpenAPI 与审计

`Success<T>`、`Problem`、分页元信息是传输契约所需结构；PATCH 使用 `PatchField<T>` 枚举（Missing/Null/Value）及 serde default/自定义反序列化，Option 无法保留三态。金额无实际业务字段时只文档约定。分页请求校验后才形成 offset/limit，count 与数据复用相同租户条件；测试验证总数一致。

选择手工 `api/openapi.yaml` OpenAPI 3.1 作为本阶段可审阅契约，不引入必须的代码生成依赖；规范校验与路由清单比对测试防漂移。只写实际健康端点 paths，公共 schemas 覆盖通用 DTO/Problem/分页，业务路径示例不冒充已实现端点；测试专用路由用于验证 201/204/PATCH 等基础机制。生产不开 Swagger UI。

日志用 tracing-subscriber、EnvFilter，JSON 输出 stdout。instrument(skip_all) 后只补白名单字段；panic hook 禁止输出 payload，记录位置和类型化事件。request_id/身份关联用 span/instrument future，不跨 await 持 entered guard。schema 中标准字段用稳定名称，HTTP 4xx 分级；SQL 原始参数日志关闭。

`AuditEvent` 是必须持久化的领域记录，必要自定义结构与结果枚举用于表达审计语义；白名单过滤在入库前执行。成功关键操作写同一事务；失败事件在业务回滚后另行事务提交，审计失败显式告警并返回错误，不声称具备本阶段未实现的可靠队列。平台/系统事件 tenant_id 可空，租户事件不可缺失；不采样。

### 8. 生命周期、容器与测试闭环

serve：配置 → tracing → PgPool → 只读迁移检查、进程内发号器及服务 → Router → TcpListener → axum::serve。ready 同时检查启动状态、数据库和发号可用性；live 不访问依赖。Shutdown 先撤 ready，再停止监听、等待在途、停用发号器并关闭连接池，整个流程受一个 15 秒总 deadline 约束，不创建 worker 专用连接或续租任务。SIGTERM/Ctrl-C 测试通过子进程和容器执行。

Docker 多阶段编译 iam-cli，builder 拷贝 Cargo 文件、api、crates、.sqlx、migrations 等完整输入，SQLX_OFFLINE=true。runtime 非 root，CA 与动态运行库完整，exec ENTRYPOINT，健康检查工具需真实存在（可用镜像内小型 HTTP 工具），不假设有 curl。配置只读挂载或 env 注入，.dockerignore 排除 .env、target、.git 等敏感/无关内容。固定实际验证过的镜像标签或 digest。

Compose 默认三服务：postgres 持久卷/pg_isready；migrate 在健康后执行 up；api 在 migrate service_completed_successfully 后 serve。账号初始化 SQL 创建运行与迁移角色，密码从开发环境注入且不提交，数据库默认不发布宿主端口，调试可单独 override 到 loopback。seed 为显式一次性命令，发号 worker 与 api 不同。资源限制、日志轮转、只读配置、stop_grace_period（如 25 秒）与健康检查均明确配置。

测试分为 core/config/http 单元测试、ServiceExt 路由契约测试、真实 PostgreSQL 数据与事务测试、进程/容器测试。测试数据库使用隔离 database/schema，清理只针对测试资源；缺依赖明确失败而非 skip。P0 提供 Makefile 聚合检查，CI/CD 服务接入属后续 P1。

### 9. P0 需求追踪

编号以源文件为准，不另造需求优先级；以下区间均含端点，覆盖 84 个 P0。对应任务组和九份规格共同构成验收依据。

| 原编号 | 规格 | tasks 组 |
|---|---|---|
| INIT-001～002、005 | workspace-architecture | 1、3 |
| INIT-003～004、006～008、015 | configuration-lifecycle | 2、3、9 |
| INIT-009～014 | container-delivery | 1、10、11 |
| DB-001～004、006～013 | database-isolation | 4、6 |
| DB-005 | snowflake-identifiers | 5 |
| MIG-001～011 | database-migrations | 4、10、11 |
| MW-001～016 | request-security、api-contracts、observability-audit | 5、7、8、9 |
| LOG-001～012 | observability-audit | 3、9 |
| API-001～017 | api-contracts | 7、8、11 |

## Risks / Trade-offs

- [重启期间回拨或同毫秒重建可能重复发号] → 当前不提供持久化历史保证，部署先停旧进程，确认新发号时间晚于历史发号时间；时钟异常时暂停恢复。
- [错误配置多个相同 worker 进程] → 当前单实例由部署保证，应用不自动互斥；扩容前重新设计协调能力。
- [panic 与 body/timeout rejection 绕过普通响应层] → 外层统一收尾，ServiceExt 覆盖实际顺序、chunked body、404/405 和恢复路径。
- [私有类型不能约束恶意修改源码的适配器] → 信任边界限定为受审查启动适配器，普通模块无法直接构造；源码供应链另行管理。
- [手写 OpenAPI 与路由漂移] → 自动比较已注册路由清单、方法与安全声明，规范校验纳入 P0。
- [HTTP 超时不等于数据库回滚] → statement_timeout、显式事务与取消后数据库验证共同保护；不在事务内远程调用。
- [内存限流不提供多副本全局额度] → 明确单实例范围，不宣称分布式限制，后续 P1 按实际需求引入共享状态。

## Migration Plan

1. 先检查并保留现有源码差异，建立 Workspace，迁移有效占位逻辑，验证依赖图与 locked 构建。
2. 在独立 PostgreSQL 测试库执行 up/status、权限初始化和全部集成测试，生成 .sqlx，验证离线构建。
3. 验证 down/up、并发锁、失败迁移与备份恢复；已发布迁移不可修改，恢复流程须满足单实例发号约定；回退历史 WorkerGuard 时另外恢复完整高水位。
4. 构建同一版本镜像，迁移账号一次性执行 up，失败阻断；部署唯一 worker 的 api，ready 成功后才接入流量。
5. 回滚应用镜像需与 schema 向后兼容；schema 回滚仅在确认恢复方案后单独执行，必要时停机从备份恢复，禁止由 serve 自动降级 schema。

## Open Questions

仅部署环境细节留待实施验证：实际 stable/SQLx 兼容版本、固定容器 tag/digest、证书路径、生产代理网段和连接容量。它们不改变上述规格或任务分解，必须在相应构建/部署任务中记录验证结果。
