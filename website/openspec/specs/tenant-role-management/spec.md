# tenant-role-management Specification

## Purpose

为当前租户工作空间中具备 `iam:role:read` 权限的用户提供租户角色管理页面，列出当前租户全部角色，并完成角色创建、资料编辑、权限目录加载、权限绑定与差异同步、启停与删除，在跨租户隔离、系统角色保护、版本冲突、权限失效、权限不足与网络异常时提供明确反馈和恢复路径。

## Requirements

### Requirement: Protected tenant role management entry

应用 SHALL 在租户工作空间提供 `/tenant-roles` 页面与“角色管理”导航项，使用租户作用域、工作台外壳、登录守卫与 `iam:role:read` 路由权限。权限快照明确缺少 `iam:role:read` 时 MUST 隐藏导航并拦截直达；当前空间没有任何可访问页面时 MUST 进入 `/forbidden`。平台 `/roles` MUST 保持平台作用域与 `platform:role:read` 权限，不因租户页面复用组件而改变。

#### Scenario: Open tenant role management

- **WHEN** 已登录租户用户从主导航或直接地址打开 `/tenant-roles`
- **THEN** 显示当前租户的角色管理页面、当前导航与对应标题，数据请求只访问租户角色接口

#### Scenario: Missing tenant role read permission

- **GIVEN** 当前租户工作空间权限快照不包含 `iam:role:read`
- **WHEN** 用户查看导航或直接访问 `/tenant-roles`
- **THEN** 导航不显示租户角色管理入口，直接访问被重定向到首个可访问页面；没有可访问页面时进入 `/forbidden`

#### Scenario: Scope isolation from platform roles

- **WHEN** 租户用户直接访问平台 `/roles`、`/users` 或 `/tenants`
- **THEN** 守卫将页面重定向到租户工作空间首页，不展示平台角色管理内容

### Requirement: Tenant role list and contract validation

页面 MUST 通过 `GET /api/v1/tenant/roles` 查询当前租户全部角色，显示角色名称、编码、描述、字符串 ID、类型、状态与创建时间；SHALL 支持服务端分页、每页数量与状态筛选，固定按创建时间倒序，列表 MUST 包含系统角色与停用角色。切换筛选或每页数量 MUST 回到第一页，旧请求不得覆盖新结果。加载骨架与按钮 loading SHALL 延迟约 200ms 展示并在展示后至少保留约 300ms，刷新或切换筛选时 MUST 保留已展示的旧列表直到新结果返回或请求失败，快速响应 MUST NOT 闪现骨架或空列表状态。响应 MUST 严格校验每个角色的 `tenant_id` 为合法非空 Snowflake 字符串，缺失或非法时不得当作空列表或有效角色展示。空数据与请求失败 MUST 分开展示。

#### Scenario: List all current tenant roles

- **WHEN** 当前租户同时存在系统角色、启用普通角色与停用普通角色
- **THEN** 默认列表展示全部状态的角色，系统角色仅显示受保护说明，普通角色显示编辑、启停与删除入口

#### Scenario: Filter and paginate tenant roles

- **WHEN** 用户切换状态筛选、每页数量或翻页
- **THEN** 页面以对应查询参数请求租户角色列表，并显示服务端返回的当前页、总数与分页状态

#### Scenario: Invalid tenant role response or list failure

- **WHEN** 列表请求失败或响应缺少合法 `tenant_id`、角色字段或分页结构
- **THEN** 页面显示中文错误与重试入口，不将失败或异常响应显示为有效列表

### Requirement: Tenant permission catalog tree

创建与编辑弹窗 MUST 分页遍历 `GET /api/v1/tenant/permissions`（`page_size=100`）加载当前租户全部 active 权限，并只接受 `scope = tenant` 且 `status = active` 的权限项；平台权限、停用权限、非法权限码或损坏分页 MUST 视为响应异常。权限 MUST 以资源树展示，租户资源分组至少包含 `iam:member`、`iam:permission`、`iam:role`，使用“租户成员”“租户权限”“租户角色”中文资源名与租户权限说明。目录加载中、加载失败或为空时 MUST 禁止保存并提供中文状态、空状态与重试入口。

#### Scenario: Load tenant permission tree

- **WHEN** 用户打开创建或编辑租户角色弹窗且租户权限目录加载成功
- **THEN** 弹窗展示租户权限资源分组与叶子权限码，不显示平台权限分组，支持父节点整组级联勾选并显示已选数量

#### Scenario: Reject non-tenant or inactive permissions

- **WHEN** 权限目录响应包含 `scope = platform` 或 `status` 非 `active` 的权限项
- **THEN** 页面显示租户权限服务响应格式异常，不将异常权限加入可绑定目录

#### Scenario: Permission catalog loading or empty

- **WHEN** 权限目录仍在加载、加载失败或结果为空
- **THEN** 弹窗显示对应中文状态，禁用保存，并在失败或为空时提供重新加载入口

