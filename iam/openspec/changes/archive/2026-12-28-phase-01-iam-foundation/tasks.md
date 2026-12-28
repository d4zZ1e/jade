# Tasks

任务仅覆盖 Phase 01 P0，原编号映射见 design.md 第 9 节。所有复选框表示待实施，文档生成不代表验收完成。按组号推进，涉及后续组件的装配在第 9 组集成；真实数据库测试使用独立测试库，不依赖生产凭证。

## 1. Workspace 与工程边界

- [x] 1.1 核对 `src/lib.rs`、`src/main.rs` 的用户差异后迁移有效内容，建立 virtual Workspace 与七个 iam 前缀成员；用 git diff 确认未覆盖无关改动，cargo metadata 确认 members、edition 与唯一二进制正确。
- [x] 1.2 配置 workspace.package/dependencies/lints 继承、兼容 resolver、Rust stable 及实际验证过的依赖组合；生成唯一 Cargo.lock，用 `cargo build --workspace --locked` 验证并记录工具链及 SQLx features。
- [x] 1.3 在 api/src 建立 state/router 及 auth/user/tenant/member/role/permission/resource/audit 模块入口，只为本阶段实际行为添加分层文件；检查不存在业务子 Cargo.toml、http→api 或 core→其他项目 crate 依赖。
- [x] 1.4 编写模块边界与测试布局文档，说明 router/handler→service→domain、私有 repository、业务错误归属及跨模块事务；用公开接口审阅和 cargo tree 验证描述符合实际依赖。
- [x] 1.5 提供 Makefile 的 fmt/clippy/build/unit-test 基础目标、rustfmt/lint 配置和忽略敏感文件规则；执行相应命令验证，确认真实 .env 不进入版本控制。

## 2. Figment 配置与 clap 命令

- [x] 2.1 实现分组 AppConfig、默认值、default/development TOML、APP_ 双下划线映射及显式非敏感 CLI 覆盖；单元测试覆盖完整优先级、嵌套字段及未指定 CLI 不覆盖配置。
- [x] 2.2 实现端口、正超时、池参数、worker、生产日志/TLS/代理/CORS 的跨字段校验；测试必填缺失、非法环境路径、缺失文件和敏感内容脱敏，错误不输出配置原值。
- [x] 2.3 用 clap derive 定义全局参数与 serve、migrate up/status/down、seed、config check；命令解析测试覆盖所有 help、steps 边界、无效参数及生产回滚确认参数。
- [x] 2.4 实现按命令加载配置及依赖、非零失败退出；进程测试证明 help 不需要配置，config check 在有效配置但数据库离线时成功且不初始化 PgPool/发号器。
- [x] 2.5 提供 .env.example 和配置/CLI 文档，不设置共享 worker 默认值；按样例完成一次脱敏 config check，并扫描文档与样例确保无真实凭证。

## 3. 应用装配与基础日志

- [x] 3.1 在 api 定义 AppState/Services 及可独立调用的 Router 构造接口，cli 仅装配；单元测试证明构造不启动监听器，状态中无当前用户/租户且不对 PgPool 额外加 Mutex。
- [x] 3.2 实现 tracing-subscriber JSON/开发格式、EnvFilter、UTC 标准字段与 stdout 输出；捕获测试验证环境、版本、级别和字段格式，不把 4xx 统一记录为 ERROR。
- [x] 3.3 实现白名单日志工具、脱敏错误链及禁止泄露 payload 的 panic hook；以唯一哨兵测试配置、Debug、SQL 错误和 panic 输出无敏感值，并编写日志使用约定。
- [x] 3.4 定义生命周期就绪状态、shutdown 通知与服务依赖注入边界；使用 fake 依赖验证状态转换及请求状态互不覆盖，完整信号/数据库测试在第 9 组落地。

## 4. PostgreSQL、迁移与 Seed

- [x] 4.1 建立独立真实 PostgreSQL 测试启动与清理脚本、隔离库/schema 和必要连接环境；测试缺失数据库明确失败、并发测试不互相污染，提供本组即可使用的启动文档。
- [x] 4.2 实现 PgPoolOptions 全部参数、连接后 statement_timeout、证书及主机名验证；真实数据库测试覆盖获取超时、慢查询取消、池恢复及错误脱敏。
- [x] 4.3 创建基础设施可逆迁移和 sqlx::migrate! 构建跟踪，包含 audit_events 所需 schema，并以后续清理迁移删除历史 worker 状态，禁止迁入业务 fixture；空库 up/status/up 测试验证仅使用 `_sqlx_migrations` 且迁移变化触发重建。
- [x] 4.4 接通 SQLx Migrator up/status/undo、正 steps、生产确认与 recovery-plan 校验；真实数据库测试覆盖 down/up、不可逆拒绝、并发锁、失败 SQL、dirty 状态及校验和不一致。
- [x] 4.5 提供迁移/运行角色初始化与授权 SQL、单实例 worker 配置部署步骤；以运行账号实测 CREATE/ALTER/DROP 被拒、正常 DML 允许，服务启动不执行 DDL。
- [x] 4.6 实现独立幂等 Seed，生产无业务数据时安全 no-op，开发数据仅进入显式 fixture 环境；重复执行测试证明无重复、不重置敏感字段、不创建生产固定密码或测试账号。
- [x] 4.7 编写迁移发布、生产 down 确认、备份及恢复手册；在隔离数据库实测 pg_dump/恢复、结构/数据核对和再次迁移，并记录失败阻断条件，包含 worker 状态恢复限制。

