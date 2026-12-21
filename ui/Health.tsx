import React, { useEffect, useState } from "react";
import {
  Activity, ArrowUpRight, CheckCircle2, ChevronRight, CircleAlert, CircleDashed,
  Clipboard, Database, HeartPulse, LoaderCircle, PlugZap, ShieldCheck,
} from "lucide-react";
import "./health.css";

export function accessLabel(id, p, lead = false) {
  if (lead && (id === "codex" || p.online)) return "主控";
  if (!p.checked) return "检测中";
  if (!p.online) return id === "codex" ? "无快照" : "未连接";
  if (id === "codex") return "本机统计";
  if (p.autoReady) return "可自动";
  if ((id === "workbuddy" || id === "antigravity") && !p.verified) return "待验证";
  return p.manualReady ? "仅指定" : "受限";
}

export function HealthStrip({ d, go }) {
  const risk = d.providers.grok.billing === "unlimited" && d.config.enabled.grok;
  const strict = d.config.pricing.strict;
  const free = d.config.pricing.budget === "free";
  return (
    <div className="health-strip">
      <button onClick={() => go(8)}>
        <HeartPulse size={18} /> 系统健康 <small>v{d.version} · 策略 #{d.config.version}</small>
        <ChevronRight size={15} />
      </button>
      <button className={risk && !strict && !free ? "caution" : ""} onClick={() => go(6)}>
        {risk && !strict && !free ? <CircleAlert size={15} /> : <ShieldCheck size={15} />}
        {free ? "仅免费" : strict ? "严格费用保护已开启" : risk ? "Grok 超额计费不限额" : "查看费用保护"}
        <ChevronRight size={14} />
      </button>
    </div>
  );
}

const dates = (s) => new Date(s * 1000).toLocaleString("zh-CN", {hour12:false});
const registrations = {
  ready: "路径及参数一致", custom: "其他路径或自定义参数", stale: "注册路径已失效",
  disabled: "用户已停用", unknown: "未注册或无法读取 CLI",
};
const sources = {
  match: "与本机源码一致", packaged: "运行包 · 无本机源码",
  changed: "本机源码已变化，请重新构建", incomplete: "构建文件不完整",
};

function CheckRow({ title, state, children }) {
  const Icon = state === null ? CircleDashed : state ? CheckCircle2 : CircleAlert;
  return (
    <div className="check-row">
      <Icon size={16} className={state === null ? "pending-icon" : state ? "green" : "caution"} />
      <span>{title}</span><strong>{children}</strong>
    </div>
  );
}

function Command({ file, label, info, report, args = "" }) {
  const path = info.exe.slice(0, info.exe.lastIndexOf("\\") + 1) + file;
  const cmd = "& '" + path.replaceAll("'", "''") + "'" + args;
  return (
    <button type="button" className="copy-action" title={cmd} onClick={async () => {
      try { await navigator.clipboard.writeText(cmd); report("已复制，请在 PowerShell 运行"); }
      catch { window.prompt("复制以下 PowerShell 命令", cmd); }
    }}><Clipboard size={14} />{label}</button>
  );
}

