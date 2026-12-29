# Tasks

## 1. 依赖、领域类型与安全接口

- [x] 1.1 在根 `Cargo.toml` 与 `api/Cargo.toml` 增加固定主版本的 `casbin` 依赖，只启用当前使用的 `runtime-tokio` 等特性并更新 `Cargo.lock`；执行 `cargo tree -p iam-api -i casbin` 与 `cargo check -p iam-api --locked`，确认未引入 async-std 运行时或无关依赖。
- [x] 1.2 在 `api/src/resource/`、`api/src/role/`、`api/src/permission/` 落盘领域类型：`ResourceScope`、`ResourceStatus`、`PermissionStatus`、`RoleStatus`、`Resource`、`Permission`、`Role`、`NewRole`、`RoleChanges`，实现两段资源码、三段权限码、角色码/名称、三态 `description` 和作用域校验；增加单元测试覆盖合法/非法编码、通配符拒绝、平台/租户域映射与 PATCH 三态。
- [x] 1.3 在 `crates/core/src/context.rs` 为 `SecurityBackend` 增加 `platform_access(user_id)`，不再接受身份证据直接自报平台资格；更新 `Security::establish_verified` 与全部测试后端，验证只有 active 平台角色证据才能构造 `PrincipalScope::Platform`，并运行 `cargo test -p iam-core --locked`。

## 2. 数据库迁移与持久化

- [x] 2.1 新增 `migrations/202612290001_unified_authorization.up.sql` 与 `.down.sql`，创建 `resources`、`permissions`、`roles`、`role_permissions`、`tenant_member_roles`、`platform_user_roles`，加入命名 CHECK、唯一约束、`domain`/`tenant_id` 复合外键、必要索引、系统角色删除 trigger 与 `tenant_members (tenant_id,id)` 唯一约束；在隔离 PostgreSQL 执行 up/status/down/up，并在 `crates/database/tests/postgres.rs` 验证跨租户/跨平台混合写入、重复授权与系统角色删除均被拒绝。
- [x] 2.2 在新迁移中为 `iam_runtime` 授予授权表所需最小 SELECT/INSERT/UPDATE/列级 UPDATE/DELETE 权限，不授 DDL、TRUNCATE、系统角色删除或受保护列 UPDATE；在 `crates/database/tests/postgres.rs` 使用真实 `iam_runtime` 角色验证目录与角色写入成功、跨租户外键失败、系统角色删除/受保护列修改/清表/DDL 失败，并执行对应数据库测试通过。
- [x] 2.3 在 `api/src/resource`、`api/src/role` 实现模块私有 repository，覆盖目录 upsert/禁用、角色分页与乐观锁、角色权限幂等授予/撤销、成员与平台用户分配、同事务读取接口和已知约束错误映射；增加真实 PostgreSQL 测试验证唯一冲突、跨域零行、version 受影响行数与事务回滚，repository 不向模块外公开。
- [x] 2.4 更新 `docs/database.md`，记录新迁移顺序、六张授权表职责、域键与复合外键、系统角色保护、`iam_runtime` 列级权限和回退边界；对照迁移与数据库测试核验表名、约束名与命令。

## 3. 权限目录与可信 seed

- [x] 3.1 在 `api/src/resource/catalog.rs` 建立静态 `PermissionDefinition` 声明，覆盖本变更全部路由权限、已有平台/租户 IAM 权限及系统角色模板所需权限；增加单元测试断言资源码与权限码全局唯一、格式合法、scope 正确且没有通配符。
- [x] 3.2 实现 `CatalogService::sync`、目录分页/过滤、按 code 查询 active 权限及事务内读取方法；同步必须使用事务 advisory lock、保留已有 ID、更新描述/状态、停用已移除定义并拒绝 scope 漂移；增加真实 PostgreSQL 测试覆盖幂等、隔离并发 seed、停用后不参与授权及 scope 冲突回滚。
- [x] 3.3 在 `api/src/role/` 实现可信系统角色模板和同步，平台域维护 `platform_admin`、每个已存在租户维护 `tenant_admin`，逐条列出权限码而非通配符；增加真实 PostgreSQL 测试验证重复同步幂等、模板移除权限会回收、与已有非系统同名角色冲突时安全失败、普通租户管理员修改/删除系统角色被拒绝。
- [x] 3.4 重构 `crates/cli` 的 `seed`：实际连接数据库并使用显式 `snowflake.worker_id`，同步目录与系统角色，支持仅本地可信的 `--platform-admin-user-id` 引导分配，`serve` 不触发同步且 `seed` 不依赖 JWT 密钥；增加 CLI/真实 PostgreSQL 测试覆盖幂等重跑、非法 worker、非 active 用户拒绝与并发执行，并更新 `seeds/README.md`、`README.md` 与 `docs/configuration.md` 后按文档执行验证。

