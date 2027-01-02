# 工程边界

根目录为 edition 2024 virtual Workspace，统一依赖和 lint，仅 crates/cli 生成 api-server。api 是唯一 IAM 业务 library，api/src 下的业务模块默认私有，不建立独立 Cargo.toml。

依赖方向：cli → api/config/database/observability/http/core；api → http/core/database；http → core；database 无运行时项目依赖，测试使用 core。config 和 observability 按需依赖 core，core 不依赖其他项目 crate。Cargo.toml 中仅启用当前功能实际使用的依赖。

每个业务模块遵循 DDD 经典四层布局，按实际用途创建 `domain/`、`service/`、`infrastructure/`、`http/` 子目录，不创建空目录：

- `domain/`：领域模型、值对象、领域错误与 Repository trait 定义；不包含 Axum Handler 或 SQLx 查询实现。
- `service/`：用例编排、事务边界、行锁顺序与审计编排；通过 Repository trait 操作领域对象，不注入或调用其他模块的 Service。
- `infrastructure/`：基础设施适配与持久化实现，包括 SQLx Repository 实现、已知约束到领域错误的映射、按需的事务片段 `tx.rs`，以及密码哈希、JWT 编解码、限流、Casbin 策略求值等。
- `http/`：HTTP 协议相关内容，包括 DTO、Handler、Router、HTTP 错误响应映射、路由权限声明与安全后端适配；不包含业务 SQL。

同一模块内依赖方向为 `http → service → domain`，`infrastructure` 实现 `domain` 定义的 Repository/端口并由 `service` 调用。每个业务模块拥有自己的表、SQL、领域类型与 Repository trait；Repository 实现封装本表 SQL 与映射，不导出 SQL Row 或 SQLx 类型。模块 `mod.rs` 仅声明子模块并导出必要的公开类型与服务。业务模块的 Service 不跨模块操作业务表；domain 不引用 Axum 或 SQLx。业务 DTO、HTTP 错误、权限声明、资源注册及审计事件由 api 对应模块维护。

跨聚合写用例归入拥有该用例的模块 `service/`（认证、凭据、成员、角色）：由用例编排层开启事务、按固定顺序调用相关模块 crate 内的 Repository 事务片段获取行锁、执行业务写入、在同一连接写入成功审计并统一提交或回滚。跨模块只读查询也由使用数据的模块通过显式 SQL 或目标模块开放的只读端口读取，不跨模块借用私有 repository。错误回滚，更新检查受影响行数，不在事务内调用长时间外部网络；回滚后的失败审计使用独立事务。

AppState 由 api 定义，cli 装配；请求主体与租户只在请求 Extensions 中，共享状态不存放请求身份。PgPool 可克隆，不用 Mutex 串行化。

业务测试位于 api/src 对应模块及 api/tests；基础设施测试位于各自 crate。数据库集成测试必须连接真实隔离 PostgreSQL，测试 fixture 不进入生产迁移。缺测试数据库不得伪报通过。

原根 src/ 含用户未提交占位改动，暂保留原文件且不作为 Workspace 成员；原 main 占位内容已迁入 crates/cli/src/main.rs。认证、用户、凭据、租户、成员、资源目录、角色与 Casbin 授权服务均按本文件边界实现。生产认证验证 Access Token 后提取令牌携带的可选租户作用域，再读取数据库确认全局 User 为 active；统一登录只接受用户名与密码，签发无租户作用域令牌并返回 Workspace 模型（user、workspaces、defaultWorkspaceId），平台管理员获得 platform 工作区、活跃租户成员获得 tenant:<id> 工作区；`/api/v1/auth/switch-tenant` 在校验 active 成员关系后换发带目标租户作用域的新 Token 对；`Tenant` 策略要求令牌携带作用域并通过 active 租户与唯一 active 成员解析构造可信 `TenantContext`；`Platform` 策略通过 active 平台角色分配验证独立平台资格，不依赖令牌作用域。任一前置门禁或授权失败均不执行 Handler 或租户业务 SQL。

## 授权与资源归属契约

