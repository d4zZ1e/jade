# Tasks

## 1. 导航与权限过滤

- [x] 1.1 在 `src/router/navigation.ts` 收敛 `workspacePages` 单一清单并派生路由与主导航，为平台入口声明 `platform:tenant:read`、`platform:user:read`、`platform:role:read`，实现 `navigationFor(scope, permissions)` 与 `workspaceHomePath`；通过 `tests/unit/navigation.test.ts`、类型检查与 ESLint 验证。
- [x] 1.2 在 `src/router/auth.ts` 的路由守卫与工作空间切换／登录回跳中应用当前空间权限码，未授权直达转到首个可访问页，无可用页面时进入 `/forbidden` 并避免循环；新增 `src/views/ForbiddenView.vue` 并更新 404 返回入口，遵循 `MASTER.md` 的语义、焦点、响应式与减少动态效果规则；通过 `tests/unit/router-auth.test.ts` 与端到端权限导航用例验证。

## 2. 会话权限码缓存

- [x] 2.1 在 `src/types/login.ts` 与 `src/api/auth.ts` 增加可选 `permissions` 校验、规范化与去重；在 `src/stores/auth.ts` 按工作空间缓存权限码，登录归属平台、切换租户归属目标租户、切回平台恢复平台缓存，缺失响应清除该工作空间旧缓存并剔除不可见工作空间，会话恢复校验缓存并兼容缺失字段回退；通过 `tests/unit/auth-api.test.ts` 与 `tests/unit/auth-store.test.ts` 验证。

## 3. 文档与验证

- [x] 3.1 同步 `README.md`、`design-system/jade-scaffold/MASTER.md`、`docs/permission-navigation-verification.md` 与 `openspec/specs/application-navigation/spec.md`，准确记录已执行检查、限制与快照语义；通过 Prettier 与 OpenSpec 校验。
- [x] 3.2 执行 `vue-tsc --noEmit -p tsconfig.json`、`eslint . --max-warnings 0`、Prettier 检查、`vite build`、`vitest run`（19 个文件、446 项通过）、权限导航 e2e（桌面与移动各 3 项共 6 项通过）与 `git diff --check`。
