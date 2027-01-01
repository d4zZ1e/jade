# Tasks

## 1. 成员角色数据与请求层

- [x] 1.1 新增 `src/api/member-roles.ts`，实现成员角色列表、租户 active 角色目录分页读取、分配、取消分配、严格响应校验与中文错误映射；通过成员角色 API 契约单测与 ESLint 验证。
- [x] 1.2 实现 `src/composables/useMemberRoles.ts`，覆盖弹窗目标、已分配与目录并行加载、独立失败重试、可分配角色过滤、写互斥、行内确认取消、成功与刷新失败分离、请求取消与卸载清理；通过 composable 单测与 ESLint 验证。

## 2. 页面、权限与测试

- [x] 2.1 参考 `design-system/jade-scaffold/MASTER.md` 的「信息管理 Content」「控件边框与波纹反馈」「交互与可访问性」「实现验收」与 `pages/members.md`，在 `/members` 增加角色入口并实现 `src/components/members/MemberRolesModal.vue`：成员上下文、已分配角色、可分配角色选择、行内确认取消、加载／空／失败重试、系统角色与状态标识。
- [x] 2.2 按权限快照控制角色入口与只读状态（`iam:role:read`／`iam:role:assign`），无快照交由后端判定；停用与已移除成员不可分配但可查看与取消；调整表格最小宽度保持整页无横向溢出。
- [x] 2.3 补充成员角色 API、composable 与权限／交互单测，以及 `/members` 端到端用例；覆盖分配／取消完整闭环、停用与移除成员、权限隐藏与只读、加载与写入失败重试、键盘焦点、浅深主题、减少动态效果和视口矩阵。

## 3. 文档与集成验证

- [x] 3.1 同步 README、`design-system/jade-scaffold/MASTER.md`、`pages/members.md`、`openspec/config.yaml` 与 `docs/member-role-management-verification.md`。
- [x] 3.2 运行 `pnpm typecheck`、`pnpm lint`、`pnpm format:check`、`pnpm test:unit`、`pnpm build` 与 OpenSpec 校验，确认通过。
- [x] 3.3 运行成员角色与权限导航端到端用例及完整浏览器回归，确认新增行为通过并记录环境限制或无关既有失败。
