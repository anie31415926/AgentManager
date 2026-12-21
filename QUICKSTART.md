# 换机接入 · AI Hub

## 交给新机器上的 Agent

可直接说：“请从 https://github.com/anie31415926/AgentManager 安装 AI Hub，检查依赖与登录，只给我指定的项目接入主动调度。需要扫码或浏览器授权时提醒我，不代为登录，不做付费测试。”

以下在 AI Hub 目录用 PowerShell 7 执行，先核对代码和目标路径：

```powershell
.\Setup.ps1
.\Setup.ps1 -Register -Project 'D:\实际项目目录'
```

第一行检查已有安装、MCP 和各平台状态，必要时启动管理器，不派单。源码首次运行加 `-Build`（Node.js 22+、稳定版 Rust、Windows C++ 构建工具）。`-InstallCodeBuddy` 可选安装腾讯官方 npm 包。豆包与 Grok 如缺失，需先通过各自官方渠道安装；登录分别运行 `doubao auth login` 和 `grok login`，豆包若不在 PATH 可使用 `& "$env:LOCALAPPDATA\doubao_cli\app\current\doubao.exe" auth login`。由用户在各自的终端或浏览器完成授权，不复制凭据。登录后在工作台同步并重查，CLI 目录可读不代表已登录。

第二行仅在获得目标项目授权后执行。`-Register` 仅注册本机 Codex 的 MCP，遇到已有不同注册会停止；`-Project` 在指定项目追加带标识的 AGENTS.md 段并安装项目级 Skill，不覆盖同名差异内容、不修改全局 Agent 指令。只注册不安装规则可省略 `-Project`。重启对应主控 CLI，在目标项目新会话里检查九个工具。新机器恢复为 Codex 主控，不继承外部主控模型。取消主动提示时移除该项目的 ai-hub 标识段和由脚本新增的 Skill 即可。规则只提示 Agent 判断，不保证每次使用。

任务完成后独立核验，按实际采用情况调用 `hub_review` 或 `.\AI-Hub.exe --client codex review 17 edited`。可选值为 accepted、edited、rejected、unrated；任务编号及客户端须与提交时一致。预览的 reviews30d 为同一模型、同一任务类型的近 30 天样本，空值表示暂无评价。

适用于 Windows x64。解压到固定目录，以下命令在该目录的 PowerShell 7 中运行。源码版先按 README 构建。新电脑需单独安装并登录所用平台的官方 CLI。没有这些执行端也可以检查管理器。工程候选归档需要 Node.js 22 或更高版本。

WorkBuddy 节点使用官方 CodeBuddy Code CLI，需要 Node.js 22+。运行 `npm.cmd install -g @tencent-ai/codebuddy-code`，然后运行 `codebuddy.cmd`，国内账号选择 Chinese Site 登录。使用的是 CLI 单独授权，桌面端登录不能代替。无需启动 8787 服务。

