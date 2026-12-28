# 工程边界

根目录为 edition 2024 virtual Workspace，统一依赖和 lint，仅 crates/cli 生成 api-server。api 是唯一 IAM 业务 library，api/src 下的业务模块默认私有，不建立独立 Cargo.toml。

依赖方向：cli → api/config/database/observability/http/core；api → http/core/database；http → core；database 无运行时项目依赖，测试使用 core。config 和 observability 按需依赖 core，core 不依赖其他项目 crate。Cargo.toml 中仅启用当前功能实际使用的依赖。

模块内部遵循 router/handler → service → domain；repository 实现领域仓储接口，domain 不引用 Axum 或 SQLx。业务 DTO、错误、权限声明、资源注册及审计事件由 api 对应模块维护。禁止公开 repository 或跨模块直接操作数据表。

跨模块事务由应用服务协调，同一事务中的所有 repository 和成功审计复用同一连接。错误回滚，更新检查受影响行数，不在事务内调用长时间外部网络。

AppState 由 api 定义，cli 装配；请求主体与租户只在请求 Extensions 中，共享状态不存放请求身份。PgPool 可克隆，不用 Mutex 串行化。

业务测试位于 api/src 对应模块及 api/tests；基础设施测试位于各自 crate。数据库集成测试必须连接真实隔离 PostgreSQL，测试 fixture 不进入生产迁移。缺测试数据库不得伪报通过。

原根 src/ 含用户未提交占位改动，暂保留原文件且不作为 Workspace 成员；原 main 占位内容已迁入 crates/cli/src/main.rs。用户与凭据管理服务已按本文件边界实现；其他业务模块仍为占位，生产鉴权继续默认拒绝。

已知 SQLSTATE/约束名称到错误类别的规则由拥有该表的 api repository 提供；database 只提供通用 map_known_constraints 机制，未知约束默认内部错误，不内置 IAM 表名或权限规则。

## 用户与凭据模块

两个模块按默认扁平文件组织，不创建空的 `domain/`、`app/`、`infrastructure/`、`http/` 目录：当前每个文件职责单一、规模仍小，直接使用 `domain.rs`、`service.rs`、`repository.rs`、`dto.rs`、`handler.rs`、`router.rs`、`error.rs`、`mod.rs` 更易导航；若后续按子域增长，再在模块内拆分为对应目录而不改变模块对外接口。

- `api/src/user/`：全局用户模型、规范化与校验在 `domain.rs`；`service.rs` 暴露公开的 `UserService`（create/list/get/update/lock_existing）；`repository.rs` 为模块私有，不导出 SQL Row 或 SQLx 类型。
- `api/src/credential/`：凭据类型、密码字节长度与验证器记录在 `domain.rs`；`service.rs` 暴露 `CredentialService`（get_password_metadata、set_password、revoke_password 及仅内部使用的 verify_password）；`repository.rs` 私有。
- 跨模块协作只经公开服务接口：凭据设置在同一 `PgConnection`/事务上调用 `UserService::lock_existing` 锁住用户行，随后调用本模块 repository 与 `AuditService::record_success`，不直接访问 `users` 表。
- 可信身份与租户上下文由 api 控制：`AuditActor` 只能从未经客户端伪造的已验证 `RequestContext` 构造；`crates/http` 提供通用提取器、策略路由与中间件机制，不依赖 api，也不包含用户或凭据业务；`crates/core` 只提供 `SnowflakeId`、`RequestId`（UUID v7）等通用类型。实体主键仍为 Snowflake BIGINT，`request_id` 独立采用 UUID v7 字符串。
- `build_router_with_security<B: SecurityBackend>` 供启动装配与测试注入安全后端；生产 `build_router` 固定使用 `DenyAll`，新端点默认不可公网访问。
