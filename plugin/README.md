# Convert-YML-And-Properties

在 OpenIDEA 中双向转换 YAML 与 Java Properties，配置内容只在本地处理。

- 在项目树、文件标签或编辑器里右键选择 **转换 YAML ↔ Properties（保留原文件）**。插件在同一目录生成并打开同名文件，遇到已有目标时停止。
- 想直接替换原文件时，在编辑器里打开意图操作（macOS 默认 ⌥ Enter），选择 **转换并重命名为…** 并确认。可以一次撤销。
- 在 **设置 → 插件 → Convert-YML-And-Properties** 中选择 yml 或 yaml 后缀、每级缩进空格数（默认 2，可选 4）、类型推断及点分数字下标识别。

支持 Maven 的 @profiles.active@ 等占位符。无需提前加引号，转换时不会读取或代入 Maven 属性值。反向生成的 YAML 会为以 @ 开头的字符串加引号。

支持嵌套键、连续数组下标、Java 转义和 Spring Boot 多文档分隔符。只处理项目内不超过 1 MiB 的配置文件。YAML 顶层需为映射，空集合、路径冲突、重复键和稀疏数组会报错。注释、引号、锚点及原始排版不会保留，含点的键按层级解释，null 会写成文本。建议先生成副本核对。
