# member-role-management Specification

## Purpose

为具备租户成员与角色权限的租户工作空间用户提供成员信息、所属角色查看与编辑、角色分配与取消能力，并在权限不足、成员不可分配、目录为空、请求失败与并发操作时提供明确反馈和恢复路径。

## Requirements

### Requirement: Member info and permission-controlled editor entry

成员页 SHALL 在权限快照包含 `iam:role:read` 或不存在权限快照时，为每个成员提供“编辑”入口并打开“编辑成员”弹窗；权限快照明确缺少该权限时 MUST 隐藏入口且不请求成员角色接口。弹窗 MUST 展示成员信息（用户 ID、成员 ID、状态、创建时间、更新时间）与“所属角色”区域。分配与取消角色 SHALL 额外要求 `iam:role:assign` 权限，快照明确缺少时 MUST 只读展示所属角色；无快照时展示操作并以后端授权结果为准。成员编辑能力 MUST NOT 新增独立路由、导航项或跨租户入口；租户角色定义与权限绑定由独立的 `/tenant-roles` 租户角色管理页面提供，不在“编辑成员”弹窗内实现。

#### Scenario: Open member editor

- **WHEN** 具备 `iam:member:read` 与 `iam:role:read` 的已登录租户用户在 `/members` 点击成员“编辑”入口
- **THEN** 打开“编辑成员”弹窗，展示成员信息区域（用户 ID、成员 ID、状态、创建时间与更新时间）和“所属角色”区域

#### Scenario: Read-only without assign permission

- **WHEN** 当前租户工作空间权限快照包含 `iam:role:read` 但缺少 `iam:role:assign`
- **THEN** 可查看成员信息、所属角色与只读说明，不显示分配选择及取消分配操作

#### Scenario: Hide entry without read permission

- **WHEN** 当前租户工作空间权限快照缺少 `iam:role:read`
- **THEN** 成员行不显示“编辑”入口，页面不请求成员角色或租户角色列表

#### Scenario: Missing snapshot relies on backend authorization

- **GIVEN** 当前租户工作空间没有缓存权限码
- **WHEN** 用户点击“编辑”入口并执行查询或写入
- **THEN** 入口与操作按范围展示，后端返回 403 时显示权限不足而不是伪装为空列表

### Requirement: Member role loading and active role catalog

弹窗 SHALL 通过 `GET /api/v1/tenant/members/{member_id}/roles` 加载成员所属角色，并以每页 100 条遍历 `GET /api/v1/tenant/roles` 加载当前租户全部 active 角色作为可分配目录。角色 MUST 显示名称、编码、系统角色标识与状态；所属角色列表 MUST 按服务端返回顺序展示，作用域只来自当前可信租户工作空间。加载中、空数据与加载失败 MUST 分开展示并可重试，失败 MUST NOT 伪装为空列表。

#### Scenario: Load assigned and assignable roles

- **WHEN** 用户打开编辑成员弹窗且两个接口均成功返回
- **THEN** 所属角色区展示成员当前角色，分配区只提供尚未分配且状态为 active 的租户角色

#### Scenario: Empty and error states

- **WHEN** 所属角色为空、租户没有 active 可分配角色，或任一接口加载失败
- **THEN** 分别显示对应空状态或错误说明与重试入口，不将失败显示为空数据

### Requirement: Assign tenant member roles

仅已启用成员 SHALL 可分配新角色。用户选择可分配角色并确认分配后，页面 MUST 调用 `PUT /api/v1/tenant/members/{member_id}/roles/{role_id}` 且不发送请求体；成功后 MUST 将角色加入所属角色列表、从可选角色中移除并播报结果。所属角色 MUST 从分配选择中排除；停用或已移除成员 MUST 显示不可分配说明且不提供分配控件，但仍可查看与取消已有角色。

#### Scenario: Assign available role

- **WHEN** 用户为已启用成员选择未分配的 active 角色并点击分配
- **THEN** 页面发送对应 PUT 请求，成功后所属角色区出现该角色、分配选择不再包含该角色并显示成功反馈

#### Scenario: Inactive member cannot receive new roles

- **WHEN** 用户打开已停用或已移除成员的编辑成员弹窗
- **THEN** 页面说明该成员当前不可分配新角色且不显示分配选择与分配按钮，已有角色仍可查看与取消

#### Scenario: Duplicate assign is idempotent

- **WHEN** 目标角色已分配或服务端返回成功空数据
- **THEN** 页面按成功处理并刷新所属角色列表，不产生重复角色项或重复成功提示