## 5. Snowflake 与单实例部署边界

- [x] 5.1 在 core 实现 SnowflakeId 的正数校验、固定 epoch/位布局、字符串 serde 和底层 i64 转换；单元测试覆盖大整数精度、非法输入、JSON number 拒绝及边界值，database 测试覆盖 BIGINT 往返。
- [x] 5.2 集成现有 flakemint 线程安全生成器、非等待接口及库可控时钟，删除本地序列计数、位拼装和回拨算法；测试多线程唯一性、跨 worker、同毫秒 4096 上限、时钟回拨、epoch 前时间和时间位溢出，确认无随机降级或忙循环。
- [x] 5.3 删除 database WorkerGuard、worker 专用连接与续租任务；运行时依赖树不再由 database 依赖 core，发号器由 cli 使用显式 worker 配置初始化。
- [x] 5.4 新增迁移清理历史 worker 表和保护函数，保留旧迁移校验和；真实 PostgreSQL 验证 up/down/up，回退历史二进制的高水位恢复限制写入恢复方案。
- [x] 5.5 实现只读 schema 启动检查，无迁移/缺迁移/dirty/校验和失败时不监听且不执行 DDL；真实进程验证数据库中断时 live=200、ready=503、发号不依赖数据库。
- [x] 5.6 文档明确单实例、worker 由部署保证唯一、先停后启和安全重启时钟；测试明确同 worker 同毫秒重建可能重复，不承诺跨重启回拨安全。

## 6. 可信上下文与租户数据访问 fixture

- [x] 6.1 在 core 实现主体分类、RequestContext、私有 TenantContext 与受控验证编排，提供启动适配器注入接口；compile-fail 测试证明普通业务不能直接构造/反序列化可信对象。
- [x] 6.2 实现默认拒绝的认证、租户解析及授权适配器，fake 仅经可信验证入口注入；测试伪造 Header、无身份、非成员租户选择、平台/租户混用均不形成合法上下文。
- [x] 6.3 建立测试专用 tenants/roles/members/关联表和 repository，SQL 全部绑定参数并强制上下文；真实数据库验证非空 tenant、正 ID、租户内唯一及双归属复合外键约束。
- [x] 6.4 执行跨租户读写、删除、关联、批量、聚合及统计矩阵测试，确认不可见单资源 404、批量越界无越权副作用；验证 updated_at 维护及 rows_affected 检查。
- [x] 6.5 用真实事务验证共享连接提交、显式/drop 回滚、第二步失败、HTTP 取消后的数据库状态和后续连接可用性；把事务规范及禁止长网络调用写入数据库文档。
- [x] 6.6 实现 SQLSTATE+已知约束到基础错误的转换；测试唯一冲突、外键冲突、不可用和未知错误分类，不依赖错误字符串或泄露数据库原文。

## 7. API 响应、DTO 与分页

- [x] 7.1 在 http 实现成功 envelope、Problem Details、稳定错误码及携带可信 request_id 的转换入口；契约测试覆盖状态、Content-Type、errors 与内部错误脱敏，不引入 http→database 依赖。
- [x] 7.2 实现 Json/Query/Path rejection、404/405 fallback 和 Tower 错误统一转换；ServiceExt 测试覆盖 400/415/422、Allow、WWW-Authenticate、Retry-After，以及 204 不输出 JSON。
- [x] 7.3 实现分页校验、checked offset 上限、排序白名单与稳定 ID 次序；fixture 测试覆盖默认值、page_size 1～100、溢出、注入和 data/count 条件一致。
- [x] 7.4 实现 PATCH 三态、UTC 时间及 snake_case 枚举 DTO 示例，禁止凭证模型直接序列化；测试缺失/null/实际值、大整数和字段白名单，并记录 API 兼容性规则。
- [x] 7.5 编写 api/openapi.yaml 的 OpenAPI 3.1 健康路径与通用 DTO/错误/分页/安全 schemas、Header 语义；使用规范校验及路由清单比对验证，确认未宣称实现 IAM CRUD，生产无公开 Swagger UI。

## 8. HTTP 安全策略与中间件

