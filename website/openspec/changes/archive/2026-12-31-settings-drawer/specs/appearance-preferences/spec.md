# Spec Delta

## ADDED Requirements

### Requirement: Workspace radius customization

设置抽屉 SHALL 提供 0–20px、步长 2px 的圆角 Slider。调整后工作台控件、面板与卡片 MUST 即时使用新圆角并保存偏好；登录页 MUST 保持固定 8px 控件圆角，不继承工作台圆角。

#### Scenario: Adjust workspace radius

- **WHEN** 用户在设置抽屉把圆角从 8px 调整到 12px
- **THEN** 当前工作台按钮、输入框、面板与卡片圆角同步变化，刷新后保持 12px

### Requirement: Workspace animation preference

设置抽屉 SHALL 提供滑动淡入、淡入淡出、缩放淡入与无动画四种过渡类型。所选类型 MUST 同时作用于工作台页面切换与设置抽屉“主题设置／框架布局”Tabs 切换，并即时生效和持久化；启用减少动态效果时 MUST 直接切换而不播放过渡动画。

#### Scenario: Switch settings tabs with the selected animation

- **WHEN** 用户在设置抽屉选择一种动画类型并切换“主题设置”和“框架布局”
- **THEN** 标签内容按所选类型执行滑动淡入、淡入淡出或缩放淡入，刷新后保留该类型

#### Scenario: Disable settings tab animation

- **WHEN** 用户选择“无动画”或启用系统减少动态效果后切换设置 Tabs
- **THEN** 标签内容直接切换到最终状态，不播放位移、缩放或淡入淡出

## MODIFIED Requirements

### Requirement: Unified workspace blue-white palette

工作台默认浅色主题 SHALL 与登录页共用同一套蓝白语义色，包括淡蓝背景、白色面板、深蓝正文与蓝色主操作；默认深色工作台 MUST 延续蓝色主色。设置抽屉 SHALL 提供经典蓝、森屿绿、暮光橙、晨曦红、暮霭紫与湖水青预设；选择预设后工作台主色家族与焦点色同步变化，背景、面板、正文、分隔线与错误语义色保持一致。登录页仍固定默认蓝白浅色，且访问登录页不改变工作台主题或配色偏好。

#### Scenario: Compare workspace and login colors

- **GIVEN** 用户使用默认经典蓝配色
- **WHEN** 用户在浅色工作台与登录页之间切换
- **THEN** 两处的背景、面板、正文、主色、分隔线与焦点色保持一致

#### Scenario: Select dark workspace

- **GIVEN** 用户使用默认经典蓝配色
- **WHEN** 用户在工作台选择“深色”
- **THEN** 界面使用深蓝背景与浅蓝主色，同时保持可读的文字和控件对比度

#### Scenario: Apply a preset palette

- **WHEN** 用户在设置抽屉选择“森屿绿”
- **THEN** 当前工作台的主色、悬停／按下色、主色文字与焦点色同步切换，刷新后恢复该配色；登录页仍显示经典蓝白外观

### Requirement: Persisted preference with safe fallback

应用 MUST 尝试在本地保存主题模式，并在刷新时恢复合法值；工作台遵循该模式，登录页保持蓝白浅色。缺失、损坏或非法存储值 MUST 回退为“跟随系统”；存储读取或写入失败 MUST 不阻止页面启动和当前会话中的主题切换。访问或刷新登录页 MUST 不重写原主题偏好。配色、圆角与工作台布局偏好 SHALL 独立保存并执行字段级校验，越界数值 MUST 钳制到支持范围，损坏或存储失败 MUST 回退默认值或维持当前会话可用。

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

#### Scenario: Invalid workspace settings

- **WHEN** 本地布局设置包含未知配色、非法动画类型或越界尺寸
- **THEN** 非法字段回退默认值，合法字段保留，界面正常启动且不出现破损布局
