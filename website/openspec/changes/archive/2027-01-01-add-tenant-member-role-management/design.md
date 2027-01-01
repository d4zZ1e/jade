# Design

## Context

租户成员角色管理复用 IAM 已有的租户域接口，契约见 `../iam/api/openapi.yaml` 的 `/api/v1/tenant/members/{member_id}/roles`、`/api/v1/tenant/members/{member_id}/roles/{role_id}` 与 `/api/v1/tenant/roles`。列出成员角色要求 `iam:role:read`，分配与取消要求 `iam:role:assign`；租户作用域与 active 成员门禁由后端根据 Access Token 的可信租户上下文判定。成员页 `/members` 继续以 `iam:member:read` 为路由权限，不新增页面路由或主导航项。

页面沿用 `design-system/jade-scaffold/MASTER.md` 的语义 token、工作台信息密度、弹窗、交互与可访问性规则，以及 `design-system/jade-scaffold/pages/members.md` 的双卡片成员页布局；成员角色弹窗作为成员行操作入口的覆盖补充记录在 `pages/members.md`。

## Goals / Non-Goals

**Goals:** 在成员页内为已授权用户提供完整的成员角色查看、分配与取消流程；在权限不足、成员不可分配、角色目录为空、网络异常、重复提交与并发切换时保持行为可预期且可恢复。

**Non-Goals:** 不实现租户角色定义的创建、编辑、删除或角色权限绑定，不实现平台用户角色分配，不修改 IAM 后端或登录响应，不新增独立成员角色页面、路由或导航项，不展示全局用户名或邮箱。

## Decisions

- API 放在 `src/api/member-roles.ts`：`listMemberRoles` 调用 `GET /api/v1/tenant/members/{member_id}/roles`；`listAssignableTenantRoles` 以 `page_size=100`、`sort=code`、`status=active` 遍历 `/api/v1/tenant/roles` 全部分页并去重；`assignMemberRole` 使用 `PUT` 且不发送请求体；`unassignMemberRole` 使用 `DELETE`。所有响应严格校验字符串 Snowflake ID、角色字段与分页结构，空成功响应必须 `data === null`。复用 `src/api/roles.ts` 的 `isRole` 角色响应校验，并按 `isMemberId`／`isRoleId` 校验路径 ID，避免把非法 ID 拼入请求。
- 复用 `/api/v1/tenant/roles` 的租户角色目录仅请求 active 角色，作为可分配集合；已分配角色单独来自成员角色接口，因此历史上已停用或系统角色仍可在已分配列表中显示并取消分配。分配成功后从目录中排除已分配角色；停用或已移除成员保留查看与取消能力，但分配区域显示不可分配说明且不显示分配控件。
- 入口与只读状态由 `useAuthStore().permissions` 的当前工作空间权限快照控制：`canReadRoles = permissions === null || permissions.has('iam:role:read')`，`canAssignRoles = permissions === null || permissions.has('iam:role:assign')`。快照明确缺少 `iam:role:read` 时不显示成员行“角色”入口；缺少 `iam:role:assign` 时弹窗只读展示并提示所需权限；没有快照时展示入口与操作，由后端返回 403 时显示权限不足，前端不通过账号或角色名称推断权限。
- 请求生命周期集中在 `src/composables/useMemberRoles.ts`：弹窗打开时并行加载已分配角色与 active 租户角色目录，两个加载各自维护 loading／error 与重试，一个失败不伪装为空列表。列表、写入与目录请求使用独立 `AbortController`，通过控制器身份、目标成员 ID 与 disposed 检查阻止旧结果回写；关闭弹窗、切换目标或卸载页面时取消全部未完成请求。写入共用互斥状态 `saving`，提交期间禁用分配、取消、关闭弹窗和重复操作。
- 分配成功后先将返回目录中的角色乐观加入已分配列表并清空选择，再重新拉取成员角色以对齐服务端顺序；取消失败保留确认上下文，取消成功先移除该角色再刷新。写入成功与随后刷新失败分开反馈：成功提示保留，刷新失败在对应列表区域提供重试入口，不把已成功的变更显示为提交失败。
- 取消分配先在角色行内展开确认区，包含目标角色名称与“确认取消分配”“取消”按钮；取消确认不发送请求。确认后调用取消接口，成功播报并刷新；失败保留确认区与错误供重试。重复分配或取消遵循后端幂等语义，不因重复操作额外写入错误提示。
- 错误映射集中在 `memberRoleErrorMessage`：`ROLE.ASSIGNMENT_TARGET_INVALID`、`ROLE.NOT_FOUND`、`TENANT.ACCESS_DENIED`、`AUTH.PERMISSION_DENIED`、400／403／404／409／422／429／5xx、响应格式异常与网络失败均给出中文说明，并追加后端请求 ID（如有）。403 不伪装为空列表。
- `src/components/members/MemberRolesModal.vue` 使用最大宽度 600px、小屏两侧 16px 的 Naive Modal，展示成员上下文、停用／移除说明、写入反馈、已分配角色区与分配角色区。已分配角色区在加载、空、失败与列表间切换；分配区在目录加载、失败、无可选角色、成员不可分配、只读权限与正常选择间切换。角色选择复用 Naive UI `NSelect`，提供可访问名称、列表角色与选中状态；长列表区域限制高度内部滚动，弹窗与页面均不得横向溢出。
- 所有新增普通命名函数、事件处理器、composable 与测试辅助函数使用 const 箭头函数；不新增依赖，不涉及部署或接口代理变更。

## Risks / Trade-offs

- [成员角色目录使用 active 角色] → 停用角色仍可能存在于成员已分配列表中；已分配区展示其停用状态并允许取消，分配选择器仅列 active 角色，避免继续分配不可生效角色。
- [成员停用或移除后角色关系保留] → 后端禁止给非 active 成员分配但不禁止取消；弹窗明确说明不可分配原因，并保留取消入口，符合后端状态机。
- [权限快照可能过期] → 前端按快照做入口隐藏与只读展示，后端仍在每个请求逐项授权；过期时显示 403 中文提示而不改变已有列表语义。
- [租户角色定义不在本次范围] → 分配区只展示已有租户 active 角色；目录为空时给出明确空状态并提示需由租户角色管理路径准备角色，不在此弹窗中创建或编辑角色定义。
- [大量可分配角色] → 目录按 100 条分页加载并去重，选择器使用可过滤选择；已分配与可选角色均限制列表高度并支持内部滚动，避免撑破弹窗或页面。
- [写入后刷新失败] → 成功结果先在本地列表反映并保留成功播报，刷新失败在对应区域显示重试，避免用户误以为分配或取消未成功。

## Migration Plan

不涉及数据库、环境变量、认证契约、导航清单或构建 base 变更。部署时沿用现有 SPA 路由，`/members` 已包含在非静态资源回退列表；回退时移除成员页角色入口、成员角色弹窗、API 与 composable 及对应文档即可恢复原有成员页行为。