## 4. 角色、授权与分配管理服务

- [x] 4.1 实现 `RoleService` 的角色创建、分页/过滤、单查、PATCH 与 DELETE，租户作用域只来自可信上下文，平台角色固定平台域；PATCH 校验 `version`、受保护字段与系统角色，DELETE 仅允许无分配非系统角色并同事务清理权限关系；增加真实 PostgreSQL 测试覆盖并发 PATCH/delete、409 冲突、412 版本冲突、跨租户 404、审计失败回滚与幂等行为。
- [x] 4.2 实现角色权限授予与撤销：锁角色、拒绝系统角色、调用 `CatalogService` 校验 active/scope、用唯一约束收敛重复授予、按实际受影响行数决定是否记录成功审计；增加真实 PostgreSQL 测试覆盖租户角色不能授平台权限、disabled/未知权限拒绝、重复 grant/revoke 幂等且不重复审计、审计失败回滚。
- [x] 4.3 实现租户成员与平台用户角色分配/取消：先验证成员属于可信租户且 active 或用户 active，再验证角色域与目标域一致，以唯一约束收敛重复分配并同事务写审计；增加真实 PostgreSQL 并发与隔离测试，覆盖跨租户角色/成员 404、平台角色不产生 `TenantContext`、成员 disabled/removed 时虽保留分配但不产生授权。
- [x] 4.4 为角色创建/更新/删除、权限 grant/revoke、角色 assign/unassign 接入固定审计动作，覆盖成功提交、冲突失败独立持久化、审计失败业务回滚和敏感哨兵不入库；增加真实 PostgreSQL 审计测试并更新 `docs/audit.md`，对照 `audit_events` 实际记录验证白名单字段与 actor/tenant 归属。

## 5. Casbin 授权与强制约束

- [x] 5.1 在 `api/src/permission/` 内嵌 RBAC with Domains 模型并实现 `AuthorizationService`：在 `REPEATABLE READ READ ONLY` 事务中经 `RoleService`/`CatalogService` 公开方法取得快照，为请求局部 `casbin::Enforcer` + 适配器装载 active `g`/`p`，只以 Casbin 结果决定允许；增加单元与真实 PostgreSQL 测试覆盖权限并集、无角色/disabled 角色/disabled 权限/撤销后即时拒绝、跨租户域隔离、无角色继承、无通配符和加载错误失败关闭。
- [x] 5.2 在 `JwtSecurityBackend` 接入 `AuthorizationService` 与 `platform_access`，`authorize` 解析目录权限并校验域/scope；增加安全与 HTTP 测试验证平台角色必须来自 active 平台分配、仅有平台权限的用户调用 `/api/v1/tenant/*` 仍因缺 active 成员被拒绝、tenant 路由不会升级为平台域、普通登录 Token 不获得具名权限，并更新 `docs/http-security.md` 描述实际新链路。
- [x] 5.3 实现 `OwnershipRule` 与 `AuthorizationService::ensure_ownership`，在单资源读取/写入/删除/恢复与批量操作中从可信行检查租户和 owner；新增仅测试使用 `OwnerOnly` fixture，验证同租户非 owner、跨租户、伪造 `tenant_id`/`owner_id`、平台角色越权均拒绝且不可见资源返回 404。
- [x] 5.4 将资源作用域检查落实到现有用户/租户/成员服务与列表/计数/排序 SQL，并扩展 `OwnerOnly` fixture 的搜索、统计、导出和批量事务测试：任何越界批次整体回滚，count/export 仅含授权作用域，代码中不存在先查询全量再内存过滤；更新 `docs/architecture.md` 与授权设计文档中的归属/SQL 契约。

