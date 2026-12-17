# AgentManager · AI Hub

Windows x64 单机调度工作台，使用 Rust、SQLite 和 React。支持 Codex 和可信本地 Agent 通过 MCP 或 CLI 按策略派单，浏览器管理模型、额度、调度权限和任务记录。参见 [接入与迁移](QUICKSTART.md)。

运行版：双击 `Start.cmd` 打开[资源总览](http://127.0.0.1:19427/)，`Stop.cmd` 停止空闲服务。Agent 首次查询时也可以自动启动服务，无需打开浏览器。程序不设置开机自启。

## 角色和派单

Codex 决定方案、画面、任务拆解并做最终审查。工作台允许本人手动发起同一组执行任务。普通任务包括摘要、待办提取、文字校对、翻译为中文。工程候选包括编写单元测试、补充代码注释、生成 JSON 测试数据。一次只能处理一个任务，上限 6000 字。没有通用命令、设计任务、项目写回、自动追问或转派接口。“已完成”仅表示执行端返回了文本，不表示通过验收。AI Hub 不会主动消耗即将过期的额度。

工程候选使用本机 Node.js 22+ 和内嵌离线归档器，核对单文件和归档副本的 SHA-256。可选接入已有的 AgentDispatch，设置 `AI_HUB_AGENTDISPATCH` 为受信任的 `runner.mjs` 与 `files.mjs` 所在绝对目录，仅由固定写入器生成候选，不调用其外部模型。不执行候选代码，不自动修改工程。交付留在 `%LOCALAPPDATA%\AI-Hub\deliveries`，可能包含原文或代码；清除显示文本不会删除交付目录。

## 选择模型

在「模型管理」中按平台搜索模型名称或 ID，点星标修改该平台的默认值，点「派单」只覆盖当前任务。「新建任务」也可以单独指定，切换具体模型会固定对应平台。豆包支持按模型选择推理强度。任务历史记录请求的 ID；平台 Auto 实际路由到的底层模型可能不公开。模型目录不代表账户授权，派单前重新核对 ID，默认模型从目录消失时不会静默换模型。

通过 `hub_models` 按平台查询可选模型与推理强度，`hub_preview` 预览调度（不推理），`hub_dispatch` 支持指定 worker、model 和 effort，必须带唯一 request_id。工程类型为 tests、annotate、fixtures；`hub_result` 返回 proof 交付证据。

新建任务时仅粘贴已获授权的非敏感原文。原文会交给选定的服务提供方，不会附带项目目录或当前对话。任务结果按不可信文本处理。网页的任务记录保留最近 300 条入口，点开后可复制或清除结果；明细和汇总保留在本机数据库中。

## 额度和计费

- **积分优先**：普通任务优先豆包、WorkBuddy，二者均可用时先选当日派单次数少的。**临期优先**：按“剩余百分比 / (1 + 距重置天数)”排序。**余额优先**按剩余比例排序。**手动指定**不自动选执行端。不可用、已关闭、已过期、达到派单上限或已知剩余不高于保护线的执行端不参与自动分配。
- 「普通任务免余额确认」只对豆包和 WorkBuddy 的 DeepSeek V4.1 Flash 在无实时或手填余额时生效。并不能区分赠送积分和付费积分。可在调度策略中关闭。未知额度的工程派单必须由网页确认或手填额度并允许一次自动派单。
- 默认每日 20 次、每个执行端 10 次、预留 15%。按本机日历日统计，含失败任务。提交前再检查一次，失败不自动补发。
- **Grok**：使用官方订阅 CLI 的 usage --json，每 5 分钟刷新，显示周剩余、重置时间和额外计费状态。只开放在线目录中的 grok-4.7、grok-4.6、grok-4.5，不传 API Key。**用量可能延迟，保护线不是硬性消费上限**。请在 [Grok 账户管理](https://grok.com/dashboard) 核对并按需关闭超额付费。
- **Codex**：只读取最近活动的本地会话中 token_count 统计字段，包含缓存输入；不等于本月计费或订阅剩余。若本机没有相应数据则不推算余额。主控身份不依赖独立 Codex CLI 登录。
- **豆包**：调用已安装的官方 doubao.exe，验证 auth status --verify，以 model list --json 读取模型。文本经标准输入传入，保持 ask_always。
- **WorkBuddy**：保留 `workbuddy` 调度标识，实际运行腾讯官方 [CodeBuddy Code CLI](https://www.codebuddy.cn/docs/cli/quickstart)，不连接原来的本地代理。读取 `--help` 提供的固定模型 ID，排除自定义前缀及自动路由别名；目录可读不等于已登录。只有当前默认模型最近一次经工作台 CLI 调用成功后才参与自动选择，指定模型派单仍受额度规则约束。推理使用独立临时目录、标准输入、禁用内置工具和 MCP、单轮无会话持久化。输出必须报告所选模型。按 [CLI 用量快照](https://www.codebuddy.cn/docs/cli/stream-json-turn-usage) 记录实际已知积分，不重复累计阶段事件；Tokens 含缓存。记录仅含管理器派单，不代表账户余额，调用可消耗通用积分；具体扣减明细以平台账单为准，不将活动额度与通用积分合并。
- 豆包和 WorkBuddy 可在节点详情手填剩余及重置时间；单独勾选授权才参与一次自动调度。无论手动或自动，派单前清除该手填值，避免重复使用。平台未上报的 Tokens 不做估算。用量分析中 Grok 每小时显示最后一次采样，仅展示最近 7 天内的当前周期；日均可用是高于保护线部分除以剩余天数（最少按一天），不是花费承诺。

## 本地 Agent

见 [快速接入](QUICKSTART.md) 与 [Agent 操作规则](skills/ai-hub/SKILL.md)。六个 MCP 工具为 `hub_status`、`hub_models`、`hub_preview`、`hub_dispatch`、`hub_jobs`、`hub_result`。关闭策略中的 Agent 派单权限后仍可查询。升级后如工具列表未刷新，请重启客户端。

这是单人本机应用。服务仅监听 IPv4 回环，限制 Host、Origin 和请求头，不是多用户身份认证。只向受信任的 Codex 配置提供 MCP。矩阵限制的是经由本管理器的调度路径，不能阻止本机其他程序直接请求平台，也无法判定任意输入的真实意图。不要把端口代理到外网。CLI 使用独立临时目录，不是操作系统级隔离。各平台可能按自身政策保留会话。数据库位于 %LOCALAPPDATA%\AI-Hub\hub.db，明文保存配置、用量、派单元数据和返回结果，不保存输入正文。清除结果不会删除平台侧记录。

## 开发

安装 Node.js 22+、稳定版 Rust 和 Windows C++ 构建工具，在仓库根目录使用 PowerShell 运行：

```powershell
npm ci
npm run build
cargo test --release --locked
cargo build --release --locked
Copy-Item .\target\release\ai-hub.exe .\AI-Hub.exe
.\Pack.ps1
```

先构建前端，Rust 编译时会嵌入 `static/app.js`、`static/app.css` 和图标。默认 bundled SQLite。品牌图标来源见 NOTICE.txt。替换可执行文件前先停止服务并退出引用它的 MCP 客户端。打包脚本输出到仓库上级目录；加 `-WithPolicy` 可附上当前策略，过滤手填余额，不包含凭据、运行数据或离线目录。不要将生成包、数据库、连接配置和本机截图提交到 Git。

## 可选环境变量

服务启动时读取。`AI_HUB_GROK`、`AI_HUB_DOUBAO`、`AI_HUB_NODE` 指定可信可执行文件绝对路径，默认搜索安装目录及 PATH。`AI_HUB_CODEBUDDY` 可指定官方 npm 包中 `bin/codebuddy` 的绝对路径（不是 `.cmd` 包装器），默认使用 `NPM_CONFIG_PREFIX` 或 `%APPDATA%\npm` 下的全局安装。`CODEX_HOME` 可指定 Codex 数据目录。不要把密钥或登录态写入仓库。