### Requirement: Create tenant role and bind permissions

用户 SHALL 通过必填编码、必填名称、可选描述与至少一个租户权限创建默认启用的普通租户角色。编码去除首尾空白并转 ASCII 小写后 MUST 为 3–64 位小写字母、数字、点、下划线或连字符且以字母或数字开头；名称去除首尾空白后 MUST 为 1–128 个 Unicode 字符；描述提供值时去除首尾空白且最多 512 个 Unicode 字符。创建调用 `POST /api/v1/tenant/roles` 时 MUST 只提交规范化后的角色资料，成功后 MUST 一次调用 `POST /api/v1/tenant/roles/{role_id}/permissions` 以 `permission_codes` 批量绑定全部所选权限。提交期间 MUST 防止重复操作；绑定失败时 MUST 保留弹窗、锁定已创建角色资料与权限选择、提示待绑定数量并允许整批重试，且不得重复创建角色。

#### Scenario: Create tenant role with permissions

- **WHEN** 用户提交有效租户角色资料并选择至少一个租户权限，且服务端创建与批量绑定均成功
- **THEN** 弹窗关闭，列表刷新并显示新角色，页面播报已绑定权限数量

#### Scenario: Tenant role binding fails after creation

- **WHEN** 租户角色创建成功但批量权限绑定失败
- **THEN** 弹窗保留并显示待绑定权限数量，角色资料与权限树锁定，重试时只重新提交相同权限列表且不重复创建角色；关闭弹窗时刷新列表并提示权限绑定尚未完成

#### Scenario: Invalid fields or duplicate code

- **WHEN** 字段不合法、未选择权限或服务端返回 `ROLE.CODE_CONFLICT`
- **THEN** 在对应字段或权限区域显示中文错误、聚焦该区域并保留输入，用户可修正后重试

### Requirement: Edit tenant role profile

编辑弹窗 MUST 并行加载最新角色详情、租户权限目录与已绑定权限 `GET /api/v1/tenant/roles/{role_id}/permissions`，并以资源树回填勾选。角色编码 MUST 只读不可提交，名称与描述可修改，描述留空 MUST 提交 `null` 清除；保存 MUST 携带详情读取到的 `version` 调用 `PATCH /api/v1/tenant/roles/{role_id}`。

#### Scenario: Edit tenant role profile and permissions

- **WHEN** 用户修改租户角色名称、描述与权限勾选并保存
- **THEN** 页面先携带版本更新资料，再只批量授予新增权限并只逐个撤销移除权限，成功后关闭弹窗、刷新列表并播报权限已同步

### Requirement: Sync tenant role permission diff

编辑保存 SHALL 先更新角色资料，再按差异同步权限：新增权限以 `permission_codes` 一次批量授予，移除权限按已绑定 `Permission.id` 逐个调用 `DELETE /api/v1/tenant/roles/{role_id}/permissions/{permission_id}` 撤销，允许清空全部权限。权限同步任一步失败时 MUST 保留待同步项、锁定表单与权限树、提示剩余项数并只重试剩余步骤；关闭未完成同步弹窗 MUST 清空待同步状态、刷新列表并提示资料已更新但权限未同步完成。

#### Scenario: Clear all bound permissions

- **WHEN** 用户取消全部权限勾选并保存编辑
- **THEN** 资料更新成功后逐个撤销全部已绑定权限，不发送空的批量授予请求

#### Scenario: Partial permission sync failure

- **WHEN** 租户角色资料更新成功但后续权限授予或撤销部分失败
- **THEN** 弹窗保留并锁定表单与权限树，显示剩余待同步项数；不将权限同步失败误判为资料版本冲突；重试只继续未成功步骤，不重复更新资料或已成功授予及撤销项

#### Scenario: Close editor during incomplete sync

- **WHEN** 用户在权限同步未完成时关闭编辑弹窗
- **THEN** 清空待同步状态、刷新列表并提示租户角色资料已更新但权限同步尚未完成

### Requirement: Confirm tenant role status and deletion

普通租户角色的启用、停用与删除 SHALL 使用独立确认弹窗，展示目标角色、动作与影响，确认后分别以读取到的 `version` 调用 `PATCH /api/v1/tenant/roles/{role_id}`（仅提交 `status` 与 `version`）或 `DELETE /api/v1/tenant/roles/{role_id}?version=`；取消 MUST 不发送请求。系统角色 MUST NOT 提供编辑、启停或删除入口。成功写入 MUST 刷新当前筛选，页码越界时回退有效页；写入期间 MUST 禁止重复操作与关闭。`ROLE.IN_USE` MUST 提示该角色仍被当前租户成员分配并需先解除分配，不得伪装为删除成功。

#### Scenario: Confirm status change or deletion

