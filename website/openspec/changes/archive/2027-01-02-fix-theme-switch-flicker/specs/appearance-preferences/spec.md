# Spec Delta

## ADDED Requirements

### Requirement: Atomic theme switching

应用在主题实际结果发生变化时 MUST 在同一渲染帧内将页面、工作台外壳、设置抽屉、浮层、文本及全部组件原子切换到目标主题，不得在切换过程中对背景色、文字色、边框或阴影执行跨主题过渡，不得保留旧主题底色或出现旧底色与新主题内容混用的中间帧。快速连续切换 MUST 保持同样的原子性，并在最后一次切换完成后的后续帧恢复常规交互过渡与减少动态效果规则。

#### Scenario: Repeated switching inside open settings drawer

- **WHEN** 用户打开设置抽屉并多次在“浅色”和“深色”之间切换
- **THEN** 页面底色、设置抽屉背景、卡片、标签页与控件文字在每次切换后立即一致地呈现目标主题，不出现白色抽屉闪烁、中间色或跨主题残留

#### Scenario: Rapid consecutive switches

- **GIVEN** 用户已打开设置抽屉
- **WHEN** 用户在上一次切换渲染完成前继续快速切换浅色与深色
- **THEN** 每次可见帧只包含完整的浅色或深色外观，最终稳定在最后一次选择的主题，不残留过渡抑制状态

#### Scenario: Regular interaction transitions remain

- **WHEN** 主题切换完成后的后续帧中，用户悬停、聚焦或操作控件
- **THEN** 普通颜色反馈、抽屉开合与减少动态效果行为保持原有规则
