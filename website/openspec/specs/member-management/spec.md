# member-management Specification

## Purpose

为具备租户成员读取权限的租户工作空间用户提供可直接访问的成员管理页面，完成当前租户成员的列表查询、添加、启用、停用、移除和恢复，并在权限不足、字段冲突、状态冲突、网络异常及并发操作时提供明确反馈和恢复路径。

## Requirements

### Requirement: Protected tenant member entry

应用 SHALL 提供 `/members` 与“成员管理”导航，仅在租户工作空间显示，沿用登录守卫、工作台外壳、浅深主题和移动布局。页面 MUST 声明 `iam:member:read` 权限；不存在权限快照时按租户范围展示，存在权限快照但缺少该权限时 MUST 隐藏入口并将直达请求重定向到当前租户首个可访问页面，没有可访问页面时 MUST 进入 `/forbidden`。未登录访问 MUST 在登录后返回原地址。平台工作空间 MUST NOT 展示或访问该页面。

#### Scenario: Open members in tenant workspace

- **WHEN** 持有 `iam:member:read` 的已登录用户从导航或直接地址打开 `/members`
- **THEN** 显示成员管理页面、当前导航与“成员管理 · Jade Scaffold”标题

#### Scenario: Permission snapshot denies direct access

- **WHEN** 当前租户工作空间权限码集合为空或缺少 `iam:member:read`，已登录用户直接访问 `/members`
- **THEN** 守卫重定向到首个可访问页面或 `/forbidden`，主导航只显示当前权限可访问的入口

#### Scenario: Platform scope rejects tenant member route

- **WHEN** 当前为平台工作空间的已登录用户直接访问 `/members`
- **THEN** 守卫回到平台工作空间首页，不显示租户成员页面

### Requirement: Full content member layout

成员管理页 SHALL 沿用工作台信息管理页的铺满双卡片布局：筛选条件与成员列表位于两个独立卡片，列表卡填充剩余高度。小屏及长列表允许纵向滚动，整页 MUST NOT 横向溢出；宽表 MUST 在具名且可聚焦的局部区域横向滚动。

#### Scenario: Wide and small viewports

- **WHEN** 用户在桌面、平板或移动视口打开成员管理页
- **THEN** 筛选卡与列表卡上下独立排列并铺满内容区，表格仅在自身区域内横向滚动，主要操作可访问且整页无横向溢出

### Requirement: Server paginated tenant member list

页面 MUST 查询当前租户的真实成员数据并显示用户 ID、成员 ID、状态、创建时间与更新时间；支持服务端分页、每页数量及全部／已启用／已停用／已移除状态筛选，固定按创建时间倒序，不提供排序控件。切换状态或每页数量 SHALL 回到第一页，旧请求不得覆盖新结果，页码越界 MUST 回退到有效页。加载骨架与按钮 loading SHALL 延迟约 200ms 展示并在展示后至少保留约 300ms，刷新或切换筛选时 MUST 保留已展示的旧列表直到新结果返回或请求失败，快速响应 MUST NOT 闪现骨架或空列表状态。列表 MUST NOT 由客户端提交 `tenant_id`，作用域只来自当前可信租户工作空间。

#### Scenario: Filter and paginate

- **WHEN** 用户切换状态或每页数量并翻页
- **THEN** 请求携带对应查询参数与默认创建时间倒序，页面显示符合筛选的服务端结果、正确总数与分页状态

#### Scenario: List error or empty

- **WHEN** 列表为空或查询失败
- **THEN** 分别显示对应空数据状态、当前筛选空状态或错误及重试入口，不能将失败显示为空数据

#### Scenario: Stale list response

- **WHEN** 用户快速切换筛选或翻页，较早请求晚于新请求返回
- **THEN** 较早请求被取消或忽略，不覆盖最新列表、总数或加载状态

### Requirement: Add tenant member

用户 SHALL 通过必填的用户 ID 添加成员。用户 ID 去除首尾空白后 MUST 为不超过 `9223372036854775807` 的正整数 Snowflake 字符串；创建请求 MUST 只提交 `user_id`，新成员默认为启用状态。提交期间 MUST 防止重复操作。服务端重复成员与用户不存在错误 MUST 关联到用户 ID 字段、聚焦该字段并保留输入。

#### Scenario: Successful add

- **WHEN** 用户输入合法用户 ID 且服务端创建成功
- **THEN** 弹窗关闭，播报成员已添加并重新查询第一页，新成员以启用状态显示

#### Scenario: Invalid user ID

- **WHEN** 用户提交空值、零、前导零、非法字符、超过 19 位或超过最大 Snowflake 值的用户 ID
- **THEN** 页面在用户 ID 字段显示中文校验错误并聚焦该字段，不发送创建请求

