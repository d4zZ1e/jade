# role-management Specification

## Purpose

为具备平台权限的用户提供可直接访问的角色管理页面，完成真实平台域角色的分页查询、创建、资料编辑、启停与删除操作，并在系统角色保护、版本冲突、编码冲突、角色仍被分配、字段校验失败、权限不足及网络异常时提供明确反馈和恢复路径。

## Requirements

### Requirement: Protected role management entry

应用 SHALL 提供 `/roles` 与“角色管理”导航，沿用登录守卫、工作台外壳、浅深主题和移动布局；根地址与默认登录落点仍为 `/tenants`。未登录访问 MUST 在登录后返回原地址。

#### Scenario: Open roles

- **WHEN** 已登录用户从导航或直接地址打开 `/roles`
- **THEN** 显示角色管理页面、当前导航与对应标题

### Requirement: Full content role layout

角色管理页 SHALL 沿用租户管理页的铺满双卡片布局：筛选条件与角色列表位于两个独立卡片，列表卡填充剩余高度，小屏及长列表允许自然纵向滚动，整页不得横向溢出。

#### Scenario: Wide content and separate cards

- **WHEN** 用户在宽屏或小屏打开角色管理页
- **THEN** 筛选与列表卡片上下独立排列、宽度与内容区一致，列表卡延伸至内容区底部，宽表仅在具名局部区域横向滚动

### Requirement: Server paginated platform role list

页面 MUST 查询真实平台域角色数据并显示角色名称、角色编码、描述、字符串 ID、类型（系统角色／普通角色）、状态及创建时间；支持服务端分页、每页数量及状态筛选，固定按创建时间倒序，不提供排序或搜索筛选控件。切换筛选或每页数量 SHALL 回到第一页，旧请求不得覆盖新结果。

#### Scenario: Filter and paginate

- **WHEN** 用户切换状态或每页数量后翻页
- **THEN** 显示符合当前查询的服务端结果、正确总数与分页状态

#### Scenario: List error or empty

- **WHEN** 列表为空或查询失败
- **THEN** 分别显示空数据状态或错误及重试入口，不能将失败显示为空数据

### Requirement: Create role

用户 SHALL 通过必填编码、必填名称与可选描述创建默认启用的普通平台角色。编码去除首尾空白并转 ASCII 小写后 MUST 为 3–64 位小写字母、数字、点、下划线或连字符且以字母或数字开头；名称去除首尾空白后 MUST 为 1–128 个 Unicode 字符；描述提供值时去除首尾空白且 MUST 最多 512 个 Unicode 字符。提交期间 MUST 防止重复操作。

#### Scenario: Successful creation

- **WHEN** 用户提交有效编码、名称和可选描述且服务端创建成功
- **THEN** 弹窗关闭，播报成功并重新查询第一页

#### Scenario: Invalid fields or conflicts

- **WHEN** 字段不合法或服务端返回 `ROLE.CODE_CONFLICT`
- **THEN** 在对应字段显示中文错误、聚焦该字段并保留输入，用户可修改后重试

### Requirement: Edit role profile

用户 SHALL 编辑普通角色的名称与描述，角色编码、ID 与系统角色 MUST 不可修改。页面 MUST 读取最新详情后开放编辑；描述留空 MUST 提交 `null` 清除，更新 MUST 提交详情读取到的 `version`，失败时保留输入并提供恢复路径。

#### Scenario: Edit profile

- **WHEN** 用户打开编辑并提交有效名称与描述
- **THEN** 仅提交名称、描述（或清空值）与 `version`，成功后刷新当前列表

#### Scenario: Detail unavailable or update failed

- **WHEN** 编辑详情查询失败或资料更新失败
- **THEN** 显示对应错误与重试入口，未加载详情时不得提交，失败输入不被清空

### Requirement: Confirm role status change

普通角色的启用和停用 SHALL 先显示目标角色与动作确认，确认后只提交 `active` 或 `disabled` 与读取到的 `version`。取消 MUST 不发送更新；成功后 MUST 刷新当前筛选，若页码越界则回退至有效页。系统角色 MUST NOT 提供启停入口。

#### Scenario: Confirm or cancel status update

- **WHEN** 用户确认或取消启停弹窗
- **THEN** 确认时仅更新目标角色状态并刷新，取消时不改变服务端数据

### Requirement: Delete custom role

普通角色 SHALL 通过独立确认弹窗删除，确认前 MUST 说明目标角色、不可恢复及权限授予关系同时移除；确认后 MUST 携带读取到的 `version` 调用删除接口。取消 MUST 不发送请求；成功后 MUST 刷新当前筛选，页码越界时回退有效页。系统角色 MUST NOT 提供删除入口；服务端返回 `ROLE.IN_USE` 或 `ROLE.SYSTEM_PROTECTED` 时 MUST 在弹窗内显示中文说明且不改变列表数据。

#### Scenario: Confirm or cancel deletion

- **WHEN** 用户确认或取消删除弹窗
- **THEN** 确认时仅以目标角色 ID 与当前 `version` 发送删除请求并刷新列表，取消时不发送请求

#### Scenario: Delete rejected by server

- **WHEN** 服务端返回 `ROLE.IN_USE` 或 `ROLE.SYSTEM_PROTECTED`
- **THEN** 弹窗保留并显示对应中文说明，列表刷新后保持服务端真实状态

### Requirement: Recoverable concurrent updates

角色资料更新、启停与删除遇到 `412 ROLE.VERSION_CONFLICT` 时 MUST NOT 静默覆盖其他管理员的修改。启停与删除 SHALL 刷新列表并将确认目标同步为最新记录，再次确认后以新版本重试；编辑 SHALL 保留输入并提示关闭后重新打开以加载最新内容。

#### Scenario: Stale version during confirmation

- **WHEN** 用户确认启停或删除时服务端返回 `ROLE.VERSION_CONFLICT`
- **THEN** 弹窗保留并显示中文提示，确认目标更新为刷新后的最新状态与版本，用户再次确认可成功

#### Scenario: Stale version during edit

- **WHEN** 用户保存角色资料时服务端返回 `ROLE.VERSION_CONFLICT`
- **THEN** 表单保留输入并提示重新打开编辑，列表刷新为最新数据

### Requirement: Recoverable authorized operations

所有角色请求 MUST 复用令牌注入及 401 刷新机制；403 MUST 显示权限不足且不得当作空数据或触发刷新。页面离开后 MUST 取消请求，不出现延迟通知；表单错误关联字段且支持键盘操作。

#### Scenario: Permission denied or request failure

- **WHEN** 查询或提交遇到 403、404、429、400／422 或服务错误
- **THEN** 显示相应中文说明及适用的重试方式，失败提交保留输入

#### Scenario: Leave during request

- **WHEN** 用户在请求未完成时离开页面
- **THEN** 请求被取消，旧结果不覆盖新页面且不产生成功通知
