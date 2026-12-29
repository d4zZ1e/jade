# authorization-model Specification

## Purpose

定义统一授权决策的允许规则、强制约束与平台/租户域隔离，确保角色权限并集只能增加明确授予的权限，不能突破身份、成员、租户或归属边界。

## Requirements

### Requirement: 域内 RBAC 默认拒绝
系统 MUST 使用 `casbin-rs` 的 RBAC with Domains allow-only 模型，不得自行实现角色匹配、角色继承或权限并集算法。租户域 MUST 为 `tenant:<tenant_id>`，平台域 MUST 为 `platform`；仅 active 角色及其有效权限授权的并集可允许请求，无显式允许即拒绝。

#### Scenario: 权限并集与默认拒绝
- **WHEN** 主体在同一域内拥有多个 active 角色且其中一个角色授予所需权限，或主体没有任何角色、角色已 disabled、授权已撤销、权限未注册
- **THEN** 前者在满足全部强制门禁后允许，后者一律拒绝；角色权限不得产生通配、隐式继承或跨域授权

#### Scenario: 不自行实现匹配算法
- **WHEN** 授权代码需要判断用户、角色、域、资源与动作是否匹配
- **THEN** 决策 MUST 由 `casbin-rs` 求值器完成；代码只负责加载可信策略快照和执行前置门禁，不得复制一套本地 RBAC 匹配逻辑

### Requirement: 强制门禁独立于角色权限
Access Token 有效性、全局用户 active、目标租户 active、唯一 active 成员关系、平台独立资格以及可信资源归属 MUST 作为强制约束执行。任何角色、系统角色或权限并集 MUST NOT 放宽、替代或跳过这些约束。

#### Scenario: 角色权限不能突破主体与租户状态
- **WHEN** 用户拥有所需权限但全局用户已 disabled，或目标租户已 disabled，或成员已 disabled/removed，或资源属于其他租户
- **THEN** 请求在业务 Handler 或副作用前拒绝，角色权限并集不改变结果

#### Scenario: 归属缺失时失败关闭
- **WHEN** 资源类型要求 owner 或租户归属，而可信数据库记录缺失、为 null、关联不一致或无法验证
- **THEN** 授权失败并返回脱敏错误，不接受请求体、查询参数或 Header 提供的归属值作为补偿

### Requirement: 平台与租户授权域隔离
平台管理员身份 MUST NOT 自动产生任何租户域角色、成员资格或管理权限。租户域请求 MUST 仅使用可信 `TenantContext` 对应的域；该租户标识 MUST 来自 Access Token 声明并通过租户与成员门禁。平台域请求 MUST 仅使用平台权限和显式目标，且 MUST NOT 通过普通租户路由绕过成员检查。

#### Scenario: 平台管理员访问租户路由
- **WHEN** 仅有平台角色和平台权限的用户访问 `/api/v1/tenant/*`，但目标租户不存在其 active 成员关系
- **THEN** 因租户成员门禁拒绝，不能以平台身份、令牌租户作用域或平台权限构造 `TenantContext`

#### Scenario: 平台操作显式指向租户
- **WHEN** 平台主体执行作用于某租户资源的操作
- **THEN** 请求 MUST 同时具备独立平台权限和经校验的显式目标 `tenant_id`；目标 MUST NOT 由 Access Token 租户作用域、自由查询参数或请求属性扩大或替换

### Requirement: 授权决定的时效与一致性
授权决定 MUST 基于与当前请求一致的已提交角色、角色状态、权限授权和目录状态；角色 disabled、权限撤销或目录停用 MUST 在后续请求立即生效。实现 MUST NOT 因跨租户共享缓存、过期副本或进程间不一致而保留已撤销权限。

#### Scenario: 撤销后下一个请求拒绝
- **WHEN** 管理员撤销某 active 角色的权限或禁用该角色，随后用户携带仍有效的 Access Token 再次请求
- **THEN** 后续请求按最新已提交状态拒绝，无需等待 Access Token 过期

#### Scenario: 多实例与快照隔离
- **WHEN** 同一用户并发请求不同租户，或写事务与授权读取并发执行
- **THEN** 每个决定只看到同一域的一致策略快照，不串用其他租户的角色或授权，也不观察到部分提交的授权变更

### Requirement: 授权域由令牌作用域确定
租户授权域的标识 MUST 来自 Access Token 声明的租户作用域，MUST NOT 由客户端提供的租户输入决定。令牌携带租户作用域 MUST NOT 授予平台域权限，平台资格 MUST NOT 替代租户域的成员门禁。平台域授权 MUST 仅由 active 平台资格与平台域显式权限决定，MUST NOT 要求或受令牌租户作用域影响。

#### Scenario: 令牌作用域不产生平台授权
- **WHEN** 主体携带租户作用域的令牌访问平台权限路由
- **THEN** 缺少独立平台授权依据时返回 403 `AUTH.PERMISSION_DENIED`，令牌租户作用域不改变该结果

#### Scenario: 平台管理员无租户作用域仍按平台域授权
- **WHEN** 具有 active 平台资格的主体使用不含租户作用域的令牌访问平台权限路由
- **THEN** 按平台域显式权限求值，具备权限时放行，缺少权限时返回 403 `AUTH.PERMISSION_DENIED`

#### Scenario: 客户端租户输入不参与授权域选择
- **WHEN** 主体携带租户 A 作用域的令牌，并在请求中提供租户 B 标识
- **THEN** 授权域仍为租户 A，请求不因该输入被拒绝，也不在租户 B 域求值
