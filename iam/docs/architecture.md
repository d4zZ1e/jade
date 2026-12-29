# 工程边界

根目录为 edition 2024 virtual Workspace，统一依赖和 lint，仅 crates/cli 生成 api-server。api 是唯一 IAM 业务 library，api/src 下的业务模块默认私有，不建立独立 Cargo.toml。

依赖方向：cli → api/config/database/observability/http/core；api → http/core/database；http → core；database 无运行时项目依赖，测试使用 core。config 和 observability 按需依赖 core，core 不依赖其他项目 crate。Cargo.toml 中仅启用当前功能实际使用的依赖。

模块内部遵循 router/handler → service → domain；repository 实现领域仓储接口，domain 不引用 Axum 或 SQLx。业务 DTO、错误、权限声明、资源注册及审计事件由 api 对应模块维护。禁止公开 repository 或跨模块直接操作数据表。

跨模块事务由应用服务协调，同一事务中的所有 repository 和成功审计复用同一连接。错误回滚，更新检查受影响行数，不在事务内调用长时间外部网络。

AppState 由 api 定义，cli 装配；请求主体与租户只在请求 Extensions 中，共享状态不存放请求身份。PgPool 可克隆，不用 Mutex 串行化。

业务测试位于 api/src 对应模块及 api/tests；基础设施测试位于各自 crate。数据库集成测试必须连接真实隔离 PostgreSQL，测试 fixture 不进入生产迁移。缺测试数据库不得伪报通过。

原根 src/ 含用户未提交占位改动，暂保留原文件且不作为 Workspace 成员；原 main 占位内容已迁入 crates/cli/src/main.rs。认证、用户、凭据、租户、成员、资源目录、角色与 Casbin 授权服务均按本文件边界实现。生产认证验证 Access Token 后提取令牌携带的可选租户作用域，再读取数据库确认全局 User 为 active；`Tenant` 策略要求令牌携带作用域并通过 active 租户与唯一 active 成员解析构造可信 `TenantContext`；`Platform` 策略通过 active 平台角色分配验证独立平台资格，不依赖令牌作用域。任一前置门禁或授权失败均不执行 Handler 或租户业务 SQL。

## 授权与资源归属契约

- `JwtSecurityBackend::authorize` 将具名权限委托给 `AuthorizationService`。授权在 `REPEATABLE READ READ ONLY` 事务内读取 active 权限目录、当前域 active 角色与 `role_permissions`，使用请求局部 `casbin::Enforcer` 执行 allow-only RBAC with Domains；平台域为 `platform`，租户域为 `tenant:<tenant_id>`，缺角色、缺授权、未注册权限、scope/域不匹配或加载失败一律返回 403。
- `AuthorizationService::ensure_ownership(principal, target_tenant_id, owner_id, rule)` 提供同步归属硬约束：`TenantWide` 仅要求可信目标租户与主体域一致；`OwnerOnly` 还要求可信数据库行的 `owner_id` 等于主体 `user_id`。平台角色不能绕过 `OwnerOnly`，非平台/租户主体一律拒绝；目标不可见时由资源模块统一映射为 404。
- 单资源读取、更新、删除或恢复必须在同一事务中先按可信租户作用域与 ID 查询并锁定行，再将行内的 `tenant_id`/`owner_id` 交给归属约束，通过后才返回数据或写回。跨租户 ID 与不满足 owner 约束的记录都不暴露存在性。
- 列表、搜索、统计、计数、聚合与导出共享同一个 SQL 作用域谓词：在构造 count/page/export 查询前绑定可信 `tenant_id` 与必要的 `owner_id`，过滤、搜索、排序、分页均直接使用该谓词，禁止先读取全量后在 Rust 内存中过滤。用户与租户目录是平台全局资源，只接受平台路由授权和白名单过滤字段；成员、角色及后续租户资源在 SQL 层始终绑定可信租户/域。
- 批量更新、删除、恢复或分配在同一事务中按可信作用域与归属谓词锁定全部目标；任一目标缺失、跨租户或非 owner 时整个批次回滚，不产生部分成功。请求体、查询参数或 Header 中的 `tenant_id`/`owner_id` 不能覆盖服务端作用域；平台跨租户操作只能使用独立平台权限与显式路径目标。
- 生产 IAM 的角色、角色权限与成员按 `TenantWide` 处理；仅测试使用的 `OwnerOnly` fixture 位于 `api/tests/ownership.rs` 与 `api/tests/fixtures/owner_only.sql`，覆盖单资源、批量原子回滚、搜索、统计、导出以及现有用户/租户/成员服务的计数与排序作用域。