- `JwtSecurityBackend::authorize` 将具名权限委托给 `AuthorizationService`。授权服务持有自己的只读授权查询模型，在 `REPEATABLE READ READ ONLY` 事务内直接读取 active 权限目录、当前域 active 角色与 `role_permissions` 的一致快照，再使用请求局部 `casbin::Enforcer` 执行 allow-only RBAC with Domains；平台域为 `platform`，租户域为 `tenant:<tenant_id>`，缺角色、缺授权、未注册权限、scope/域不匹配或加载失败一律返回 403。
- `AuthorizationService::ensure_ownership(principal, target_tenant_id, owner_id, rule)` 提供同步归属硬约束：`TenantWide` 仅允许 Tenant 主体且要求可信目标租户与主体域一致；`OwnerOnly` 还要求可信数据库行的 `owner_id` 等于主体 `user_id`。Platform、Authenticated、Internal 主体一律拒绝，平台角色不能绕过租户或 owner 约束；目标不可见时由资源模块统一映射为 404。
- 单资源读取、更新、删除或恢复必须在同一事务中先按可信租户作用域与 ID 查询并锁定行，再将行内的 `tenant_id`/`owner_id` 交给归属约束，通过后才返回数据或写回。跨租户 ID 与不满足 owner 约束的记录都不暴露存在性。
- 列表、搜索、统计、计数、聚合与导出共享同一个 SQL 作用域谓词：在构造 count/page/export 查询前绑定可信 `tenant_id` 与必要的 `owner_id`，过滤、搜索、排序、分页均直接使用该谓词，禁止先读取全量后在 Rust 内存中过滤。用户与租户目录是平台全局资源，只接受平台路由授权和白名单过滤字段；成员、角色及后续租户资源在 SQL 层始终绑定可信租户/域。
- 批量更新、删除、恢复或分配在同一事务中按可信作用域与归属谓词锁定全部目标；任一目标缺失、跨租户或非 owner 时整个批次回滚，不产生部分成功。请求体、查询参数或 Header 中的 `tenant_id`/`owner_id` 不能覆盖服务端作用域。
- 生产 IAM 的角色、角色权限与成员按 `TenantWide` 处理；仅测试使用的 `OwnerOnly` fixture 位于 `api/tests/ownership.rs` 与 `api/tests/fixtures/owner_only.sql`，覆盖单资源、批量原子回滚、搜索、统计、导出以及现有用户/租户/成员服务的计数与排序作用域。

完整 Casbin 域模型、强制门禁顺序、系统角色模板、授权管理端点与 seed 运维边界见 [统一授权体系](authorization.md)。

已知 SQLSTATE/约束名称到错误类别的规则由拥有该表的 api repository 提供；database 只提供通用 map_known_constraints 机制，未知约束默认内部错误，不内置 IAM 表名或权限规则。

## 用户与凭据模块

两个模块均采用四层布局，Repository trait 位于 `domain/repository.rs`，SQLx 实现与 crate 内事务片段位于 `infrastructure/`，HTTP 协议层位于 `http/`。

- `api/src/user/`：全局用户模型、规范化与校验在 `domain/`；`UserRepository` 定义在 `domain/repository.rs`；`service/mod.rs` 暴露公开的 `UserService`（create/list/get/update）；`infrastructure/repository.rs` 实现 SQLx Repository，`infrastructure/tx.rs` 仅向 crate 内用例暴露 `lock_existing`、按规范化 username 查询、存在性检查等事务/只读片段；`http/` 包含 DTO、Handler、Router 与 HTTP 错误映射，不导出 SQL Row 或 SQLx 类型。
- `api/src/credential/`：凭据类型、密码字节长度、验证器记录与 `CredentialRepository` 在 `domain/`；`infrastructure/password.rs` 负责 Argon2id 哈希与验证，`infrastructure/repository.rs` 实现仓储，`infrastructure/tx.rs` 提供事务片段；`service/credential_service.rs` 暴露只读/验证 `CredentialService`（get_password_metadata、verify_password 与 crate 内认证可用的 verify_login_password），`service/use_cases.rs` 的 `CredentialUseCases` 负责 set/revoke 与初始管理员凭据，通过 `user::tx::lock_existing` 锁定用户、`credential::tx` 写入并同事务记录成功审计；`http/` 为协议层。
- 可信身份与租户上下文由 api 控制：`AuditActor` 只能从未经客户端伪造的已验证 `RequestContext` 构造；`crates/http` 提供通用提取器、策略路由、中间件、请求/认证上下文（`context/request.rs`、`context/auth.rs`）与 `SnowflakeId`、`RequestId`（UUID v7）等通用标识，不依赖 api，也不包含用户或凭据业务。实体主键仍为 Snowflake BIGINT，`request_id` 独立采用 UUID v7 字符串。
- `build_router_with_security<B: SecurityBackend>` 供启动装配与测试注入安全后端；生产 `build_router` 使用从 `Services` 注入认证、用户、成员、角色与授权服务构造的 `JwtSecurityBackend`。

## 租户与成员模块

`api/src/tenant/`、`api/src/member/` 与 `api/src/overview/` 均采用四层布局，Repository trait 位于 `domain/repository.rs`，SQLx 实现不导出 SQL Row 或 SQLx 类型：

