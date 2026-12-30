# appearance-preferences Specification

## Purpose

为整个应用提供一致且可预测的外观偏好体验，让用户能够选择浅色、深色或跟随系统，并在页面切换、刷新及本地存储不可用时继续获得可读且可操作的界面。

## Requirements

### Requirement: Theme mode selection

应用 SHALL 提供“浅色”“深色”“跟随系统”三个主题选项，默认跟随系统。切换后 MUST 同步更新工作台页面背景、正文、导航和组件外观，并明确显示当前选项。登录页 SHALL 使用固定蓝白浅色外观；访问登录页 MUST 不改变已选择的主题模式。

#### Scenario: Select explicit dark theme

- **WHEN** 用户在偏好设置选择“深色”
- **THEN** 当前页及切换后的工作台页面使用一致的深色主题，设置中显示“深色”已选中

#### Scenario: Select explicit light theme

- **WHEN** 用户从深色切换到“浅色”
- **THEN** 工作台页面、组件及全局背景同步切换到浅色，无需刷新

#### Scenario: Visit blue and white login from dark workspace

- **GIVEN** 用户选择深色主题
- **WHEN** 用户进入登录页后使用浏览器后退返回工作台
- **THEN** 登录页显示蓝白浅色，返回后的工作台恢复深色，已保存模式未被覆盖

### Requirement: System appearance tracking

选择“跟随系统”时，应用 MUST 根据系统配色偏好确定工作台实际主题并响应系统变化；用户显式选择主题时 MUST 不被系统变化覆盖。不支持系统偏好检测时 MUST 回退为浅色。系统配色变化 MUST 不改变登录页的蓝白外观；返回工作台时使用最新的系统主题。

#### Scenario: System changes while following

- **GIVEN** 当前模式为“跟随系统”
- **WHEN** 系统由浅色切换为深色
- **THEN** 工作台自动切换为深色，已选模式仍为“跟随系统”

#### Scenario: Explicit choice survives system changes

- **GIVEN** 用户显式选择“浅色”
- **WHEN** 系统切换为深色
- **THEN** 应用保持浅色

#### Scenario: System changes while viewing login

- **GIVEN** 用户选择“跟随系统”且正在登录页
- **WHEN** 系统由浅色切换为深色，随后用户返回工作台
- **THEN** 登录页始终蓝白，工作台使用最新系统偏好的深色

### Requirement: Persisted preference with safe fallback

应用 MUST 尝试在本地保存主题模式，并在刷新时恢复合法值；工作台遵循该模式，登录页保持蓝白浅色。缺失、损坏或非法存储值 MUST 回退为“跟随系统”；存储读取或写入失败 MUST 不阻止页面启动和当前会话中的主题切换。访问或刷新登录页 MUST 不重写原主题偏好。

#### Scenario: Restore saved mode

- **GIVEN** 用户成功保存了“深色”模式
- **WHEN** 用户刷新或重新打开工作台
- **THEN** 页面首个可见应用界面使用深色，设置显示“深色”

#### Scenario: Invalid stored value

- **WHEN** 本地保存的主题值无法解析或不属于支持的三个选项
- **THEN** 应用正常启动并使用“跟随系统”，不显示破损页面

#### Scenario: Storage access denied

- **GIVEN** 浏览器拒绝本地存储访问
- **WHEN** 用户打开应用并选择其他主题
- **THEN** 应用可正常使用，新主题在当前会话内生效，刷新后允许回退为默认模式

#### Scenario: Reload login with a saved dark preference

- **GIVEN** 本地保存了深色模式
- **WHEN** 用户直接访问并刷新登录页
- **THEN** 登录页首个可见界面保持蓝白，保存的深色模式不变，返回工作台时仍使用深色

### Requirement: Chinese global component feedback

应用 SHALL 使用中文组件文案与日期本地化，并保证全局消息和对话框能够在任意页面显示且继承当前主题。

#### Scenario: Form completion feedback

- **WHEN** 用户在组件示例页成功完成表单提交
- **THEN** 显示中文反馈且样式与当前浅色或深色模式一致

### Requirement: Accessible visual states

应用 MUST 在浅深主题中分别保证普通正文对比度至少 4.5:1，大号文本和有意义的非文本控件至少 3:1；焦点及错误不能仅靠颜色表达。用户启用减少动态效果时 MUST 移除非必要动画。

#### Scenario: Keyboard and error states in both themes

- **WHEN** 用户分别在浅色和深色主题中通过键盘操作并触发表单错误
- **THEN** 焦点清晰可见，错误带有文字提示，正文与控件满足相应对比度

#### Scenario: Reduced motion preference

- **WHEN** 用户启用系统的减少动态效果偏好
- **THEN** 非必要过渡与入场动画被移除，操作反馈及最终状态仍完整可见
