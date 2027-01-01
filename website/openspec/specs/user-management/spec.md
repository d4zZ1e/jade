# user-management Specification

## Purpose

为具备平台权限的用户提供可直接访问的用户管理页面，完成真实全局用户数据的分页查询、创建、资料编辑和启停操作，并在权限不足、字段冲突、校验失败、网络异常及并发操作时提供明确反馈和恢复路径。

## Requirements

### Requirement: Protected user management entry

应用 SHALL 提供 `/users` 与“用户管理”导航，沿用登录守卫、工作台外壳、浅深主题和移动布局；根地址与默认登录落点仍为 `/tenants`。未登录访问 MUST 在登录后返回原地址。

#### Scenario: Open users

- **WHEN** 已登录用户从导航或直接地址打开 `/users`
- **THEN** 显示用户管理页面、当前导航与对应标题

### Requirement: Full content user layout

用户管理页 SHALL 沿用租户管理页的铺满双卡片布局：筛选条件与用户列表位于两个独立卡片，列表卡填充剩余高度，小屏及长列表允许自然纵向滚动，整页不得横向溢出。

#### Scenario: Wide content and separate cards

- **WHEN** 用户在宽屏或小屏打开用户管理页
- **THEN** 筛选与列表卡片上下独立排列、宽度与内容区一致，列表卡延伸至内容区底部，宽表仅在具名局部区域横向滚动

### Requirement: Server paginated user list

页面 MUST 查询真实全局用户数据并显示用户名、显示名称、邮箱、字符串 ID、状态及创建时间；支持服务端分页、每页数量及状态筛选，固定按创建时间倒序，不提供排序筛选控件。切换筛选或每页数量 SHALL 回到第一页，旧请求不得覆盖新结果。加载骨架与按钮 loading SHALL 延迟约 200ms 展示并在展示后至少保留约 300ms，刷新或切换筛选时 MUST 保留已展示的旧列表直到新结果返回或请求失败，快速响应 MUST NOT 闪现骨架或空列表状态。

#### Scenario: Filter and paginate

- **WHEN** 用户切换状态或每页数量后翻页
- **THEN** 显示符合当前查询的服务端结果、正确总数与分页状态

#### Scenario: List error or empty

- **WHEN** 列表为空或查询失败
- **THEN** 分别显示空数据状态或错误及重试入口，不能将失败显示为空数据

### Requirement: Create user

用户 SHALL 通过必填用户名、必填邮箱和可选显示名称创建默认启用的全局用户。用户名去除首尾空白并转 ASCII 小写后 MUST 为 3–32 位小写字母、数字、点、下划线或连字符且以字母或数字开头；邮箱规范化后 MUST 符合契约长度与格式；显示名称提供值时去除首尾空白且 MUST 为 1–100 个 Unicode 字符。提交期间 MUST 防止重复操作。

#### Scenario: Successful creation

- **WHEN** 用户提交有效用户名、邮箱和可选显示名称且服务端创建成功
- **THEN** 弹窗关闭，播报成功并重新查询第一页

#### Scenario: Invalid fields or conflicts

- **WHEN** 字段不合法或服务端返回 `USER.USERNAME_CONFLICT` 或 `USER.EMAIL_CONFLICT`
- **THEN** 在对应字段显示中文错误、聚焦该字段并保留输入，用户可修改后重试

### Requirement: Edit user profile

用户 SHALL 编辑邮箱和显示名称，用户名与 ID MUST 不可修改。页面 MUST 读取最新详情后开放编辑；显示名称留空 MUST 提交 `null` 清除，失败时保留输入并提供恢复路径。

#### Scenario: Edit profile

- **WHEN** 用户打开编辑并提交有效邮箱与显示名称
- **THEN** 仅提交邮箱与显示名称（或清空值），成功后刷新当前列表

#### Scenario: Detail unavailable or update failed

- **WHEN** 编辑详情查询失败或资料更新失败
- **THEN** 显示对应错误与重试入口，未加载详情时不得提交，失败输入不被清空

### Requirement: Confirm user status change

启用和停用 SHALL 先显示目标用户与动作确认，确认后只提交 `active` 或 `disabled`。取消 MUST 不发送更新；成功后 MUST 刷新当前筛选，若页码越界则回退至有效页。

#### Scenario: Confirm or cancel status update

- **WHEN** 用户确认或取消启停弹窗
- **THEN** 确认时仅更新目标用户状态并刷新，取消时不改变服务端数据

### Requirement: Recoverable authorized operations

所有用户请求 MUST 复用令牌注入及 401 刷新机制；403 MUST 显示权限不足且不得当作空数据或触发刷新。页面离开后 MUST 取消请求，不出现延迟通知；表单错误关联字段且支持键盘操作。

#### Scenario: Permission denied or request failure

- **WHEN** 查询或提交遇到 403、404、429、400／422 或服务错误
- **THEN** 显示相应中文说明及适用的重试方式，失败提交保留输入

#### Scenario: Leave during request

- **WHEN** 用户在请求未完成时离开页面
- **THEN** 请求被取消，旧结果不覆盖新页面且不产生成功通知

### Requirement: Operation completion notifications

列表刷新、重试与用户写操作完成后 MUST 通过 Naive UI Message 提示结果，成功结果 MUST NOT 写入页面容器、弹窗或表单内联文字。加载中、空状态、字段与表单错误、页面加载失败及操作确认 SHALL 保留在容器或弹窗内以维持上下文。

#### Scenario: Refresh and mutation success use Message

- **WHEN** 用户刷新或重试用户列表，或创建、编辑资料、启用或停用用户成功
- **THEN** 页面通过 Naive UI Message 显示对应中文成功提示，且不在页面容器或弹窗内追加成功文字

#### Scenario: Failures keep context

- **WHEN** 列表加载或提交失败、字段校验未通过或等待启停确认
- **THEN** 错误或确认信息保留在对应容器、表单或弹窗中，不显示成功通知
