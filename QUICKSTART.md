# 换机接入 · AI Hub

适用于 Windows x64。解压到固定目录，以下命令在该目录的 PowerShell 7 中运行。源码版先按 README 构建。新电脑需单独安装并登录所用平台的官方 CLI。没有这些执行端也可以检查管理器。工程候选归档需要 Node.js 22 或更高版本。

WorkBuddy 节点使用官方 CodeBuddy Code CLI，需要 Node.js 22+。运行 `npm.cmd install -g @tencent-ai/codebuddy-code`，然后运行 `codebuddy.cmd`，国内账号选择 Chinese Site 登录。使用的是 CLI 单独授权，桌面端登录不能代替。无需启动 8787 服务。

在「模型管理」确认 WorkBuddy 默认模型，用非敏感短文本指定该模型完成首单后，才能参与自动调度。首次验证是实际调用，可能消耗积分。CLI 只提供已上报消耗，可扣通用积分，未提供实时账户余额。

## 本地 Agent

- Codex：已安装 Codex CLI 时，双击 `Connect-Codex.cmd`。它不会覆盖已存在的同名注册；移动目录后先用 `codex mcp get ai-hub` 核对路径，确认是旧注册后才运行 `codex mcp remove ai-hub`，再重新接入。重开 Codex 查看工具。
- 其他 MCP 客户端：运行 `.\AI-Hub.exe --client editor mcp-config`，将返回的 ai-hub 条目合并到客户端的 stdio 配置。也可以在「Agent 接入」中复制。给不同客户端使用不同的固定名称。
- 无 MCP 的 Agent：使用下方 CLI。可把本包的 [SKILL.md](skills/ai-hub/SKILL.md) 交给可信客户端作为调度规则。
- 无需打开网页。初次调用自动启动本地服务。手动查看用 `Start.cmd`，空闲时用 `Stop.cmd` 停止。

## 不提交任务的自检

```powershell
.\AI-Hub.exe doctor
.\AI-Hub.exe --client editor status
.\AI-Hub.exe --client editor models doubao
'{"kind":"summary"}' | .\AI-Hub.exe --client editor preview
```

如 syncing 为 true，等同步结束。预览成功返回 sent:false 和候选模型，未授权、余额不足、离线或手动模式下可能拒绝。自检会查询平台状态，不发推理请求。

## 任务接续

用 hub_status 查策略，hub_models 查目录，hub_preview 先预览。只有授权才用 hub_dispatch，参数为 kind、source、预览选中的 worker 和 model、可选 effort、唯一 request_id。CLI 的 preview 和 dispatch 都从标准输入接收 UTF-8 JSON。相同客户端和 request_id 只对应第一笔任务，不要复用到不同任务。断开后用 hub_jobs 查最近 20 条、hub_result 查结果，或用 `.\AI-Hub.exe --client editor jobs` 和 `.\AI-Hub.exe --client editor result 17 25`（将 17 换成真实编号）。不自动补发。

## 迁移边界

迁移包不包含账号、会话、任务、结果或手填余额。可选 policy.json 仅在没有本地设置时导入。机器间不共享计数或去重记录，不要在新机重发旧任务。客户端名称用于记录来源，不是安全隔离。只接入受信任的本机程序，不开放到局域网或公网。