- `tenant`：拥有共享 Schema 的 `tenants` 表，`domain/` 定义 `Tenant`、输入/过滤类型、`TenantError` 与 `TenantRepository`；`service/mod.rs` 公开 `TenantService`（create/list/get/update）；`infrastructure/repository.rs` 实现仓储，`infrastructure/tx.rs` 向 crate 内用例暴露 `lock_existing`、存在性与租户 ID 列表查询；`http/` 提供平台接口 DTO、Handler、Router 与错误映射。`code` 规范化后全局唯一且创建后不可变，状态仅为 `active`/`disabled`，不提供硬删除；平台接口为 `/api/v1/tenants` 与 `/api/v1/tenants/{tenant_id}`，分别声明 `platform:tenant:read`、`platform:tenant:create` 与 `platform:tenant:update`。
- `member`：拥有共享 Schema 的中间关系表 `tenant_members`，`domain/` 定义成员模型、状态机、`MemberError` 与 `MemberRepository`；`service/mod.rs` 的 `MemberService` 负责 list/get 与 active 成员关系解析，`service/use_cases.rs` 的 `MemberUseCases` 负责新增、状态更新与 restore；`infrastructure/tx.rs` 只暴露本表事务片段；`http/` 提供协议层。成员状态仅为 `active`/`disabled`/`removed`，数据库以 `UNIQUE (tenant_id, user_id)` 保证唯一，移除只更新状态，恢复只能通过显式 restore 且沿用原成员 ID；不提供成员 DELETE。
- `overview`：`domain/` 定义总览模型、错误与 Repository trait；`service/mod.rs` 的 `OverviewService` 提供当前租户只读总览；`infrastructure/repository.rs` 通过单条显式 SQL 按可信 `TenantContext.tenant_id` 聚合租户资料、运行时长、成员状态统计、角色状态与系统/自定义统计、可用租户权限数、成员角色分配数与角色权限授予数；`http/` 提供 `GET /api/v1/tenant/overview` 协议层，声明 `Tenant` 策略与 `iam:overview:read`。不跨模块借用 repository，不写入审计或其他业务表。
- 引用完整性：`tenant_members` 明确不使用指向 `tenants` 或 `users` 的外键。成员写入由 `member/service/use_cases.rs` 的 `MemberUseCases` 在同一事务中按固定顺序调用 `tenant::tx::lock_existing`、`user::tx::lock_existing` 与 `member::tx`，再由数据库唯一约束与 CHECK 做最终防线；用户、租户和成员均无物理删除路径，运行角色也无 DELETE/TRUNCATE/DDL 权限。这一取舍及补偿边界见 [数据库与迁移](database.md)。
- 租户内唯一入口：成员仅通过 `/api/v1/tenant/members` 及成员子资源管理，声明 `Tenant` 策略与 `iam:member:read`/`iam:member:write`，在 Access Token 与 active 全局 User 校验通过后按令牌携带的租户作用域确认 active 租户与唯一 active 成员后构造 `TenantContext`，Handler 只从该上下文读取作用域。主体限流与授权钩子位于上下文构造之后、Handler 之前，授权通过前不执行租户业务 SQL。平台 HTTP 路由不管理租户成员或角色（原 `/api/v1/tenants/{tenant_id}/members...` 与 `/api/v1/platform/tenants/{tenant_id}/...` 已移除并返回 404），平台只管平台域资源；租户内部完全由本租户 active 成员及其租户域角色自治。`MemberUseCases::*_trusted` 仅作为测试/本地装配夹具按显式 `tenant_id` 直入服务层，不对应 HTTP 路由，也不由平台权限授予；新租户首个 active 成员与 `tenant_admin` 由本地可信 `seed --tenant-admin-tenant-id ... --tenant-admin-user-id ...` 初始化。契约见 [租户管理](tenants.md) 与 [成员管理](members.md)。
- 迁移边界：租户与成员表由 `202612280005_tenant_membership` 创建；未修改已发布迁移，详细约束与迁移顺序由 [数据库与迁移](database.md) 维护，OpenAPI 与 SQLx 离线元数据分别由 `api/tests/openapi.rs`、`cargo sqlx prepare --workspace --check` 验证。

## 身份认证模块

`api/src/auth/` 采用四层布局，不新增数据库表或迁移：