Antigravity 节点使用 [官方 CLI](https://antigravity.google/docs/install?tab=cli)（已核对 1.6.1），不是 IDE。默认检查 `%LOCALAPPDATA%\agy\bin\agy.exe` 和 PATH，也可设置 `AI_HUB_ANTIGRAVITY` 指向可信 agy.exe 的绝对路径。在 PowerShell 运行 `& "$env:LOCALAPPDATA\agy\bin\agy.exe" login` 后同步。进入「模型管理 → Antigravity」选择带强度的默认模型。在「调度策略」开启自动调度，或直接选为优先执行端并保存。未开启时仍可在网页逐单确认。派单会消耗共享额度，不使用额外 AI 积分。若 Google 返回地区限制，请核实服务可用地区，不重复提交。CLI 的 `models antigravity` 与 MCP 的 `hub_models` 可查询目录；开启后可按预览路线向默认模型派单。

从 0.5.4 起，AI Hub 会在临时用户目录中同步 Antigravity 的空白统一登录标记，由官方 CLI 识别本机登录，不复制凭据、全局规则或 MCP 配置。若 CLI 登录后工作台仍显示未连接，先点「同步用量」，再核对运行服务的 Windows 用户和 CLI 版本。

除显式确认的限免模型外，在「模型管理」确认 WorkBuddy 默认模型，用非敏感短文本指定该模型完成首单后，才能参与自动调度。首次验证是实际调用，可能消耗积分。CLI 只提供已上报消耗，可扣通用积分，未提供实时账户余额。

## 日常维护与回滚

先打开[系统健康](http://127.0.0.1:19427/#health)确认主控、派单权限和当前路径。维护命令在安装目录的 PowerShell 中运行。网页只复制命令，不会自行执行脚本。

| 命令 | 用途 |
|---|---|
| `.\Repair-MCP.cmd` | 检查或注册 Codex MCP。旧的标准安装路径已不存在时更新到当前程序，保留停用、自定义或仍有效的其他注册。重启客户端后生效。 |
| `.\Update.cmd -Check` | 查询官方仓库 main 与本机提交，报告是否存在本地改动。 |
| `.\Update.cmd` | 源码版一键更新。只允许官方 origin、干净的 main 和快进更新，按锁文件安装前端依赖。 |
| `.\Update.cmd -Local` | 构建本机当前源码，不拉取远端。已有 esbuild 时复用本机依赖，依赖锁文件改变后先运行 npm ci。 |
| `.\Update.cmd -Rollback` | 恢复最近一次成功切换前的程序，保留当前数据库和源码。启用严格保护时禁止回退到不支持它的版本。 |

源码版需要 Node.js 22+、Rust、MSVC 和 Windows SDK。安装目录有受信任的 `BuildEnv.local.ps1` 时，构建会先加载它。更新器先构建并测试，再确认端口归属和服务空闲，备份到 `%LOCALAPPDATA%\AI-Hub\backups\release-*`。忙碌或同步时稍后重试。程序切换失败会尝试恢复原程序，不覆盖数据库。备份可能包含任务结果，仅在本机保管。已完成的 Git 快进不会自动撤销。

使用旧版的 MCP 进程不会被强制结束，可能暂时占用 `AI-Hub.retired-*.exe`。更新后重启关联客户端并刷新工作台。运行包仅提供接入修复，源码更新脚本随源码分发。

## 本地 Agent

- 默认 Codex。需要换主控时，在「调度策略」中明确选择豆包或 WorkBuddy 和模型，再保存。不会启动模型、转移会话、授权高级执行模型或改变优先执行端。主控会话费用不计入派单预算。
- Codex：已安装 Codex CLI 时，双击 `Connect-Codex.cmd`。它不会覆盖已存在的同名注册；移动目录后先用 `codex mcp get ai-hub` 核对路径，确认是旧注册后才运行 `codex mcp remove ai-hub`，再重新接入。重开 Codex 查看工具。
- WorkBuddy：在「Agent 接入」中复制 PowerShell 启动命令，手动开启指定模型的 CodeBuddy 会话。本次只加载 AI Hub MCP，不修改全局注册。
- 豆包：同页复制启动命令，进入指定模型的新会话。通过 CLI 调用 AI Hub，不假定豆包支持 MCP。向可信会话提供本页规则及「预览命令」中的本机程序路径和参数。
- 以下示例按默认 Codex 编写。豆包或 WorkBuddy 会话须把 `--client codex` 换成 `--client doubao --controller-model ID` 或 `--client workbuddy --controller-model ID`，ID 为当前指定模型。先核对 status 的 canDelegate 与实际会话；不匹配时停止，不更换身份。换模型后重新接入。
- Grok 和 Antigravity 仅执行任务。曾手动注册的 Grok MCP 不会自动删除。
- 无 MCP 的 Agent：使用下方 CLI。可把本包的 [SKILL.md](skills/ai-hub/SKILL.md) 交给可信客户端作为调度规则。
- 无需打开网页。初次调用自动启动本地服务。手动查看用 `Start.cmd`，空闲时用 `Stop.cmd` 停止。

## 不提交任务的自检

```powershell
.\AI-Hub.exe doctor
.\AI-Hub.exe --client codex status
.\AI-Hub.exe --client codex models doubao
'{"kind":"summary"}' | .\AI-Hub.exe --client codex preview
```

如 syncing 为 true，等同步结束。预览成功返回 sent:false 和候选模型，未授权、余额不足、离线或手动模式下可能拒绝。自检会查询平台状态，不发推理请求。

## 任务接续

用 hub_status 查策略，hub_models 查目录，hub_preview 先预览。只有授权才用 hub_dispatch，参数为 kind、source、预览选中的 worker、model、budget、policyVersion 及相同的 effort、唯一 request_id。CLI 的 preview 和 dispatch 都从标准输入接收 UTF-8 JSON。相同客户端和 request_id 只对应第一笔任务，不要复用到不同任务。断开后用 hub_jobs 查最近 20 条、hub_result 查结果，或用 `.\AI-Hub.exe --client codex jobs` 和 `.\AI-Hub.exe --client codex result 17 25`（将 17 换成真实编号）。不自动补发。

0.5.2 起，单次和批次派单均可给每项增加 `instruction`，由主控自行写清任务要求。预览只选类型，不传原文或要求。以下是派单内容片段，实际提交还要补齐预览路线及 request_id：

```json
{
  "kind": "extract",
  "instruction": "提取地点和温度，按温度从低到高返回 JSON 数组。字段为 name 与 celsius，温度为数字，未记录的地点排除。",
  "source": "甲站 19℃，乙站未记录，丙站 12℃。"
}
```

不要把指令混入 source。instruction 与 source 合计不超过 6000 字，省略要求时使用原模板，extract 默认只提取待办。默认经济档，指定 `"budget":"free"` 时没有已核实的限免就停止。只需一个任务不要凑批次。多个独立任务先用 `hub_batch_preview`，例如以下命令只预览，不发送正文：

```powershell
'{"tasks":[{"kind":"summary"},{"kind":"proof"}]}' | .\AI-Hub.exe --client codex batch-preview
```

执行用 `hub_batch` 或 CLI 的 `batch`，同样传 tasks 数组。逐条只取预览返回的 kind、worker、model、effort、budget、policyVersion，再补上各自获准的 source 和不同的 request_id。每批最多 3 条、每平台 1 条。先整批校验并登记，再并行执行，实际结果各自独立，不回滚已经发送的任务。重复全部旧编号返回原任务，新旧混合拒绝。失败逐条核对，不自动补发。

## 迁移边界

迁移包不包含账号、会话、任务、结果、手填余额、限免确认、探索开关或价格档案自动选用授权。可选 policy.json 仅在没有本地设置时导入。机器间不共享计数或去重记录，不要在新机重发旧任务。客户端名称用于记录来源，不是安全隔离。只接入受信任的本机程序，不开放到局域网或公网。
