# Spec Delta

## ADDED Requirements

### Requirement: 平台与租户资源边界分离
平台治理 MUST 限定在平台域资源：全局用户与凭据、租户生命周期、平台角色与平台用户角色分配、资源/权限目录；平台 HTTP 接口 MUST NOT 管理租户内部成员、租户角色或成员角色关系，也不注册 `/api/v1/tenants/{tenant_id}/members...` 或 `/api/v1/platform/tenants/{tenant_id}/...` 路由。租户内部数据 MUST 只通过可信 `TenantContext` 在对应 `tenant:<tenant_id>` 域访问；平台管理员需要访问租户内部时 MUST 与普通用户相同地通过 active 成员门禁并持有租户域角色授权。`OwnershipRule::TenantWide` 与 `OwnerOnly` MUST NOT 接受 Platform 主体，`X-Tenant-ID`、请求体 `tenant_id`、查询参数或平台权限 MUST NOT 扩大或替代租户作用域。

#### Scenario: 平台主体的租户资源请求被拒绝
- **WHEN** Platform 主体尝试通过归属校验访问租户范围的 `TenantWide` 或 `OwnerOnly` 资源，或请求不存在的跨租户管理端点
- **THEN** 归属校验返回拒绝（映射为 404 或 403），跨租户端点返回 404，不查询、不修改任何租户内部数据

#### Scenario: 平台全局查询
- **WHEN** 平台主体执行租户目录、全局用户与凭据、平台角色或目录操作
- **THEN** 使用平台域权限，不伪造 `TenantContext`，也不因此获得任一租户域内的角色授权或成员管理能力

## MODIFIED Requirements

### Requirement: 全操作作用域一致
单资源读取、写入、删除或恢复，以及列表、搜索、统计、计数、聚合、导出和批量操作 MUST 使用同一强制租户与归属谓词。分页 `total`、聚合结果和导出行集 MUST 与可见数据作用域一致；系统 MUST NOT 先查询全量数据再在应用内存中过滤。

#### Scenario: 搜索与分页隔离
- **WHEN** 租户 A 用户按关键词搜索、按任意白名单字段排序、翻页或请求统计与导出，而租户 B 存在匹配记录
- **THEN** 查询从 SQL 起就限定在 A 的可信作用域与归属内，B 的记录不出现在结果、总数、聚合或导出文件中

#### Scenario: 请求不能扩大平台作用域
- **WHEN** 平台主体在查询参数、请求体或 Header 中指定租户标识，或试图通过平台权限访问租户内部成员、角色数据
- **THEN** 不读取或修改任何租户内部数据；平台路由只处理平台域资源（全局用户与凭据、租户生命周期、平台角色与目录），不存在跨租户的租户资源查询入口

## REMOVED Requirements

### Requirement: 平台目标租户显式校验
