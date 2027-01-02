# Tasks

## 1. 主题切换修复

- [x] 1.1 在 `src/theme/tokens.ts` 中为运行时主题变化添加临时过渡抑制状态，并在连续两帧后清理，快速切换时取消旧清理并重新计时；验证：`providers.test.ts` 覆盖切换期间保持状态、两帧后恢复及单元测试通过。
- [x] 1.2 在 `src/styles/global.css` 中为 `html.theme-switching` 及其后代、伪元素临时禁用过渡；验证：无头 Chrome 连续切换浅深主题并采样帧，仅出现完整浅色与完整深色画面。

## 2. 回归与文档

- [x] 2.1 在 `tests/unit/providers.test.ts` 补充主题切换暂停与恢复过渡的回归测试；验证：`vue-tsc --noEmit`、ESLint、Prettier 与 Vitest 通过。
- [x] 2.2 同步 `design-system/jade-scaffold/MASTER.md` 的原子切换约束与 `docs/verification.md` 的修复验收记录；验证：文档描述与实现、测试结果一致并注明未执行的检查。

## Workflow follow-up

- 将本变更的 `appearance-preferences` 规格增量同步到主规格，校验通过后归档变更目录。
