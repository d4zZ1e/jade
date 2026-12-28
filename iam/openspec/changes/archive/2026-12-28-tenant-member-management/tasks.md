# Tasks

## 1. 数据库迁移与约束

- [x] 1.1 新增 `migrations/202612280005_tenant_membership.up.sql` 与 `.down.sql`，创建共享 Schema 的 `tenants`、`tenant_members`、命名 CHECK、`(tenant_id,user_id)` 唯一约束和 `(tenant_id,status,id)` 索引，不创建任何外键；在隔离 PostgreSQL 执行 up/down/up 并用 catalog 查询确认不存在外键、约束名称与 down 顺序正确。
- [x] 1.2 在同一迁移中为 `iam_runtime` 撤销默认 DML 并仅授予两表所需 SELECT/INSERT/列级 UPDATE，确认没有 DELETE、TRUNCATE 或 DDL；在 `crates/database/tests/postgres.rs` 增加真实角色权限与约束测试并执行通过。
- [x] 1.3 更新 `docs/database.md`，记录迁移顺序、无外键设计、应用事务补偿、最小权限和破坏性 down 边界；核对文档中的表名、约束与迁移文件一致，并确认既有迁移校验和未改变。

## 2. 租户模块

- [x] 2.1 在 `api/src/tenant/` 实现 `TenantStatus`、`Tenant`、创建/更新/过滤输入、字段规范化校验和 `TenantError`；增加领域与 DTO 单元测试，覆盖大小写/空白 `code`、非法名称、PATCH 三态、错误映射和响应白名单。
- [x] 2.2 实现模块私有 repository 与 `TenantService` 的创建、查询、分页更新和 `lock_existing`，所有固定 SQL 参数化、排序来自白名单、成功审计同事务、失败后独立审计；增加 `api/tests/tenants.rs` 真实 PostgreSQL 测试并通过，覆盖唯一冲突、审计回滚、稳定分页和跨调用事务锁定。
- [x] 2.3 实现平台租户路由 `GET/POST /api/v1/tenants` 与 `GET/PATCH /api/v1/tenants/{tenant_id}`，声明 `Platform` 策略及 `platform.tenants.read`/`write`，验证 201 Location、200、400/404/409/422、DELETE 405、权限拒绝无副作用；执行对应路由契约测试通过。
- [x] 2.4 新增并核对 `docs/tenants.md`，说明共享 Schema、编码规范化、不可变字段、启停、无硬删除、权限与审计；对照 `api/tests/tenants.rs` 验证文档中的状态码和示例不矛盾。

## 3. 成员模块

- [x] 3.1 在 `api/src/member/` 实现 `MemberStatus`、`Member`、输入/过滤类型和 `MemberError`，把 active/disabled/removed 转换矩阵集中在领域逻辑中；增加单元测试覆盖同状态幂等、removed 禁止普通 PATCH、仅 removed 可 restore 和全部稳定错误码。
- [x] 3.2 实现模块私有成员 repository，所有读取、计数、分页、更新和恢复都以 `tenant_id + member_id` 为条件，写入映射唯一约束且更新检查受影响行数；用真实 PostgreSQL 测试验证重复 `(tenant_id,user_id)`、跨租户零行、状态 CHECK 与稳定分页排序。
- [x] 3.3 实现 `MemberService` 的平台与租户两套入口，共享状态机、事务和审计；新增成员前在同一事务调用 `TenantService::lock_existing` 与 `UserService::lock_existing` 验证引用，状态更新/restore 先锁成员行。增加 `api/tests/members.rs` 覆盖无外键引用校验、用户缺失、审计失败回滚、同状态无写入、并发创建与并发状态转换并通过。
- [x] 3.4 实现平台成员路由 `/api/v1/tenants/{tenant_id}/members` 及成员子资源和 restore，声明 `Platform` 策略及 `platform.members.read`/`write`；验证 201 Location、200、404/409/422、DELETE 405、权限与目标租户隔离，并执行真实路由测试通过。
- [x] 3.5 实现租户内路由 `/api/v1/tenant/members` 及成员子资源和 restore，声明 `Tenant` 策略及 `tenant.members.read`/`write`；Handler 只从已验证 `TenantContext` 取租户 ID，测试未知 `tenant_id` 输入、缺失上下文、跨租户 ID、只读权限与无副作用并通过。
- [x] 3.6 新增并核对 `docs/members.md`，说明无外键关系、三种状态流转表、唯一约束、显式 restore 与成员 ID 复用、平台/租户入口和错误语义；将文档场景与成员服务及 HTTP 测试逐项对照。

