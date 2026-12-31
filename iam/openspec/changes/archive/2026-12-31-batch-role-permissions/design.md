# Design

## Context

角色权限授予已有单权限版本 `grant_permission_for_platform` 与 `grant_permission_for_tenant`，路由为 `POST /api/v1/platform/roles/{role_id}/permissions` 与 `POST /api/v1/tenant/roles/{role_id}/permissions`。权限目录与角色已绑定权限查询已经存在，角色资料接口保持不变。前端在创建角色后及编辑角色时均需要一次提交多个权限。

## Goals / Non-Goals

**Goals:** 接受 `permission_codes` 列表并在单个事务内整批校验、写入与审计；对重复权限码按首次出现顺序去重；空列表、缺失、disabled、跨作用域权限或任一写入／审计失败时整批回滚；重复请求保持幂等。

**Non-Goals:** 不改变权限目录模型与作用域规则；不新增权限通配符；不修改撤销与角色资料接口；不引入批量替换权限关系的额外接口。

## Decisions

- `role/dto.rs` 的 `GrantPermissionRequest` 仅包含 `permission_codes: Vec<String>` 并使用 `deny_unknown_fields`，拒绝旧的单权限字段与未知字段。
- `role/handler.rs` 的两个授予处理函数统一调用批量服务方法，并通过 `permission_list_response` 返回 `PermissionArraySuccess`；`role/router.rs` 与 `api/openapi.yaml` 同步请求体、响应 Schema 与错误说明。
- `application/role.rs` 保留单权限兼容方法，内部委托批量方法并取回单元素结果；新增 `grant_permissions_for_platform`、`grant_permissions_for_tenant` 与共享的 `grant_permissions_scoped`。批量方法按首次出现顺序去重，空列表返回带 `permission_codes` 字段的 `ROLE.VALIDATION_FAILED`。
- 批量授予在一个数据库事务中执行：锁定角色并校验非系统角色，调用 `resource::tx::find_active_permissions_by_codes` 一次查询全部 active 权限，再按请求顺序逐项校验存在性与作用域匹配；随后逐项写入 `role_permissions` 关系，仅对 `insert_role_permission` 返回新增的关系写入成功审计。任一步失败即回滚事务，事务外记录失败审计。
- `resource/repository.rs` 新增 `find_active_permissions_by_codes`，使用 `code = ANY(...)` 批量读取 active 权限；`resource/tx.rs` 提供事务内包装。查询结果在内存中按权限码建映射，保持请求顺序输出权限数组。
- 版本无关的批量授予不改变角色 `version`；幂等由关系唯一约束与插入返回值判断，重复权限码及重复请求不会产生额外关系或成功审计。

## Risks / Trade-offs

- [请求列表中包含非法权限时整批失败] → 事务内先完成全部权限校验再写关系，任一失败回滚，响应不泄露未授权权限细节。
- [单事务内批量写入与逐条审计可能增加事务时长] → 权限与关系写入均为轻量操作，事务保持单一连接，失败审计在回滚后独立记录。
- [兼容方法返回值依赖去重结果] → 单权限方法只传入一个权限码，去重后必然长度为 1；空结果仅可能来自内部异常并映射为 `RoleError::Internal`。
- [重复请求的审计语义] → 仅当插入实际新增关系时写成功审计，重复请求保持幂等且不重复写成功审计。

## Migration Plan

不涉及数据库迁移、环境变量或部署配置变更。调用方将请求体从单权限字段切换为 `permission_codes` 数组；OpenAPI 与授权文档随代码同步发布。回退时恢复单权限 DTO 与路由响应语义，主规格与实现一并回退。
