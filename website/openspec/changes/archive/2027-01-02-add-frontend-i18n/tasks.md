# Tasks

## 1. i18n 核心与全局接入

- [x] 1.1 建立轻量 i18n 核心与 `zh-CN`／`en-US` 词典，实现默认语言、类型完整键、占位插值、持久化读取、非法值回退与格式化工具；验证：`tests/unit/i18n.test.ts` 覆盖默认值、切换、参数、恢复、回退与日期数字格式。
- [x] 1.2 在入口、Naive UI Provider、路由标题与 Axios 请求链接入 locale，使组件语言、文档元数据与 `Accept-Language` 随切换更新；验证：类型检查、Provider 单测与 `i18n.test.ts` 请求头断言通过。
- [x] 1.3 按 `design-system/jade-scaffold/MASTER.md` 的「工作台外壳」「响应式」「交互与可访问性」实现顶栏语言菜单与当前语言可访问名称，保持既有布局与主题；验证：桌面及 375px 移动端切换用例与现有导航回归通过。

## 2. 全应用文案与错误接入

- [x] 2.1 接入登录、工作空间选择、公共导航、布局、403 与 404 页面及文档标题；验证：认证与导航回归用例通过，新增登录页持久化英文用例通过。
- [x] 2.2 接入租户、用户、平台角色、租户角色、成员、租户总览、设置抽屉及全部表单与弹窗，静态选项与列改为响应式翻译，校验与冲突错误保存语义键；验证：对应单元测试、组件测试与切换后即时重译用例通过。
- [x] 2.3 接入 API 错误映射、成功通知与组合式提示，并接入设置抽屉配色文案；验证：API、表单与设置相关 Vitest 回归全部通过。

## 3. 自动化测试与文档

- [x] 3.1 新增 `tests/unit/i18n.test.ts`，覆盖词典键一致性、持久化、文档元数据、格式化、请求语言、API 错误与表单即时重译；验证：`vitest run tests/unit/i18n.test.ts` 8 项通过。
- [x] 3.2 新增 `tests/e2e/i18n.spec.ts`，覆盖桌面与移动端切换、导航／表格／按钮／校验、刷新保持、切回中文与登录页恢复英文；验证：i18n E2E 4 项通过。
- [x] 3.3 同步 `design-system/jade-scaffold/MASTER.md` 的语言切换、语言偏好与可访问名称描述，并在 `docs/verification.md` 记录实际检查与限制；验证：文档描述与实现、测试结果一致。

## 4. 集成验证

- [x] 4.1 执行 `vue-tsc --noEmit -p tsconfig.json`、ESLint、Prettier、Vitest 与 Vite 生产构建；验证：全部通过，Vitest 为 32 个测试文件、592 项。
- [x] 4.2 执行完整端到端回归并核对结果；验证：205 项通过、6 项按设计跳过，1 项既有外观加载时序偶发失败经单独重跑通过。

## Workflow follow-up

- 将 `localization`、`application-navigation` 与 `appearance-preferences` 增量规格同步到主规格并确认无冲突。
- 校验主规格通过后将变更归档至 `openspec/changes/archive/2027-01-02-add-frontend-i18n/`。