## 4. 可信上下文与生产成员解析

- [x] 4.1 在 `MemberService` 实现 `resolve_active(user_id, tenant_id)`，依次确认 active 全局用户、active 租户和唯一 active 成员并返回成员 ID；增加真实 PostgreSQL 测试覆盖不存在、disabled/removed 成员、disabled 租户、disabled 用户和跨租户拒绝，确认失败不泄露具体原因。
- [x] 4.2 调整 `JwtSecurityBackend` 持有 `MemberService`，把生产 `SecurityBackend::membership` 从固定 `TenantDenied` 接入真实解析；保留 `authorize` 的默认拒绝语义，并通过会记录调用顺序的测试确认认证失败不触发成员查询、成功成员解析发生在主体限流/授权前。
- [x] 4.3 更新 `Services`、`AppState` 和 `api/src/router.rs` 的装配，保证生产路由使用真实成员解析而测试仍可注入安全后端；执行认证、用户、凭据及新增租户路由回归测试，确认登录 Token 不自动获得平台或具名权限。
- [x] 4.4 更新 `docs/http-security.md` 与 `docs/audit.md`，记录 `X-Tenant-ID` 选择语义、active 用户/租户/成员检查、在途请求与无状态 Token 撤销边界，以及租户/平台审计 actor 和 payload 白名单；对照安全测试结果核验。

## 5. OpenAPI 与客户端契约

- [x] 5.1 更新 `api/openapi.yaml`，加入全部租户、平台成员和租户内成员 paths、请求/响应 schema、状态枚举、分页、Problem 错误、201 Location、`x-route-policy` 与权限；确认租户入口 DTO 不含可写 `tenant_id`，restore 无请求体，DELETE 不在契约中。
- [x] 5.2 更新 `api/tests/openapi.rs` 与路由清单测试，使文档路径、方法、策略、权限、schema 白名单和 `api/tests/http_api.rs` 风格的实际路由完全一致；运行 OpenAPI 单元测试与 `python3 -m openapi_spec_validator api/openapi.yaml` 通过。
- [x] 5.3 更新 `README.md`、`docs/architecture.md` 与相关模块链接，记录 `tenant`/`member` 垂直模块、公开服务边界、无外键理由、平台/租户双入口和生产默认拒绝状态；核对文档中的路径、权限和迁移编号与实际文件一致。

## 6. 全量门禁与验收

- [x] 6.1 执行 `cargo fmt --all --check` 与 `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`，修复全部新增格式与 lint 问题后重新执行通过。
- [x] 6.2 在最新迁移的隔离 PostgreSQL 上生成并提交 SQLx 离线元数据，执行 `cargo sqlx prepare --workspace --check` 与 `SQLX_OFFLINE=true cargo build --workspace --locked`；确认离线构建不依赖活动数据库。
- [x] 6.3 执行全量 `cargo test --workspace --locked`，覆盖真实 PostgreSQL、HTTP、认证、审计、OpenAPI 与新增租户/成员测试；确认迁移 up/status/down/up 测试、运行权限测试和跨租户矩阵全部通过。
- [x] 6.4 检查 Cargo 依赖图与模块可见性，确认未新增依赖、`api` 之外没有 IAM 规则、repository 未跨模块公开、`tenant_members` 无外键且运行角色无 DELETE/DDL；更新 `docs/verification.md` 记录本轮实际命令、迁移版本和结果。

## Workflow follow-up

- Review the completed proposal, specs, design, and task evidence before starting implementation.
- Archive this change only after implementation and all verification tasks are complete.