#### Scenario: Duplicate member or unknown user

- **WHEN** 服务端返回 `MEMBER.ALREADY_EXISTS` 或 `MEMBER.USER_NOT_FOUND`
- **THEN** 在用户 ID 字段显示相应中文错误并保留输入，修改后可重新提交

### Requirement: Member status transitions and explicit restore

页面 MUST 仅展示与当前状态匹配的状态操作：已启用成员可“停用”或“移除”，已停用成员可“启用”或“移除”，已移除成员只可“恢复”。启用、停用与移除 MUST 先显示目标成员和动作影响确认，确认后分别提交 `active`、`disabled`、`removed`；恢复 MUST 调用显式恢复接口并回到启用状态，沿用原成员 ID 与创建时间。取消 MUST 不发送请求；页面 MUST NOT 提供成员硬删除入口。操作成功后 SHALL 刷新当前筛选，若页码越界则回退至有效页。成员行“编辑”入口、成员信息与所属角色编辑由 `member-role-management` 能力管理，不属于成员状态操作；停用或已移除成员仍可查看与取消既有角色。

#### Scenario: Disable and enable

- **WHEN** 用户在确认弹窗确认停用或启用成员
- **THEN** 仅提交目标状态，成功后刷新列表并显示新的状态与对应操作

#### Scenario: Remove and restore

- **WHEN** 用户确认移除已启用或已停用成员，随后在已移除筛选中确认恢复
- **THEN** 移除只提交 `removed` 状态，恢复调用恢复接口且不创建新成员记录

#### Scenario: Cancel or conflicting transition

- **WHEN** 用户取消确认，或服务端因当前状态不允许而返回 `MEMBER.INVALID_TRANSITION`
- **THEN** 取消不改变服务端数据；冲突时保留弹窗、显示中文说明，刷新后可重新确认

### Requirement: Recoverable authorized member operations

所有成员请求 MUST 复用现有 Axios 令牌注入、401 刷新与登录守卫；403 MUST 显示权限不足且不得作为空列表或触发刷新。页面离开 MUST 取消未完成请求，不出现延迟通知、弹窗状态变化或列表回写。写入期间 MUST 禁用重复提交与关闭当前操作。添加、状态操作和列表加载失败 MUST 保留可恢复上下文；写入成功与随后刷新失败 MUST 分开反馈。

#### Scenario: Permission denied or request failure

- **WHEN** 查询、创建或状态操作遇到 403、404、409、429、400／422、服务端错误或网络失败
- **THEN** 显示对应中文说明、请求 ID（如有）和适用的重试方式，已输入或已确认上下文不被清空

#### Scenario: Leave during request

- **WHEN** 用户在请求未完成时离开成员页面
- **THEN** 请求被取消，迟到结果不显示成功通知，也不在离开后刷新列表

### Requirement: Member interaction accessibility and theming

成员页面 MUST 保持可见焦点、键盘操作、关联字段错误、语义表格区域与可访问名称；添加与确认弹窗 MUST 支持键盘关闭并恢复触发焦点；状态与动作反馈 MUST 保留文字而不仅依赖颜色；浅色、深色以及减少动态效果设置下 MUST 保持可读、可操作且布局稳定。

#### Scenario: Keyboard dialog flow

- **WHEN** 用户聚焦“添加成员”并通过键盘打开弹窗、按 Escape 关闭
- **THEN** 打开后不自动聚焦用户 ID 输入，关闭后焦点返回“添加成员”按钮

#### Scenario: Responsive and theme matrix

- **WHEN** 用户在浅色／深色主题、减少动态效果和 375 至 1920 CSS px 视口及横屏尺寸下使用成员页
- **THEN** 双卡片布局、状态标签、表格操作与弹窗保持可读可用，整页无横向溢出

### Requirement: Operation completion notifications

列表刷新、重试与成员写操作完成后 MUST 通过 Naive UI Message 提示结果，成功结果 MUST NOT 写入页面容器、弹窗或表单内联文字。加载中、空状态、字段与表单错误、页面加载失败及操作确认 SHALL 保留在容器或弹窗内以维持上下文。

#### Scenario: Refresh and mutation success use Message

- **WHEN** 用户刷新或重试成员列表，或添加、启用、停用、移除或恢复成员成功
- **THEN** 页面通过 Naive UI Message 显示对应中文成功提示，且不在页面容器或确认弹窗内追加成功文字

#### Scenario: Failures keep context

- **WHEN** 列表加载或提交失败、字段校验未通过或等待成员状态确认
- **THEN** 错误或确认信息保留在对应容器、表单或弹窗中，不显示成功通知
