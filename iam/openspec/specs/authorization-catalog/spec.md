# authorization-catalog Specification

## Purpose

定义稳定的资源类型与权限目录，使后端权限语义由可信代码和 seed 维护，并阻止租户管理员或展示配置任意创建安全权限。

## Requirements

### Requirement: Resource 表示资源类型
Resource MUST 表示资源类型而非每条业务记录，并包含全局唯一 `code`、`name`、`scope`、`status` 与 `description`。`code` MUST 使用稳定的 `<namespace>:<resource>` 格式，`scope` 仅允许 `platform` 或 `tenant`，`status` 仅允许 `active` 或 `disabled`。

#### Scenario: 资源目录与业务记录分离
- **WHEN** 系统已有 `iam:role` 资源类型并创建多条角色业务记录
- **THEN** 资源目录仍只有一条 `iam:role` 定义，不要求把每条角色记录同步为 Resource

#### Scenario: 非法资源定义
- **WHEN** 定义缺少命名空间、格式非法、scope 未知、状态未知或与已有 code 冲突的资源
- **THEN** 同步或写入被拒绝，目录保持原定义且不产生可授予权限

### Requirement: Permission 为 Resource 与 Action 的组合
Permission MUST 由已注册 Resource 与一个 `action` 组成，`code` MUST 严格为 `<namespace>:<resource>:<action>` 且全局唯一、不可变、不可复用为不同语义。权限编码 MUST NOT 使用 URL、菜单 ID、按钮 ID 或展示文案；资源级通配符不得注册。

#### Scenario: 稳定编码与唯一性
- **WHEN** 资源 `iam:role` 注册 `read`、`create`、`assign` 动作
- **THEN** 权限码分别为 `iam:role:read`、`iam:role:create`、`iam:role:assign`，重复 code 或同一 Resource 与 action 的重复组合被拒绝

#### Scenario: 禁止 URL 或展示标识替代权限码
- **WHEN** 候选权限使用 `/api/v1/roles`、菜单 ID、按钮 ID、`*` 或与 Resource 不匹配的前缀
- **THEN** 目录校验失败，该候选权限不得被持久化或授予

### Requirement: 可信目录同步
资源与权限目录 MUST 由版本化代码声明、版本化 SQL 数据迁移或可信 seed 流程维护，运行期租户管理员和普通业务请求 MUST NOT 创建、改名、改 scope 或删除安全权限。seed 同步 MUST 幂等、按稳定 code 更新描述与状态，并将代码中移除的定义停用而非复用 code。首次可信 SQL 数据源 MUST 包含与发布版本代码一致的 9 个资源/27 个权限，保留兼容既有定义的 ID，语义冲突或已停用定义 MUST 拒绝而非覆盖；已发布 SQL MUST NOT 随未来目录修改而重写。当后续代码下线某资源或权限时，seed 同步 MUST 将旧定义标记为 `disabled` 并从系统角色模板撤回对应授权，使运行期 active 目录与当前代码声明一致，同时保留旧定义的 ID 与历史审计。

#### Scenario: 幂等同步与停用
- **WHEN** 可信同步连续执行两次相同目录，随后目录移除某个权限并重新同步
- **THEN** 相同定义保持原 ID 与 code 且不重复；移除的权限变为 disabled，不再产生允许决定，历史和审计仍保留原标识

#### Scenario: scope 漂移拒绝
- **WHEN** 已注册资源或权限在新代码声明中改变 scope、资源前缀或动作语义
- **THEN** 同步失败并要求显式版本迁移，不静默改写既有授权

#### Scenario: SQL 初始化目录经 seed 收敛到当前代码
- **WHEN** 对未初始化的新数据库应用首次 SQL 数据迁移，再执行可信 seed 同步并检查当前 active 目录与系统角色模板
- **THEN** 初始数据已包含当前 9 个资源/27 个权限；seed 后 active 资源 code/scope、权限 code/resource/action 与当前代码声明一致，无额外重复、停用定义或成功审计，重复 seed 保持幂等

#### Scenario: 已发布快照保持不可变
- **WHEN** 后续版本增删资源、权限或模板授权
- **THEN** 不改写已发布初始化 SQL；变更经新的版本化迁移或显式 seed 同步交付，旧定义被停用且模板授权被回收，历史数据源继续按其发布版本验证

### Requirement: 租户可分配权限范围
租户管理员 MUST 只能查看并分配已注册、active 且 `scope = tenant` 的权限给本租户角色。平台权限、disabled 权限、未注册权限、资源状态非 active 的权限以及其他域的权限 MUST 一律拒绝；平台角色同理只能使用 `scope = platform` 的定义。

#### Scenario: 尝试赋予平台权限
- **WHEN** 租户主体调用角色授权接口尝试把 `platform:tenant:update` 加入本租户角色
- **THEN** 返回稳定 422 或 403 拒绝，角色授权保持不变，平台域和租户域均不产生允许规则

#### Scenario: 已停用权限不可新授予
- **WHEN** 权限目录将某权限标记为 disabled 后，管理员尝试重新授予该权限
- **THEN** 请求被拒绝；既有授权即使仍存在也不参与允许决定

### Requirement: 展示层资源不替代后端鉴权
菜单、按钮、页面路由和其他展示层配置 MAY 映射已注册权限码用于展示，但 MUST NOT 被后端授权当作权限来源、权限编码或免鉴权依据。每个后端端点 MUST 独立声明所需权限，隐藏或缺失 UI 元素不改变服务端拒绝行为。

#### Scenario: 直接调用未展示的端点
- **WHEN** 用户界面隐藏了某按钮，或菜单把一个按钮映射到错误权限码，但客户端直接调用对应 API
- **THEN** 后端仍按路由独立声明和 Casbin 规则拒绝无权请求，不信任展示层映射、URL 或菜单 ID