- [x] 8.1 实现 RoutePolicy 与必须声明策略的注册入口，api 聚合实际路由，测试路由覆盖五种安全分类；测试未声明路由不可开放、Public 健康路由可访问，其余生产适配器默认拒绝且 Handler 不执行。
- [x] 8.2 实现服务端 Snowflake Request ID、请求 Extensions 与响应收尾，替换客户端输入 ID；测试请求体/响应头/日志 ID 一致、并发无串用，发号失败在业务副作用前停止处理。
- [x] 8.3 按规格装配 ServiceBuilder/Recovery/Access Log/错误处理边界；事件序列测试验证实际顺序，正常及 404/405/Panic/Timeout 响应都有必要安全 Header 和 request_id，Panic 无 payload 泄露。
- [x] 8.4 实现可信代理链解析、默认拒绝 CORS、允许来源预检及 HSTS/其他安全 Header；测试伪造 X-Forwarded-For、多跳代理、合法/非法 origin、预检不执行鉴权，补充部署规则文档。
- [x] 8.5 实现 30 秒默认超时与 2 MiB JSON body 限制；ServiceExt 测试边界、Content-Length 和 chunked 超限的统一 413、超时 504，确认不进入业务服务。
- [x] 8.6 实现认证前 IP 与认证后主体内存限流、100/s 主体默认值、有界状态清理和 Retry-After；可控时钟测试隔离、恢复与容量上限，文档明确多实例非全局及后续登录双维度规则。

## 9. 审计、健康检查及完整生命周期

- [x] 9.1 在 api/audit 实现 AuditEvent、白名单过滤和 SQLx 持久化 repository；真实数据库往返测试平台/租户事件、ID/UTC 时间、敏感字段剔除和不受运行日志采样影响。
- [x] 9.2 实现成功审计与业务同事务、失败事件在回滚后独立持久化；故障测试覆盖审计失败回滚、失败事件留存、存储故障显式告警与错误返回，补充审计接口使用文档。
- [x] 9.3 接通请求 span、安全拒绝日志、最终 Access Log 及全链路脱敏；并发成功/4xx/5xx/Panic 测试验证身份关联、模板 route、耗时字段和敏感哨兵不泄露。
- [x] 9.4 在 cli 按配置→tracing→PgPool/worker→服务→Router→监听顺序完成 serve 装配；进程测试确认 serve 不迁移、装配失败非零退出且不留监听器。
- [x] 9.5 实现 Public live/ready：live 不探测数据库，ready 有界检测数据库/worker/生命周期；探针不生成 request_id 且绕过依赖型中间件，保留安全 Header/Recovery/短超时；HTTP 与真实依赖故障测试验证预留区间耗尽后仍返回 200/503、无连接串泄露以及关机前撤销 ready。
- [x] 9.6 实现 SIGTERM/Ctrl-C 和统一 15 秒 shutdown 总 deadline，处理在途请求、进程内发号器停用及 PgPool 关闭；子进程测试短请求完成、长请求有界退出、阻塞工作不占 Tokio worker，并写生命周期说明。

## 10. Docker 与 Compose

- [x] 10.1 实现固定版本多阶段 Dockerfile、SQLX_OFFLINE locked release 构建及最小非 root runtime；无数据库构建验证依赖完整、迁移变更触发重建、镜像不含凭证且健康检查工具确实可用。
- [x] 10.2 实现 postgres/migrate/api Compose、持久卷、健康检查、独立凭证及 service_completed_successfully 门禁；空卷启动和故障迁移测试验证 ready/阻断，数据库无默认公网端口映射。
- [x] 10.3 配置 exec ENTRYPOINT、只读配置注入、唯一 worker、资源限制、日志轮转和大于 15 秒的 stop_grace_period；容器测试验证非 root、SIGTERM 正常传达；worker 的单实例更新和安全时钟要求由部署文档明确约定。
- [x] 10.4 编写 README 的 build/up/ps/logs/migrate/seed 操作和生产 HTTPS/账号/worker 差异；按文档在隔离环境实测重复启动、运行账号无 DDL、迁移失败阻断及备份恢复，记录实际镜像版本。

## 11. 联合验收与交付证据

- [x] 11.1 在迁移后的专用 prepare 数据库生成并提交 .sqlx，必要时加载测试 fixture；执行 `cargo sqlx prepare --workspace --check` 及 SQLX_OFFLINE=true 构建，确认离线与 schema 一致且无生产凭证依赖。
- [x] 11.2 完成 Makefile 全量门禁并执行 `cargo fmt --check`、`cargo clippy --workspace --all-targets --all-features -- -D warnings`、`cargo test --workspace`、`cargo build --workspace --locked`；记录工具链、features、真实数据库和命令结果，失败不标记完成。
- [x] 11.3 执行 `docker compose build`、`docker compose up -d`、健康/持久化/SIGTERM/迁移失败门禁联合验收；以独立测试卷记录结果，不清理用户数据库或生产卷。
- [x] 11.4 对照源需求第 9 节 P0 Checklist、设计追踪表与全部规格场景检查证据，确认 84 个 P0 均有实现/测试/文档支撑，业务 CRUD 与 P1～P3 未误纳入已完成范围。