## 6. 授权管理 API 与 OpenAPI

- [x] 6.1 在 `api/src/role` 与 `api/src/resource` 实现租户路由：只读权限目录、角色 CRUD、角色权限列表/grant/revoke、成员角色列表/assign/unassign，DTO 拒绝未知字段与客户端 `tenant_id`，全部使用可信 `TenantContext`、稳定错误码与声明 permission；增加真实 HTTP 测试覆盖 201/200/204、403/404/409/412/422、分页/version/幂等与无副作用拒绝。
- [x] 6.2 实现平台路由：资源与权限目录只读、平台角色 CRUD 与权限 grant/revoke、平台用户角色分配，以及带显式 `tenant_id` 的平台跨租户角色读取/成员角色分配；忽略 `X-Tenant-ID`，先验证路径租户与角色/成员所属域，使用独立的 `platform:` 命名空间权限；增加真实 HTTP 测试覆盖目标租户冲突、跨域拒绝和平台管理员不自动获得租户域授权。
- [x] 6.3 将用户、凭据、租户、平台成员、租户成员路由既有点分权限常量与测试全部替换为新冒号权限码；增加路由权限注册一致性测试，断言每个真实路由的 `x-permission` 都存在目录中且 scope 匹配，并在生产装配上验证至少一个真实端点只有显式角色授权后才通过 Handler，而非继续依赖测试注入后端。
- [x] 6.4 更新 `api/openapi.yaml` 的全部新增 paths、Role/Permission/Resource/Assignment schema、分页/version/错误与 `x-route-policy`/`x-permission`，区分平台、租户和平台显式跨租户端点；同步 `api/tests/openapi.rs` 与 OpenAPI 白名单，执行 `python3 -m openapi_spec_validator api/openapi.yaml` 和对应 Rust 契约测试通过。

## 7. 文档与离线交付物

- [x] 7.1 新增 `docs/authorization.md`，完整说明 Casbin 域模型、强制门禁顺序、平台 vs 租户隔离、目录同步、系统角色、角色/授权生命周期、归属约束、seed bootstrap、错误码与运维边界；逐项对照本变更 specs 检查无冲突，并在 `README.md` 与 `docs/architecture.md` 建立链接。
- [x] 7.2 更新 `docs/users.md`、`docs/credentials.md`、`docs/tenants.md`、`docs/members.md` 与 `README.md` 中的旧权限字符串、默认拒绝描述和新增端点；使用 `rg` 确认除本变更与迁移说明中的“旧码被替换”外不存在残留的点分权限示例，并核对文档命令/路径与实现一致。
- [x] 7.3 在最新迁移的隔离 PostgreSQL 上生成并提交 `.sqlx` 离线元数据，执行 `cargo sqlx prepare --workspace --check` 与 `SQLX_OFFLINE=true cargo build --workspace --locked`；确认新查询均可在无活动数据库下构建，且没有手改生成缓存。

## 8. 全量集成与安全验收

- [x] 8.1 在全新隔离 PostgreSQL 上执行迁移 up/status、连续两次 `seed`、唯一/跨域/版本/系统保护/运行权限检查、再执行 down/up 并重新 seed；确认迁移校验和不变、seed 幂等、系统角色与授权数据可恢复、审计事实不被误删，记录实际迁移版本和命令结果。
- [x] 8.2 执行 `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`、`cargo test --workspace --locked`、`SQLX_OFFLINE=true cargo build --workspace --locked`、`cargo sqlx prepare --workspace --check` 与 OpenAPI 校验；修复本轮引入的问题后全部重新执行通过。
- [x] 8.3 完成一次安全实现审计并记录到 `docs/verification.md`：确认 RBAC 匹配/并集只调用 `casbin-rs`、无自写匹配器/通配符/deny 回退、无点分权限活动常量、无内存全量过滤、平台与租户域测试矩阵齐全、系统角色保护和 runtime 权限有效，并记录测试数据库、迁移、seed 与全量门禁的实际结果。

## Workflow follow-up

- Review the completed proposal, specs, design, and task evidence before starting implementation.
- Archive this change only after implementation and every verification task are complete and recorded.
