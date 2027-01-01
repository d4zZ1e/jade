# Tasks

## 1. 成员编辑入口与弹窗

- [x] 1.1 将 `src/views/MembersView.vue` 成员行“角色”入口改为“编辑”，可访问名称改为“编辑成员 `<用户 ID>`”，保留 `iam:role:read` 权限控制。
- [x] 1.2 按 `design-system/jade-scaffold/MASTER.md` 与 `pages/members.md` 调整 `src/components/members/MemberRolesModal.vue`：弹窗标题改为“编辑成员”，新增成员信息定义列表（用户 ID、成员 ID、状态、创建时间、更新时间），将已分配角色区域更名为“所属角色”并同步状态文案。
- [x] 1.3 更新 `tests/e2e/members.spec.ts`，覆盖“编辑”入口、成员信息展示、所属角色、权限隐藏与只读、分配／取消分配、失败重试、键盘焦点和响应式布局。

## 2. 文档与规格

- [x] 2.1 同步 README、`design-system/jade-scaffold/MASTER.md`、`pages/members.md`、`openspec/specs/member-role-management/spec.md`、`openspec/specs/member-management/spec.md` 与验证记录。
- [x] 2.2 运行类型检查、ESLint、Prettier、Vitest、Vite 构建、OpenSpec 校验与成员页／权限导航浏览器回归。