- `domain/mod.rs` 定义 Token 用途、声明、固定有效期（Access 86400 秒、Refresh 1296000 秒）与工作空间会话模型；`infrastructure/token.rs` 调用 `jsonwebtoken` 完成 HS256 编码、签名、验签及标准时间/受众校验，不手写 JWT、Base64URL、HMAC、签名比较或过期判断。
- 认证的跨模块用例编排位于 `service/mod.rs`：`AuthService::login` 只接收规范化 username 与密码，验证 active 用户后通过只读查询构造 `WorkspaceContext`（user、按可见范围构造的 platform/TENANT workspaces 与 defaultWorkspaceId），并签发不含租户作用域的 Token 对。`AuthService::switch_tenant` 通过 `user::tx` 与 `member::tx` 重新确认 active 用户、active 目标租户和唯一 active 成员关系，再签发携带目标租户作用域的新 Token 对与最新 Workspace 模型。`verify_access_token` 本身只做 JWT 验签并返回候选用户 ID，不查询数据库；受保护路由随后由 `JwtSecurityBackend::validate_user` 校验全局 User 状态。刷新重新确认用户为 active 并沿用 Refresh Token 携带的作用域。Token 无服务端撤销列表，状态变化只对后续请求生效，边界见 [身份认证](authentication.md)。
- `infrastructure/limiter.rs` 持有进程内、有界的账号/IP 双维度固定窗口状态；容量来自 `http.rate_limit_capacity`，仅提供单实例额度，不承诺跨副本共享。
- 生产 `JwtSecurityBackend` 在 Authentication 成功后先由 `validate_user` 通过 `UserService` 确认全局用户存在且为 `active`，失败时 `Tenant` 策略统一映射为 `TenantDenied`、其他策略透传 `Forbidden`；随后 `membership` 调用 `MemberService::resolve_active_membership`（只检查 active 租户与唯一 active 成员，不重复查 User）返回成员 ID；`MemberService::resolve_active` 保留“先查 active User 再委托”的完整服务语义供直接调用方使用。`platform_access` 通过 `RoleService::has_active_platform_role` 验证 active 平台角色分配；`authorize(&Principal, permission)` 位于可信上下文构造、主体限流之后与 Handler 之前，委托 `AuthorizationService` 在对应 Casbin 域执行精确权限决策。active 成员关系不等于管理权限，具体顺序与边界见 [HTTP 安全机制](http-security.md)。
- `http/` 下的 `dto.rs`、`handler.rs`、`router.rs`、`error.rs` 与 `security.rs` 维持 Public 登录/刷新接口、Authenticated `switch-tenant` 接口、`LoginResponse` 中的 user/workspaces/defaultWorkspaceId、`Success<T>`/统一错误信封、敏感字段 `SecretString`、401 `WWW-Authenticate` 与 429 `Retry-After` 契约，并提供 `JwtSecurityBackend` 安全适配。

## 授权、资源与目录模块

- `api/src/resource/`：`domain/catalog.rs` 声明版本化资源与权限目录，`domain/repository.rs` 定义 `ResourceRepository`；`service/mod.rs` 的 `CatalogService` 负责目录同步与查询；`infrastructure/repository.rs` 实现 SQLx 仓储，`infrastructure/tx.rs` 提供 crate 内事务片段；`http/` 提供目录查询协议层。
- `api/src/role/`：`domain/` 定义角色模型、系统角色模板与 `RoleRepository`；`service/mod.rs` 的 `RoleService` 负责角色生命周期、权限授予与成员/平台用户角色分配；`infrastructure/repository.rs` 实现 SQLx 仓储；`http/` 提供角色管理协议层。
- `api/src/permission/`：`domain/` 定义 Casbin 模型、`OwnershipRule` 与 `AuthorizationRepository`；`infrastructure/repository.rs` 提供只读授权快照查询，`infrastructure/policy.rs` 负责 Casbin 请求级策略求值；`service/mod.rs` 的 `AuthorizationService` 编排授权与归属检查。该模块不直接暴露 HTTP 端点。
- `api/src/audit/`：`domain/` 定义审计事件、结果与失败原因，`infrastructure/repository.rs` 负责持久化，`service/mod.rs` 提供 `AuditService`；无独立 `http/` 层。
- `api/src/health/`：仅含 `http/` 协议层与探针路由，无领域模型或持久化需求。

`crates/config` 的 `auth.jwt_secret` 必须由环境变量 `APP_AUTH__JWT_SECRET` 或只读配置注入，`serve` 与 `config check` 在启动前要求原始长度至少 32 字节；CLI 只把 `SecretString` 移入 `Services::new`，不通过 `AppState` 或公开 DTO 暴露原值。密钥配置与生成见 [配置与命令](configuration.md)。认证成功与失败使用脱敏安全日志，不新增持久化认证审计或服务端 Token 状态。
