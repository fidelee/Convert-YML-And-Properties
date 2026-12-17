<p align="center">
  <img src="docs/images/banner.svg" alt="Convert-YML-And-Properties · OpenIDEA 的 YAML 与 Java Properties 双向转换插件" width="100%">
</p>

<p align="center">
  在 OpenIDEA 里右键转换 YAML 与 Java Properties。<br>
  保留原文件生成副本，或确认后原地转换并改名。配置内容只在本机处理。
</p>

<p align="center">
  <a href="https://github.com/fidelee/Convert-YML-And-Properties/releases/latest"><strong>下载最新版</strong></a>
  · <a href="#安装与使用">安装与使用</a>
  · <a href="#转换示例">转换示例</a>
  · <a href="#插件设置">插件设置</a>
  · <a href="#常见问题">常见问题</a>
  · <a href="#本地构建">本地构建</a>
</p>

![同一份配置的两种写法。YAML 的嵌套键展开为点分路径，列表生成从 0 开始的下标，Maven 占位符保持原值。](docs/images/conversion.svg)

## 安装与使用

1. **获取安装包**。在 [GitHub Releases](https://github.com/fidelee/Convert-YML-And-Properties/releases/latest) 的 **Assets** 中选择以 `.oiplugin` 结尾的文件。也可以直接下载 [1.0.2 签名安装包](https://github.com/fidelee/Convert-YML-And-Properties/releases/download/v1.0.2/fidelee.convert-yml-and-properties-1.0.2.oiplugin)。
2. **安装插件**。进入 OpenIDEA 的 **设置 → 插件**，点击齿轮，选择 **从插件包文件安装…**。核对名称 **Convert-YML-And-Properties**、作者 `init_ly` 和插件 ID `fidelee.convert-yml-and-properties`。GitHub Release 安装包由发布者 `fidelee` 签名。
3. **试转一个文件**。在项目树中右键点击 [application.yml](examples/yaml/application.yml)，选择 **转换 YAML ↔ Properties（保留原文件）**。插件会在同一目录生成并打开 `application.properties`。若想试反方向，可使用另一个目录里的 [application.properties](examples/properties/application.properties)。

![操作示意图。左侧是在插件管理菜单中选择从插件包文件安装，右侧是在项目树中右键选中转换命令。](docs/images/quick-start.svg)

插件在 OpenIDEA 0.1.60 上验证，要求兼容插件 API 1.23。转换在本机完成，无需联网，也无需启动 Java 或 Maven。

- `project.read` 用于读取选中的配置文件、检查目标是否存在以及打开转换结果。
- `project.write` 用于按你的操作在同一目录生成副本。选择原地转换时，插件会先请求确认，再由编辑器重命名文件并替换内容。

### 选择转换方式

| 目的 | 如何操作 | 结果 |
| --- | --- | --- |
| 先对照两份配置 | 在项目树、文件标签或编辑器中右键，选择 **转换 YAML ↔ Properties（保留原文件）** | 同目录生成副本。遇到同名目标文件时停止。 |
| 直接切换文件格式 | 保存当前文件，选择 **代码 → 显示上下文操作**（macOS 为 `⌥ Enter`），选择 **转换并重命名为…** 并确认 | 修改文件内容和扩展名。一次撤销即可恢复两者。 |

> 每次转换一个完整文件。建议先用副本核对结果。确认迁移完成后，检查 Spring Boot 应用的配置目录，避免意外留下同名的两份配置。

## 转换示例

把 `.yml` 或 `.yaml` 转成 `.properties` 时，嵌套键按层级用点连接，列表下标从 `0` 开始。反向转换默认生成 `.yml`，每级缩进 **2 个空格**。

| YAML 输入 | Properties 输出 | 转回 YAML |
| --- | --- | --- |
| `active: @profiles.active@` | `active=@profiles.active@` | `active: "@profiles.active@"` |
| `name: ${spring.application.name}` | `name=${spring.application.name}` | `name: ${spring.application.name}` |
| `port: ${PORT:8080}` | `port=${PORT:8080}` | `port: ${PORT:8080}` |
| `label: 'gateway'` | `label=gateway` | `label: gateway` |
| `id: '00123'` | `id=00123` | `id: "00123"` |

插件保留 Maven 和 Spring 占位符的原文，不代入环境变量或构建参数。以 `@` 开头的值在生成 YAML 时会自动加上引号，方便标准 YAML 解析器读取。

<details>
<summary><strong>展开查看 Spring Boot 多文档和列表的双向转换</strong></summary>

YAML 使用 `---` 分隔文档。下例中的两个列表项分别生成 `[0]` 和 `[1]`。

```yaml
spring:
  profiles:
    active: "@profiles.active@"
---
spring:
  config:
    import:
      - optional:nacos:common.yaml
      - optional:nacos:${spring.application.name}.yaml
```

Properties 使用独占一行的 `#---` 分隔文档。反向转换也识别 `!---`。

```properties
spring.profiles.active=@profiles.active@
#---
spring.config.import[0]=optional:nacos:common.yaml
spring.config.import[1]=optional:nacos:${spring.application.name}.yaml
```

完整示例可对照 [gateway.yml](examples/indent/gateway.yml) 和 [gateway.properties](examples/indent/gateway.properties)。占位符、中文、单引号转义和空字符串的写法见 [placeholders.yml](examples/spring/placeholders.yml) 和 [placeholders.properties](examples/spring/placeholders.properties)。这两组示例已有同名目标文件，试转时请将其中一份复制到项目的空目录。

</details>

## 插件设置

进入 **设置 → 插件 → Convert-YML-And-Properties**，也可以在设置中搜索 `Convert-YML`。

| 选项 | 默认值 | 何时调整 |
| --- | --- | --- |
| 生成 YAML 的扩展名 | `yml` | 项目统一使用 `.yaml` 时切换为 `yaml`。 |
| YAML 缩进空格数 | `2` | 项目使用 4 空格缩进时选择 `4`。 |
| 识别布尔值和数字 | 开启 | 要把 `true`、`123` 这类值保留为字符串时关闭。 |
| 将点分数字识别为数组下标 | 开启 | 遇到 `map.0` 这类数字键时关闭。方括号形式的 `hosts[0]` 仍会按数组处理。 |

## 常见问题

### 右键菜单里找不到转换命令？

确认插件已启用，在打开的项目中单选一个 `.yml`、`.yaml` 或 `.properties` 文件。也可以打开文件，在 **查找操作** 中搜索 `转换 YAML`，选择带有 **Convert-YML-And-Properties** 标识的命令。

### 为什么转回去时引号或注释变了？

Properties 的值都是文本，无法记录原 YAML 使用的引号样式和完整类型。生成 YAML 时插件会按内容补充必要的引号。原始排版、注释和锚点写法不会保留，YAML 的 `null` 会转换成文本 `null`。

### 出现路径冲突或数组下标不连续怎么办？

同时存在 `server=demo` 和 `server.port=8080` 时，`server` 既是值又是父节点，需要先调整键名。数组下标应从 `0` 开始连续编号。如果数字是映射的键，请关闭 **将点分数字识别为数组下标**。

<details>
<summary><strong>支持的文件格式与大小限制</strong></summary>

- Properties 支持等号、冒号或空白分隔键值，也支持反斜杠续行和 `\uXXXX` 转义。新文件使用 UTF-8。
- 每份 YAML 文档的顶层须为非空映射。空集合、自定义标签、重复键或展开后重名的键会使转换停止。
- 单个输入文件最多 1 MiB，输出最多 8 MiB，路径最多 64 层。数组下标范围为 `0` 到 `9999`。

</details>

## 本地构建

准备支持 Rust 2024 的稳定版工具链、Python 3.11 或更高版本，以及 `curl`、`tar`、`shasum`。将 [OpenIDEA 插件工具](https://github.com/l0ng-ai/openidea/tree/v0.1.60/plugins) 的 `openidea-plugin` 加入 `PATH`，在仓库根目录运行以下命令。

```sh
rustup target add wasm32-wasip2
./scripts/build.sh
```

[构建脚本](scripts/build.sh) 首次运行时会下载并校验 OpenIDEA 0.1.60 的 Rust SDK，然后运行测试、编译 WebAssembly 组件、打包并[校验安装包内容](tests/package.py)。本地生成的未签名 `.oiplugin` 位于 `dist/` 目录。

## 致谢与许可

**init_ly** 参考 JetBrains 插件 [Convert YAML and Properties File](https://plugins.jetbrains.com/plugin/26391-convert-yaml-and-properties-file) 的[开源实现](https://github.com/wangtaicheng/ConvertYamlAndProperties/tree/5552381)，使用 OpenIDEA Rust SDK 独立开发了此插件。

[Apache License 2.0](LICENSE) · [第三方声明](plugin/NOTICE.md) · [插件清单](plugin/plugin.toml) · [设置定义](plugin/settings.schema.json)