- **WHEN** 用户确认启用、停用或删除普通租户角色
- **THEN** 页面只向对应租户角色路径发送目标状态或删除请求，携带读取版本并在成功后刷新列表

#### Scenario: System role remains read-only

- **WHEN** 列表或编辑流程遇到 `is_system = true` 的租户角色
- **THEN** 行内不显示编辑、启停或删除按钮，只显示“系统角色受保护”说明，不提供写操作入口

#### Scenario: Role still assigned to tenant members

- **WHEN** 删除确认返回 `ROLE.IN_USE`
- **THEN** 弹窗保留并显示“仍被成员分配，无法删除”的中文说明，列表保持服务端真实状态，用户可解除分配后重试

### Requirement: Recoverable tenant role conflicts and errors

租户角色资料更新、启停与删除遇到 `412 ROLE.VERSION_CONFLICT` 时 MUST NOT 静默覆盖其他管理员修改：启停与删除 SHALL 刷新列表并将确认目标同步为最新状态与版本后允许再次确认重试；编辑资料更新遇冲突 MUST 保留输入并提示关闭后重新打开以加载最新内容。403／`TENANT.ACCESS_DENIED` MUST 显示无权限并提示联系租户管理员，不伪装为空数据；`ROLE.NOT_FOUND` 或 404 MUST 提示角色不存在或已不属于当前租户；`PERMISSION.NOT_ASSIGNABLE` 与 `PERMISSION.NOT_FOUND` 必须提示权限不可分配或已失效；429、400／422、服务端错误、响应格式异常与网络失败 MUST 提供中文恢复指引与请求 ID（如有）。

#### Scenario: Stale version during confirmation

- **WHEN** 用户确认启停或删除租户角色时服务端返回 `ROLE.VERSION_CONFLICT`
- **THEN** 弹窗保留并显示中文提示，列表刷新后确认目标同步为最新状态与版本，用户再次确认可成功

#### Scenario: Stale version during edit

- **WHEN** 用户保存租户角色资料时服务端返回 `ROLE.VERSION_CONFLICT`
- **THEN** 表单保留输入并提示重新打开编辑加载最新详情，列表刷新为最新数据

#### Scenario: Unauthorized or non-assignable permissions

- **WHEN** 租户角色请求返回 403、`TENANT.ACCESS_DENIED`、`PERMISSION.NOT_ASSIGNABLE`、`PERMISSION.NOT_FOUND` 或 429
- **THEN** 页面显示对应中文说明与适用重试方式，保留可恢复上下文且不将失败显示为空列表或成功

### Requirement: Tenant role layout and request lifecycle

租户角色页 SHALL 复用平台角色页与 `design-system/jade-scaffold/MASTER.md` 的铺满双卡片布局、紧凑密度、语义 token、弹窗宽度、权限树滚动与键盘交互，满足 375 至 1920 CSS px 视口、浅深主题与减少动态效果要求，整页不得横向溢出。所有请求 MUST 复用令牌注入、租户作用域与 401 刷新；页面离开或切换筛选 MUST 取消未完成请求，迟到响应不得覆盖新结果。写入成功与随后刷新失败 MUST 分开反馈，403 不得触发刷新重试。

#### Scenario: Responsive and accessible role management

- **WHEN** 用户在桌面、移动端、浅深主题或减少动态效果下使用 `/tenant-roles`
- **THEN** 筛选与列表卡片保持铺满布局，宽表只在具名区域横向滚动，弹窗可从键盘打开并以 Escape 关闭且焦点返回触发入口

#### Scenario: Leave while request is pending

- **WHEN** 用户在列表、目录或权限写入请求未完成时切换页面或筛选
- **THEN** 旧请求被取消，迟到结果不覆盖当前列表或弹窗状态，也不产生成功通知

#### Scenario: Refresh failure after successful write

- **WHEN** 租户角色创建、更新、启停或删除成功但随后列表刷新失败
- **THEN** 保留写入成功反馈并在列表区域显示刷新失败与重试入口，不将已成功的写入显示为提交失败

### Requirement: Operation completion notifications

列表刷新、重试与租户角色写操作完成后 MUST 通过 Naive UI Message 提示结果，成功结果 MUST NOT 写入页面容器、弹窗或表单内联文字。加载中、空状态、字段与表单错误、页面加载失败、权限加载失败及操作确认 SHALL 保留在容器或弹窗内以维持上下文。

#### Scenario: Refresh and mutation success use Message

- **WHEN** 用户刷新或重试租户角色列表，或创建、更新资料与权限、启用、停用或删除租户角色成功
- **THEN** 页面通过 Naive UI Message 显示对应中文成功提示，且不在页面容器或弹窗内追加成功文字

#### Scenario: Failures keep context

- **WHEN** 列表、详情或权限加载失败，提交失败、字段校验未通过或等待启停与删除确认
- **THEN** 错误或确认信息保留在对应容器、表单或弹窗中，不显示成功通知