完整 Casbin 域模型、强制门禁顺序、系统角色模板、授权管理端点与 seed 运维边界见 [统一授权体系](authorization.md)。

已知 SQLSTATE/约束名称到错误类别的规则由拥有该表的 api repository 提供；database 只提供通用 map_known_constraints 机制，未知约束默认内部错误，不内置 IAM 表名或权限规则。

## 用户与凭据模块

两个模块按默认扁平文件组织，不创建空的 `domain/`、`app/`、`infrastructure/`、`http/` 目录：当前每个文件职责单一、规模仍小，直接使用 `domain.rs`、`service.rs`、`repository.rs`、`dto.rs`、`handler.rs`、`router.rs`、`error.rs`、`mod.rs` 更易导航；若后续按子域增长，再在模块内拆分为对应目录而不改变模块对外接口。

- `api/src/user/`：全局用户模型、规范化与校验在 `domain.rs`；`service.rs` 暴露公开的 `UserService`（create/list/get/update/lock_existing）；`repository.rs` 为模块私有，不导出 SQL Row 或 SQLx 类型。
- `api/src/credential/`：凭据类型、密码字节长度与验证器记录在 `domain.rs`；`service.rs` 暴露 `CredentialService`（get_password_metadata、set_password、revoke_password、凭据验证入口 `verify_password`，以及仅 crate 内认证可用的 `verify_login_password`）；`repository.rs` 私有。
- 跨模块协作只经公开服务接口：凭据设置在同一 `PgConnection`/事务上调用 `UserService::lock_existing` 锁住用户行，随后调用本模块 repository 与 `AuditService::record_success`，不直接访问 `users` 表。
- 可信身份与租户上下文由 api 控制：`AuditActor` 只能从未经客户端伪造的已验证 `RequestContext` 构造；`crates/http` 提供通用提取器、策略路由、中间件、请求/认证上下文（`context/request.rs`、`context/auth.rs`）与 `SnowflakeId`、`RequestId`（UUID v7）等通用标识，不依赖 api，也不包含用户或凭据业务。实体主键仍为 Snowflake BIGINT，`request_id` 独立采用 UUID v7 字符串。
- `build_router_with_security<B: SecurityBackend>` 供启动装配与测试注入安全后端；生产 `build_router` 使用从 `Services` 注入认证、用户、成员、角色与授权服务构造的 `JwtSecurityBackend`。

## 租户与成员模块

`api/src/tenant/` 与 `api/src/member/` 采用与用户/凭据相同的扁平模块布局，repository 均为模块私有，不导出 SQL Row 或 SQLx 类型：