### Requirement: Unassign tenant member roles

每条所属角色 SHALL 提供“取消分配”操作，并先在角色所在行展示确认与取消操作；取消确认 MUST 不发送请求。确认后 MUST 调用 `DELETE /api/v1/tenant/members/{member_id}/roles/{role_id}`，成功后从所属角色列表移除、刷新列表并播报结果；系统角色 MUST 可正常取消分配。取消失败 MUST 保留确认上下文与中文错误供重试，重复取消遵循后端幂等语义。

#### Scenario: Confirm unassign role

- **WHEN** 用户点击所属角色的“取消分配”并在确认区点击“确认取消分配”
- **THEN** 页面发送对应 DELETE 请求，成功后该角色从所属角色列表移除并显示成功反馈

#### Scenario: Cancel unassign confirmation

- **WHEN** 用户点击“取消分配”后在确认区点击“取消”
- **THEN** 确认区收起，不发送 DELETE 请求，所属角色列表保持不变

#### Scenario: Unassign failure keeps context

- **WHEN** 取消分配请求失败
- **THEN** 保留确认区与中文错误说明，用户可重试且不会误显示成功提示

### Requirement: Recoverable member role operations

成员角色请求 MUST 复用现有 Axios 令牌注入、401 刷新与登录守卫；403、404、422、429、服务端错误、响应格式异常与网络失败 MUST 映射为中文说明并保留可恢复上下文。写入期间 MUST 禁用分配、取消、关闭弹窗与重复提交。关闭弹窗、切换目标或卸载页面 MUST 取消未完成请求，迟到响应 MUST NOT 回写列表或产生通知。写入成功与随后刷新失败 MUST 分开反馈。

#### Scenario: Request failure and retry

- **WHEN** 查询、分配或取消遇到 403、404、422、429、服务端错误或网络失败
- **THEN** 显示对应中文说明、请求 ID（如有）与重试入口，已选择角色或确认上下文不被清空

#### Scenario: Leave while request is pending

- **WHEN** 用户在成员角色请求未完成时关闭弹窗、切换成员或离开页面
- **THEN** 请求被取消，迟到结果不显示成功通知，也不回写弹窗或列表状态

#### Scenario: Refresh failure after successful write

- **WHEN** 分配或取消成功但随后刷新所属角色失败
- **THEN** 保留写入成功反馈并在所属角色区显示刷新失败与重试入口，不把成功写入显示为提交失败

### Requirement: Member role accessibility and theming

编辑成员弹窗 MUST 使用语义化标题与区域、可访问名称、可见焦点与关联状态说明；成员信息 MUST 以定义列表展示；键盘 MUST 可打开弹窗、操作角色选择与确认并以 Escape 关闭，关闭后恢复触发入口焦点。成员状态、角色状态与操作结果 MUST 保留文字，不仅依赖颜色；弹窗 MUST 适配 375 至 1920 CSS px 视口、浅深主题与减少动态效果，窄屏与长角色列表不得导致整页横向溢出。

#### Scenario: Keyboard dialog flow

- **WHEN** 用户聚焦成员行“编辑”入口并通过键盘打开弹窗，再按 Escape 关闭
- **THEN** 弹窗打开后不自动聚焦内部控件并保持在可操作区域，关闭后焦点返回对应“编辑”入口

#### Scenario: Responsive and theme matrix

- **WHEN** 用户在浅色／深色主题、减少动态效果及 375 至 1920 CSS px 视口与横屏尺寸下查看编辑成员弹窗
- **THEN** 弹窗宽度不超出视口、角色区域可滚动、状态与操作可读可用且整页无横向溢出

### Requirement: Operation completion notifications

成员角色分配与取消分配成功后 MUST 通过 Naive UI Message 提示结果，成功结果 MUST NOT 写入编辑成员弹窗内联文字。加载中、空状态、角色加载与写入失败、不可分配说明及取消确认 SHALL 保留在弹窗内以维持上下文；写入成功后所属角色列表刷新失败 SHALL 继续显示对应错误与重试入口。

#### Scenario: Assign and unassign success use Message

- **WHEN** 用户为成员分配角色或取消分配角色成功
- **THEN** 弹窗通过 Naive UI Message 显示对应中文成功提示，并从所属角色与可选角色列表同步移除或加入该角色

#### Scenario: Failures keep context

- **WHEN** 所属角色或可选角色加载失败、分配或取消失败，或等待取消分配确认
- **THEN** 错误或确认信息保留在弹窗内，不显示成功通知
