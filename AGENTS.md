<!-- ai-hub:begin -->
## AI Hub 调度

主控由用户在调度策略中指定，默认 Codex，可选豆包或 WorkBuddy 的指定模型。Grok 只作执行端。先核对 hub_status 的 canDelegate、config.controller 和 config.controllerModel，不匹配时不派单，禁止自行改身份或切换主控。主控 Agent 处理有一定工作量的公开文本翻译、校对、摘要、待办提取或虚构测试数据时，即使用户没有点名 AI Hub，也主动判断是否值得分出一个小任务。先读本项目的 `.agents/skills/ai-hub/SKILL.md`，管理器自身仓库使用 `skills/ai-hub/SKILL.md`。如未接入、任务很短、没有明确授权或不便独立核验，直接本地完成。

只在已有用户授权、项目规则允许、输入适合发给对应平台且费用范围清楚时派单。此规则本身不授予外发权限。禁止外发私有代码、对话、账号、内部文件或客户数据。工作 Agent 不得继续转派。方案、架构、视觉、核心逻辑、最终验收始终由当前主控负责。

先查询 hub_status（优先 compact=true）和 hub_preview，结合对应模型与任务类型的近 30 天采用记录判断。仅发送必要原文并绑定预览的执行端和模型，不自动重发。独立核验后再用 hub_review 记录直接采用、修改后用或未采用；返回成功不代表采用。不得为用完额度制造任务。
<!-- ai-hub:end -->
