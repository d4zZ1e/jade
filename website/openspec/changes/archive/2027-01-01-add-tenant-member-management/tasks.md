# Tasks

## 1. 成员数据与请求层

- [x] 1.1 在 `src/types/member.ts` 定义成员、查询、创建与状态更新类型，实现字符串 Snowflake 用户 ID 规范化与校验；通过成员 API 校验单测与 ESLint 验证。
- [x] 1.2 实现 `src/api/members.ts` 的列表、详情、添加、状态更新与显式恢复封装，校验响应与分页，映射 `MEMBER.*`、`TENANT.ACCESS_DENIED`、403／404／409／422／429／5xx 中文错误；通过成员 API 契约单测与 ESLint 验证。
- [x] 1.3 实现 `src/composables/useMembers.ts` 的分页筛选、列表与写入取消、旧请求保护、写互斥、创建后回到第一页、字段冲突状态、状态动作确认与卸载清理；通过 composable 单测与 ESLint 验证。

## 2. 页面、导航与测试

- [x] 2.1 参考 `MASTER.md` 的页面与布局、语义色彩、工作台信息密度、响应式、控件边框与波纹反馈、交互与可访问性规则，以及 `pages/tenants.md`、`pages/users.md` 和新增 `pages/members.md`，实现 `/members` 页面、成员表单、四态筛选、分页、添加及启停／移除／恢复确认弹窗。
- [x] 2.2 在 `src/router/navigation.ts` 与 `src/components/AppIcon.vue` 接入租户成员页面、`iam:member:read` 权限与 `member` 图标，保持租户默认首页为 `/workspace`；通过导航与路由守卫单测验证权限过滤和范围隔离。
- [x] 2.3 补充成员 API、表单、composable、导航与权限守卫单测，以及成员页端到端用例；覆盖添加、重复／用户不存在、启停、移除、恢复、分页筛选、错误重试、键盘焦点、响应式、浅深主题与减少动态效果。
- [x] 2.4 同步 README、`MASTER.md`、`pages/members.md`、OpenSpec 规格与 `docs/member-management-verification.md`，记录实际验证结果与已知边界。

## 3. 集成验证

- [x] 3.1 运行 `pnpm typecheck`、`pnpm lint`、`pnpm format:check`、`pnpm test:unit` 与 `pnpm build`，确认成员 API、页面和导航通过类型、静态、单测和生产构建检查。
- [x] 3.2 运行成员与权限导航端到端用例及完整浏览器回归，确认新增行为通过并记录环境限制或无关既有失败。