export function Health({ d, api, names, Logo, go, report, load }) {
  const [h, set] = useState(null), [error, fail] = useState(""), [pending, wait] = useState(false);
  const [nonce, change] = useState(0);
  const [account, setAccount] = useState(null);
  const [checkingAccount, setCheckingAccount] = useState(false);
  useEffect(() => {
    let live = true;
    wait(true);
    api("health").then(v => {
      if (live) { set(v); fail(""); }
    }).catch(e => { if (live) fail(e.message); })
      .finally(() => { if (live) wait(false); });
    return () => { live = false; };
  }, [nonce, d.config.version, d.updated, d.busy]);
  const busy = pending || checkingAccount || d.syncing || d.busy;
  const run = async () => {
    wait(true);
    if (h?.system.codebuddyCli) {
      setCheckingAccount(true);
      api("account").then(setAccount).catch(() => setAccount({hasAccount:null}))
        .finally(() => setCheckingAccount(false));
    }
    try { await api("refresh"); await load(); change(x => x + 1); }
    catch (e) { fail(e.message); wait(false); }
  };
  const e = h?.efficiency;
  const workerIds = ["grok", "doubao", "workbuddy", "antigravity"].filter(id => id !== d.controller);
  const strict = d.config.pricing.strict;
  const props = { info:h, report };
  return (
    <div className="health-view">
      <section className="panel check-head">
        <span className="pulse-block"><HeartPulse size={25} /></span>
        <div>
          <h2>{names[d.controller]} 主控 · v{d.version}</h2>
          <small>{d.syncing ? "正在同步模型与用量" : h ? "检查于 " + dates(h.checked) : "正在读取本机状态"} · 不发起推理</small>
        </div>
        <button className="primary" onClick={run} disabled={busy}>
          {busy ? <LoaderCircle className="health-spin" /> : <Activity />}
          {busy ? d.busy ? "执行端忙碌" : "检查中" : "一键检查"}
        </button>
      </section>
      {error && <p role="alert" className="notice warn">检查失败，之前的数据可能已过期。{error}</p>}
      {h && <>
        <div className="health-grid">
          <section className="panel check-panel">
            <h2><Database />本机环境</h2>
            <CheckRow title="运行版本" state={h.source === "packaged" ? null : h.source === "match"}>{sources[h.source]}</CheckRow>
            <CheckRow title="数据库" state={h.dbOk}>{h.dbOk ? "完整性检查通过" : "异常，请先备份"}</CheckRow>
            <CheckRow title={"策略 #" + h.policyVersion} state={h.settingsMatch && h.policyVersion === d.config.version}>
              {h.settingsMatch && h.policyVersion === d.config.version ? "存盘与运行中一致" : "请重新检查"}
            </CheckRow>
            <CheckRow title="工程归档" state={h.system.node}>{h.system.node ? "已找到 Node.js" : "未找到 Node.js"}</CheckRow>
          </section>
          <section className="panel check-panel">
            <h2><PlugZap />主控接入 <button className="link" onClick={() => go(5)}>接入配置<ArrowUpRight /></button></h2>
            <CheckRow title="Codex MCP" state={h.registration==="ready" || (d.controller==="codex" ? false : null)}>{registrations[h.registration]}</CheckRow>
            <CheckRow title="主控工具调用" state={d.lastMcp ? true : null}>{d.lastMcp ? dates(d.lastMcp) : "启动后尚未收到"}</CheckRow>
            <CheckRow title="派单权限" state={h.canDelegate}>{h.canDelegate ? "仅允许 " + names[d.controller] + " 主控派单" : d.config.mcp ? "检查主控模型" : "已关闭"}</CheckRow>
            {d.config.controllerModel && <CheckRow title="主控模型" state={null}>{d.config.controllerModel}</CheckRow>}
            <small>仅记录匹配当前主控的 MCP 调用，CLI 自检不计入。{d.controller === "codex" ? "无法据此判断每个聊天窗口是否已加载。" : "Codex 当前仅可查询。切换主控不会启动或迁移会话。"}</small>
          </section>
        </div>
        <section className="panel check-panel">
          <h2><ShieldCheck />执行端检查 <button className="link" onClick={() => go(6)}>{strict ? "严格保护已开启" : "费用保护"}<ArrowUpRight /></button></h2>
          <div className="health-node labels"><span>执行端</span><span>本机接入</span><span>指定派单</span><span>自动候选</span><span>当前提示</span></div>
          {workerIds.map(id => {
            const p = d.providers[id];
            const installed = h.system[id === "workbuddy" ? "codebuddyCli" : id + "Cli"];
            const risk = id === "grok" && p.billing === "unlimited";
            const agy = id === "antigravity";
            const pendingVerification = (id === "workbuddy" || agy) && !p.verified;
            const note = !installed ? "请安装官方 CLI" : !p.checked ? "等待检测" : !p.online ? p.issue || "请检查授权与网络"
              : !d.config.enabled[id] ? "已关闭执行权限" : risk ? (strict ? "严格模式已拦截超额风险" : "超额计费不限额")
              : p.calls >= d.config.caps[id] || d.today >= d.config.daily ? "已达今日上限"
              : agy && p.left == null ? "共享周额度未知"
              : agy && p.left <= d.config.reserve ? "已达共享周额度保护线"
              : agy && p.manualOnly ? "仅手动派单，禁用额外 AI 积分"
              : pendingVerification ? "默认模型待授权调用验证"
              : agy ? (p.autoReady ? "共享周额度，禁用额外 AI 积分" : "检查策略与可用额度")
              : !p.manualReady && strict ? "检查估价和积分上限" : !p.autoReady ? "检查策略与可用额度" : "目录内 " + p.models.length + " 个模型";
            const auth = !installed ? "缺少 CLI" : !p.online ? "待连接" :
              agy ? (p.verified ? "有成功记录" : "已登录，待验证") :
              id !== "workbuddy" ? "授权已核验" : account?.hasAccount ? "有登录记录" : p.verified ? "有成功记录" : "仅读到目录";
            return <div className="health-node" key={id}>
              <b><Logo id={id} size={19} />{names[id]}</b>
              <span>{auth}</span>
              <span className={p.manualReady ? "green" : ""}>{p.manualReady ? "可指定" : "受限"}</span>
              <span className={p.autoReady ? "green" : ""}>{p.autoReady ? "可参与" : "未参与"}</span>
              <span className={risk || pendingVerification || !p.online ? "caution" : ""}>{note}</span>
            </div>;
          })}
          <small>按当前摘要策略判断，指定派单按已确认本次使用计算。实际发送前仍会复查。</small>
          {h.system.codebuddyCli && <small>WorkBuddy 登录记录 · {checkingAccount ? "检查中" : !account ? "点「一键检查」读取本机账号状态" :
            (account.hasAccount == null ? "无法确认" : account.hasAccount ? "已检测到本机账号，模型仍需单独验证" : "暂无，请先登录 CodeBuddy CLI") +
            (account.checked ? " · " + dates(account.checked) : "")}</small>}
        </section>
        <section className="panel check-panel">
          <h2><Activity />协作效果 <small>近 30 天 · Agent 派单</small>
            <button className="link" onClick={() => go(1)}>任务记录<ArrowUpRight /></button>
          </h2>
          <div className="health-metrics">
            {[
              ["已完成 / 已结束", e.done + " / " + e.finished],
              ["已采用 / 已评价", (e.accepted + e.edited) + " / " + e.reviewed],
              ["修改后采用", e.edited],
              ["完成任务平均耗时", e.meanMs == null ? "—" : (e.meanMs / 1000).toFixed(1) + " 秒"],
              ["执行端已报 Tokens", e.tokens == null ? "未知" : e.tokens.toLocaleString()],
            ].map(([label, value]) => <div key={label}><small>{label}</small><b>{value}</b></div>)}
          </div>
          <small>失败 {e.failed} 次，{e.reported} 项有用量数据。未评价任务不计入采用率，执行端用量不能直接折算成主控节省量。</small>
        </section>
        <section className="panel check-panel maint">
          <h2>本机维护</h2>
          <code>{h.exe}</code>
          <small>保留当前策略，维护命令需在本机 PowerShell 运行。更新会先构建、测试并备份，服务空闲时切换。升级后请重启使用旧版的 MCP 客户端。</small>
          <div>
            {h.repair && <Command {...props} label="复制 MCP 检查与修复命令" file="Repair-MCP.cmd" />}
            {h.update && <>
              <Command {...props} label="复制版本检查命令" file="Update.cmd" args=" -Check" />
              <Command {...props} label="复制更新命令" file="Update.cmd" />
              <Command {...props} label="复制本地构建命令" file="Update.cmd" args=" -Local" />
              <Command {...props} label="复制回滚命令" file="Update.cmd" args=" -Rollback" />
            </>}
          </div>
        </section>
      </>}
    </div>
  );
}