- `tenant`：拥有共享 Schema 的 `tenants` 表，公开 `TenantService`（create/list/get/update/lock_existing）、`Tenant`、输入/过滤类型与 `TenantError`。`code` 规范化后全局唯一且创建后不可变，状态仅为 `active`/`disabled`，不提供硬删除；平台接口为 `/api/v1/tenants` 与 `/api/v1/tenants/{tenant_id}`，分别声明 `platform:tenant:read`、`platform:tenant:create` 与 `platform:tenant:update`。
- `member`：拥有共享 Schema 的中间关系表 `tenant_members`，公开 `MemberService`、`Member`、`MemberStatus`、输入/过滤类型与 `MemberError`。成员状态仅为 `active`/`disabled`/`removed`，数据库以 `UNIQUE (tenant_id, user_id)` 保证唯一，移除只更新状态，恢复只能通过显式 restore 且沿用原成员 ID；不提供成员 DELETE。
- 引用完整性：`tenant_members` 明确不使用指向 `tenants` 或 `users` 的外键。成员写入在同一应用事务中调用 `TenantService::lock_existing` 与 `UserService::lock_existing` 验证两个引用，再由数据库唯一约束与 CHECK 做最终防线；用户、租户和成员均无物理删除路径，运行角色也无 DELETE/TRUNCATE/DDL 权限。这一取舍及补偿边界见 [数据库与迁移](database.md)。
- 双入口：平台成员接口 `/api/v1/tenants/{tenant_id}/members` 及成员子资源使用路径中的目标 `tenant_id`，声明 `Platform` 策略与 `platform:member:read`/`platform:member:write`，且目标只来自路径 `tenant_id`；租户内接口 `/api/v1/tenant/members` 及成员子资源声明 `Tenant` 策略与 `iam:member:read`/`iam:member:write`，在 Access Token 与 active 全局 User 校验通过后按令牌携带的租户作用域确认 active 租户与唯一 active 成员后构造 `TenantContext`，Handler 只从该上下文读取作用域。主体限流与授权钩子位于上下文构造之后、Handler 之前，授权通过前不执行租户业务 SQL。两类入口共享 `MemberService` 的状态机、事务与审计，仅作用域来源和权限声明不同，契约见 [租户管理](tenants.md) 与 [成员管理](members.md)。
- 迁移边界：租户与成员表由 `202612280005_tenant_membership` 创建；未修改已发布迁移，详细约束与迁移顺序由 [数据库与迁移](database.md) 维护，OpenAPI 与 SQLx 离线元数据分别由 `api/tests/openapi.rs`、`cargo sqlx prepare --workspace --check` 验证。

## 身份认证模块

`api/src/auth/` 采用同样的扁平布局，不新增数据库表或迁移：

- `domain.rs` 与 `token.rs` 定义 Token 用途、声明和固定有效期（Access 86400 秒、Refresh 1296000 秒），调用 `jsonwebtoken` 完成 HS256 编码、签名、验签及标准时间/受众校验；不手写 JWT、Base64URL、HMAC、签名比较或过期判断。
- `service.rs` 编排登录、刷新和 Access Token 验证；登录复用 `UserService` 的规范化 username 查询与 `CredentialService` 的内部验证入口。`verify_access_token` 本身只做 JWT 验签并返回候选用户 ID，不查询数据库；受保护路由随后由 `JwtSecurityBackend::validate_user` 校验全局 User 状态。刷新仍重新确认用户为 active。Token 无服务端撤销列表，状态变化只对后续请求生效，边界见 [身份认证](authentication.md)。
- `limiter.rs` 持有进程内、有界的账号/IP 双维度固定窗口状态；容量来自 `http.rate_limit_capacity`，仅提供单实例额度，不承诺跨副本共享。
- 生产 `JwtSecurityBackend` 在 Authentication 成功后先由 `validate_user` 通过 `UserService` 确认全局用户存在且为 `active`，失败时 `Tenant` 策略统一映射为 `TenantDenied`、其他策略透传 `Forbidden`；随后 `membership` 调用 `MemberService::resolve_active_membership`（只检查 active 租户与唯一 active 成员，不重复查 User）返回成员 ID；`MemberService::resolve_active` 保留“先查 active User 再委托”的完整服务语义供直接调用方使用。`platform_access` 通过 `RoleService::has_active_platform_role` 验证 active 平台角色分配；`authorize(&Principal, permission)` 位于可信上下文构造、主体限流之后与 Handler 之前，委托 `AuthorizationService` 在对应 Casbin 域执行精确权限决策。active 成员关系不等于管理权限，具体顺序与边界见 [HTTP 安全机制](http-security.md)。
- `dto.rs`、`handler.rs`、`router.rs` 与 `error.rs` 维持 Public 登录/刷新接口、`Success<T>`/统一错误信封、敏感字段 `SecretString`、401 `WWW-Authenticate` 与 429 `Retry-After` 契约。

`crates/config` 的 `auth.jwt_secret` 必须由环境变量 `APP_AUTH__JWT_SECRET` 或只读配置注入，`serve` 与 `config check` 在启动前要求原始长度至少 32 字节；CLI 只把 `SecretString` 移入 `Services::new`，不通过 `AppState` 或公开 DTO 暴露原值。密钥配置与生成见 [配置与命令](configuration.md)。认证成功与失败使用脱敏安全日志，不新增持久化认证审计或服务端 Token 状态。
