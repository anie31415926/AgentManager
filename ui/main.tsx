import React, { useEffect, useState, useRef } from "react";
import { createRoot } from "react-dom/client";
import {
  LayoutDashboard,
  Workflow,
  SlidersHorizontal,
  History,
  Boxes,
  Plus,
  RefreshCw,
  X,
  ArrowRight,
  ChevronRight,
  Clock3,
  Check,
  CheckCircle2,
  Copy,
  Trash2,
  ShieldCheck,
  Menu,
  Server,
  LockKeyhole,
  Database,
  CircleAlert,
  Send,
  LoaderCircle,
  Activity,
  FileText,
  Plug,
  Inbox,
  ArrowLeft,
  Search,
  Star,
  Code2,
  Settings2,
  Wallet,
  ChartNoAxesColumn,
  HeartPulse,
} from "lucide-react";
import "./ui.css";
import { Health, HealthStrip, accessLabel } from "./Health";

const names = {
  codex: "Codex",
  grok: "Grok",
  doubao: "豆包",
  workbuddy: "WorkBuddy",
  antigravity: "Antigravity",
};
const ids = Object.keys(names),
  workers = ids.slice(1);
const leadId = (d) => d.config.controller;
const controllers = ["codex", "doubao", "workbuddy"];
const leadLabel = (id, model) => names[id] + (model ? " · " + model : "");
const windowName = (minutes) =>
  minutes === 300 ? "5 小时" : minutes === 10080 ? "7 天" : "";
const nav = [
  ["资源总览", LayoutDashboard],
  ["任务记录", History],
  ["调度策略", Workflow],
  ["模型管理", Boxes],
  ["用量分析", Activity],
  ["Agent 接入", Plug],
  ["成本调度", Wallet],
  ["团队评分", ChartNoAxesColumn],
  ["系统健康", HeartPulse],
];
const kinds = {
  summary: "文本摘要",
  extract: "信息提取",
  proof: "文字校对",
  translate: "文本翻译",
  tests: "编写单元测试",
  annotate: "补充代码注释",
  fixtures: "生成测试数据",
};
const engineering = (kind) => ["tests", "annotate", "fixtures"].includes(kind);
const verdicts = {
  unrated: "未评价",
  accepted: "直接采用",
  edited: "修改后用",
  rejected: "未采用",
};
const taskState = (j) =>
  verdicts[j.verdict] ||
  (engineering(j.kind) && j.state === "done" ? "待审查" : states[j.state]);
const strength = {
  low: "低",
  medium: "中",
  high: "高",
  xhigh: "超高",
  max: "最高",
};
const models = (d, id) => d.providers[id]?.models || [];
const modelLabel = (d, id, m = d.config.models[id]) =>
  models(d, id).find((item) => item.id === m)?.name || m || "未指定";
const states = { running: "执行中", done: "已完成", failed: "失败" };
const modes = {
  daily: "积分优先",
  expiry: "临期优先",
  balance: "余额优先",
  manual: "逐单指定",
};
const descriptions = {
  codex: "Codex Desktop · 本地统计",
  grok: "Grok CLI · Premium",
  doubao: "Doubao CLI · 官方客户端",
  workbuddy: "CodeBuddy Code · 官方 CLI",
  antigravity: "Antigravity CLI · agy",
};
const formatter = new Intl.DateTimeFormat("zh-CN", {
  month: "2-digit",
  day: "2-digit",
  hour: "2-digit",
  minute: "2-digit",
  hour12: false,
});
const fmt = (s) => (s ? formatter.format(new Date(s * 1000)) : "暂无记录");
const time = (s) =>
  s ? new Date(s * 1000).toTimeString().slice(0, 8) : "尚未同步";
const countdown = (s) => {
  const m = Math.ceil((s - Date.now() / 1000) / 60);
  return m <= 0
    ? "待更新"
    : (m >= 1440 ? Math.floor(m / 1440) + " 天 " : "") +
        (m >= 60 ? Math.floor((m % 1440) / 60) + " 小时" : m + " 分钟") +
        "后重置";
};
const digit = (n) =>
  n >= 1e6
    ? (n / 1e6).toFixed(2) + "M"
    : n >= 1e3
      ? (n / 1e3).toFixed(1) + "K"
      : n;
const localDate = (s) =>
  new Date(s * 1000 - new Date().getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 16);
const api = async (path, body = {}) => {
  const r = await fetch("/api/" + path, {
    method: "POST",
    headers: { "Content-Type": "application/json", "X-AI-Hub": "local" },
    body: JSON.stringify(body),
  });
  const v = await r.json();
  if (!r.ok) throw Error(v.error || "服务请求失败");
  return v;
};
const Logo = ({ id, size = 24 }) => (
  <img alt="" src={"/" + id + ".svg"} width={size} height={size} />
);
function Status({ id, p, lead = false }) {
  const label = accessLabel(id,p,lead);
  return (
    <span className={"status " + (lead ? "blue" : p.autoReady ? "green" : p.online && id !== "codex" ? "caution" : "")}>
      <i />
      {label}
    </span>
  );
}
function Button({ icon: Icon, label, onClick, disabled = false, cls = "" }) {
  return (
    <button
      className={"icon " + cls}
      title={label}
      aria-label={label}
      onClick={onClick}
      disabled={disabled}
    >
      <Icon size={17} />
    </button>
  );
}
function Switch({ label, value, onChange, disabled = false }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={value}
      aria-label={label}
      disabled={disabled}
      className={"switch " + (value ? "on" : "")}
      onClick={() => onChange(!value)}
    >
      <i />
    </button>
  );
}
function Modal({ title, children, close }) {
  const ref = useRef(null);
  useEffect(() => {
    const d = ref.current;
    d.showModal();
    return () => d.close();
  }, []);
  return (
    <dialog
      ref={ref}
      onCancel={close}
      onClick={(e) => {
        if (e.target === ref.current) close();
      }}
    >
      <div>
        <header>
          <h2>{title}</h2>
          <Button icon={X} label="关闭" onClick={close} />
        </header>
        {children}
      </div>
    </dialog>
  );
}
function Stat({ id, d, open }) {
  const p = d.providers[id],
    codex = id === "codex",
    lead = id === leadId(d),
    quota = p.left != null,
    cap = d.config.caps[id];
  const pct = quota
    ? p.left
    : codex
      ? (100 * (p.cached || 0)) / (p.tokens || 1)
      : (p.calls / cap) * 100;
  const label = quota
    ? p.stale
      ? "上次剩余额度"
      : p.manual
        ? "手填剩余额度"
        : p.windowMinutes === 300
          ? "5 小时剩余额度"
          : p.windowMinutes === 10080 || p.period === "weekly"
            ? "7 天剩余额度"
            : "剩余额度"
    : codex
      ? "最近会话 Tokens"
      : "今日派单 / 上限";
  const note = p.stale
    ? fmt(p.stale) + " 快照"
    : quota
      ? countdown(p.reset)
      : codex
        ? p.tokens
          ? "含缓存 " + digit(p.cached || 0) + " Tokens"
          : "暂无会话用量"
        : !p.online
          ? id === "workbuddy"
            ? p.issue || "未检测到 CodeBuddy CLI"
            : "等待额度核验"
          : id === "workbuddy" && p.creditsToday != null
            ? "今日派单消耗 " + Number(p.creditsToday.toFixed(5)) + " 积分"
            : "订阅额度未提供";
  return (
    <button
      className={"stat " + id}
      onClick={open}
      title={"查看 " + names[id] + " 详情"}
    >
      <div className="split">
        <span className="brand">
          <Logo id={id} size={28} />
          {names[id]}
        </span>
        <Status id={id} p={p} lead={lead} />
      </div>
      <div className="defaultLine">
        {lead
          ? d.config.controllerModel || "方案 · 视觉 · 验收"
          : codex
            ? "本地会话统计"
            : modelLabel(d, id)}
      </div>
      <div className="metricLabel">{label}</div>
      <div className="metric">
        {quota ? (
          <>
            {p.left.toFixed(1)}
            <span>%</span>
          </>
        ) : codex ? (
          p.tokens == null ? (
            "--"
          ) : (
            digit(p.tokens)
          )
        ) : (
          <>
            {p.calls}
            <small> / {cap} 次</small>
          </>
        )}
      </div>
      <div
        className="meter"
        title={codex && !quota ? "缓存占比 " + pct.toFixed(1) + "%" : label}
      >
        <div style={{ width: Math.min(pct, 100) + "%" }} />
      </div>
      <div className="note">
        {codex && !quota ? (
          <Database />
        ) : quota ? (
          <Clock3 />
        ) : p.online ? (
          <CircleAlert />
        ) : (
          <Plug />
        )}
        {note}
      </div>
    </button>
  );
}
function Circuit({ d, edit, go }) {
  const lead = leadId(d),
    targets = workers.filter((id) => id !== lead),
    online = !!d.providers[lead]?.online;
  return (
    <section className="panel circuit">
      <div className="sectionTitle">
        <h2>调度关系</h2>
        <button className="link" onClick={go}>
          权限管理 <ChevronRight />
        </button>
      </div>
      <div className="gridbg">
        <div className="net">
          <svg
            viewBox="0 0 1000 260"
            preserveAspectRatio="none"
            className="wires"
          >
            <path d="M140 130 H465" className="wire hot" />
            {targets.map((id, i) => (
              <path
                key={id}
                className={
                  "wire " +
                  (d.auto === id
                    ? "hot"
                    : d.providers[id].autoReady
                      ? "available"
                      : "")
                }
                d={`M465 130 H550 C640 130 575 ${28 + (204 * i) / (targets.length - 1)} 670 ${28 + (204 * i) / (targets.length - 1)} H875`}
              />
            ))}
          </svg>
          <button
            className={"node lead " + lead}
            title={leadLabel(lead, d.config.controllerModel)}
            onClick={() => edit(lead)}
          >
            <Logo id={lead} size={30} />
            <div>
              {names[lead]}
              <small>{online ? "主控" : "主控 · 离线"}</small>
            </div>
          </button>
          <button className="core" onClick={go} title="编辑调度策略">
            <Logo id="hub" size={42} />
            <b>AI Hub</b>
          </button>
          <div className="ends">
            {targets.map((id) => (
              <button
                key={id}
                className={"node end " + (d.auto === id ? "active" : "")}
                onClick={() => edit(id)}
              >
                <Logo id={id} size={21} />
                {names[id]}
                <small>
                  {d.auto === id ? "优先" : !d.config.enabled[id] ? "关闭" : accessLabel(id,d.providers[id])}
                </small>
              </button>
            ))}
          </div>
        </div>
      </div>
      <div className="netfoot">
        <span>
          <ShieldCheck />
          单向派单
        </span>
        <span>
          <LockKeyhole />
          禁止转派
        </span>
        <span>
          <CheckCircle2 />
          主控验收
        </span>
      </div>
    </section>
  );
}
function Preference({ config, change, busy }) {
  const manual = config.mode === "manual",
    free = config.pricing.budget === "free";
  return (
    <label className="split preference">
      <span>优先执行端</span>
      <div className="brand">
        {config.preferred && !manual && !free && (
          <Logo id={config.preferred} size={18} />
        )}
        <select
          aria-label="优先执行端"
          value={manual || free ? "paused" : config.preferred || ""}
          disabled={busy || manual || free}
          onChange={(e) => {
            const preferred = e.target.value || null;
            change({
              ...config,
              preferred,
              antigravityAuto: preferred === "antigravity" || config.antigravityAuto,
            });
          }}
        >
          {(manual || free) && (
            <option value="paused">
              {manual ? "逐单指定中" : "仅免费生效中"}
            </option>
          )}
          <option value="">不指定</option>
          {workers.map((id) => (
            <option key={id} value={id} disabled={config.controller === id}>
              {names[id]}
              {config.controller === id
                ? " · 主控暂停"
                : config.enabled[id]
                  ? ""
                  : " · 已关闭"}
            </option>
          ))}
        </select>
      </div>
    </label>
  );
}
function Quick({ d, save, go }) {
  const c = d.config;
  return (
    <section className="panel quick">
      <div className="sectionTitle">
        <h2>调度策略</h2>
        <Button icon={SlidersHorizontal} label="详细策略" onClick={go} />
      </div>
      <div className="quickbody">
        <div className="modes">
          {Object.entries(modes).map(([key, name]) => (
            <button
              key={key}
              disabled={d.busy}
              className={key === c.mode ? "picked" : ""}
              onClick={() => save({ ...c, mode: key })}
            >
              {name}
            </button>
          ))}
        </div>
        <Preference config={c} change={save} busy={d.busy} />
        <div className="split">
          <span>摘要预览 · {tiers[c.pricing.budget]}</span>
          <b className="brand">
            {d.auto ? (
              <>
                <Logo id={d.auto} size={19} />
                {names[d.auto]}
              </>
            ) : c.mode === "manual" ? (
              "逐单指定"
            ) : (
              "暂无"
            )}
          </b>
        </div>
        <div className="split">
          <span>额度保护线</span>
          <b>{c.reserve}%</b>
        </div>
        <div>
          <div className="split">
            <span>今日派单</span>
            <b>
              {d.today} <em>/ {c.daily} 次</em>
            </b>
          </div>
          <div className="meter solid">
            <div
              style={{ width: Math.min(100, (d.today / c.daily) * 100) + "%" }}
            />
          </div>
        </div>
        <div className="split">
          <span>Agent 派单权限</span>
          <Switch
            label="Agent 派单权限"
            disabled={d.busy}
            value={c.mcp}
            onChange={(mcp) => save({ ...c, mcp })}
          />
        </div>
      </div>
    </section>
  );
}
const events = { preview: "仅预览", dispatch: "已派单", local: "本地处理" };
function DecisionLog({ d, view }) {
  const [data, setData] = useState(null),
    [error, fail] = useState(""),
    [filter, setFilter] = useState(""),
    [limit, more] = useState(12);
  useEffect(() => {
    let current = true;
    api("activity")
      .then((rows) => {
        if (current) {
          setData(rows);
          fail("");
        }
      })
      .catch((e) => {
        if (current) fail(e.message);
      });
    return () => {
      current = false;
    };
  }, [d]);
  const rows = (data || []).filter((r) => !filter || r.event === filter);
  return (
    <section className="panel">
      <div className="sectionTitle">
        <h2>Agent 调度</h2>
        <div className="filters">
          <select
            aria-label="调度动作"
            value={filter}
            onChange={(e) => {
              setFilter(e.target.value);
              more(12);
            }}
          >
            <option value="">全部动作</option>
            {Object.entries(events).map(([value, label]) => (
              <option key={value} value={value}>
                {label}
              </option>
            ))}
          </select>
        </div>
      </div>
      {error ? (
        <p className="notice warn">{error}</p>
      ) : !data ? (
        <div className="empty">
          <LoaderCircle className="spin" />
        </div>
      ) : !rows.length ? (
        <div className="empty">
          <Inbox />
          暂无调度记录
        </div>
      ) : (
        rows.slice(0, limit).map((r, i) => {
          const job = r.job && d.jobs.find((j) => j.id === r.job);
          return (
            <div className="decisionRow" key={i}>
              <div>
                <span
                  className={
                    "status " +
                    (r.event === "dispatch"
                      ? "green"
                      : r.event === "preview"
                        ? "blue"
                        : "")
                  }
                >
                  {events[r.event]}
                </span>
                <small>{fmt(r.at)}</small>
              </div>
              <div>
                <b>{kinds[r.kind]}</b>
                <small>
                  {names[r.controller]}
                  {r.worker && " → " + names[r.worker]}
                </small>
              </div>
              <div className="decisionDetail">
                {r.model && <b>{r.model}</b>}
                <small>{r.reason}</small>
              </div>
              {r.job &&
                (job ? (
                  <button className="link" onClick={() => view(job)}>
                    #{r.job} · {states[r.state]}
                    <ChevronRight size={15} />
                  </button>
                ) : (
                  <small>
                    #{r.job} · {states[r.state]}
                  </small>
                ))}
            </div>
          );
        })
      )}
      {rows.length > limit && (
        <div className="pager">
          <button className="link" onClick={() => more(limit + 12)}>
            更多记录 <ChevronRight size={15} />
          </button>
        </div>
      )}
    </section>
  );
}

function TaskRecords({ d, view }) {
  const [decisions, showDecisions] = useState(false);
  return (
    <>
      <div className="modes recordModes" role="group" aria-label="任务视图">
        {["派单明细", "调度决策"].map((label, i) => (
          <button
            key={label}
            aria-pressed={decisions === !!i}
            className={decisions === !!i ? "picked" : ""}
            onClick={() => showDecisions(!!i)}
          >
            {label}
          </button>
        ))}
      </div>
      {decisions ? (
        <DecisionLog d={d} view={view} />
      ) : (
        <HistoryView d={d} all view={view} />
      )}
    </>
  );
}
function HistoryView({ d, all = false, go, view }) {
  const [filter, setFilter] = useState(""),
    [status, setStatus] = useState(""),
    [page, setPage] = useState(0);
  let jobs = d.jobs.filter(
    (j) => (!filter || j.worker === filter) && (!status || status === j.state),
  );
  let visible = all ? jobs.slice(page * 12, page * 12 + 12) : jobs.slice(0, 5);
  return (
    <section className="panel history">
      <div className="sectionTitle">
        <h2>{all ? "派单明细" : "最近任务"}</h2>
        {all ? (
          <div className="filters">
            <select
              aria-label="执行端"
              value={filter}
              onChange={(e) => {
                setFilter(e.target.value);
                setPage(0);
              }}
            >
              <option value="">所有执行端</option>
              {workers.map((id) => (
                <option key={id} value={id}>
                  {names[id]}
                </option>
              ))}
            </select>
            <select
              aria-label="状态"
              value={status}
              onChange={(e) => {
                setStatus(e.target.value);
                setPage(0);
              }}
            >
              <option value="">所有状态</option>
              {Object.keys(states).map((id) => (
                <option key={id} value={id}>
                  {states[id]}
                </option>
              ))}
            </select>
          </div>
        ) : (
          <button className="link" onClick={go}>
            全部记录 <ChevronRight />
          </button>
        )}
      </div>
      <div className="tablewrap">
        <table>
          <thead>
            <tr>
              {[
                "任务类型",
                "来源",
                "执行端",
                "状态",
                "耗时",
                "派单时间",
                "",
              ].map((x) => (
                <th key={x}>{x}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {visible.map((j) => (
              <tr
                key={j.id}
                onClick={() => view(j)}
                tabIndex={0}
                onKeyDown={(e) => {
                  if (e.key === "Enter") view(j);
                }}
              >
                <td>
                  <span className="brand">
                    {engineering(j.kind) ? (
                      <Code2 size={15} />
                    ) : (
                      <FileText size={15} />
                    )}
                    {kinds[j.kind]}
                  </span>
                </td>
                <td>
                  <span className="jobOrigin" title={j.origin}>
                    {j.origin === "Web" ? "工作台" : j.origin}
                  </span>
                </td>
                <td>
                  <span className="brand">
                    <Logo id={j.worker} size={18} />
                    <span>
                      {names[j.worker]}
                      {j.label && (
                        <small className="jobmodel" title={j.model}>
                          {j.label}
                        </small>
                      )}
                    </span>
                  </span>
                </td>
                <td>
                  <span
                    className={
                      "state " +
                      (j.verdict === "rejected"
                        ? "failed"
                        : j.verdict === "edited"
                          ? "blue"
                          : j.state)
                    }
                  >
                    <i />
                    {taskState(j)}
                  </span>
                </td>
                <td>
                  {j.elapsed ? (j.elapsed / 1000).toFixed(1) + " s" : "--"}
                </td>
                <td>{fmt(j.at)}</td>
                <td>
                  <ChevronRight size={16} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {!visible.length && (
        <div className="empty">
          <Inbox />
          暂无任务记录
        </div>
      )}
      {all && (
        <div className="pager">
          共 {jobs.length} 条{" "}
          <Button
            icon={ArrowLeft}
            label="上一页"
            disabled={!page}
            onClick={() => setPage(page - 1)}
          />
          {page + 1}
          <Button
            icon={ArrowRight}
            label="下一页"
            disabled={(page + 1) * 12 >= jobs.length}
            onClick={() => setPage(page + 1)}
          />
        </div>
      )}
    </section>
  );
}
function ModelInfo({ id, d, close, save }) {
  const p = d.providers[id],
    c = d.config,
    m = c.manual[id];
  const [left, setLeft] = useState(m?.left ?? ""),
    [date, setDate] = useState(m ? localDate(m.reset) : ""),
    [once, setOnce] = useState(!!m?.auto_once);
  const editable = ["doubao", "workbuddy"].includes(id);
  const [cap, setCap] = useState(c.caps[id] || 10);
  const [model, setModel] = useState(c.models[id]);
  const rows = [
    ["接入方式", descriptions[id]],
    ["最近检查", fmt(p.checked)],
    [
      "职责",
      id === leadId(d)
        ? "方案、视觉、拆解与验收"
        : id === "codex"
          ? "本地用量，当前未担任主控"
          : "文本与工程候选，不可转派",
    ],
    [
      id === "codex" && windowName(p.windowMinutes)
        ? windowName(p.windowMinutes) + "剩余"
        : "订阅剩余",
      p.left == null
        ? "未提供"
        : p.left.toFixed(2) + "%" + (p.manual ? "（手填）" : ""),
    ],
  ];
  if (id === leadId(d) && c.controllerModel)
    rows.push(["主控模型", c.controllerModel]);
  if (id === "codex" && p.quotaSample)
    rows.push(["额度快照", fmt(new Date(p.quotaSample).getTime() / 1000)]);
  if (id === "codex" && p.windows) {
    for (const key of ["primary", "secondary"]) {
      const w = p.windows[key];
      if (!w || w.minutes === p.windowMinutes) continue;
      rows.push([
        windowName(w.minutes) + "剩余",
        Number(w.left).toFixed(2) + "%",
      ]);
    }
  }
  if (p.reset) rows.push(["额度重置", fmt(p.reset)]);
  if (id === "workbuddy")
    rows.push([
      "今日已上报消耗",
      p.creditsToday == null
        ? "未提供"
        : Number(p.creditsToday.toFixed(5)) + " 积分",
    ]);
  if (id === "codex" && p.tokens)
    rows.push(
      ["最近会话累计", p.tokens.toLocaleString() + " Tokens"],
      ["其中缓存输入", (p.cached || 0).toLocaleString() + " Tokens"],
      ["快照时间", fmt(new Date(p.sample).getTime() / 1000)],
    );
  if (id === "grok")
    rows.push(
      ["超额计费", p.billing === "unlimited" ? "不限额" : p.billing || "未知"],
      [
        "已产生额外费用",
        p.cost == null ? "未知" : "$" + (p.cost / 100).toFixed(2),
      ],
    );
  async function apply(remove = false) {
    const manual = { ...c.manual };
    if (remove || left === "") delete manual[id];
    else
      manual[id] = {
        left: +left,
        reset: new Date(date).getTime() / 1000,
        auto_once: once,
      };
    if (
      await save({
        ...c,
        manual,
        models: { ...c.models, [id]: model },
        caps: { ...c.caps, [id]: +cap },
      })
    )
      close();
  }
  return (
    <Modal title={names[id] + " · 接入详情"} close={close}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          apply();
        }}
      >
        <div className="formbody">
          <div className="details">
            {rows.map(([k, v]) => (
              <div key={k} className="split">
                <span>{k}</span>
                <b>{v}</b>
              </div>
            ))}
          </div>
          {id !== "codex" && (
            <ModelSelect
              d={d}
              id={id}
              label="默认模型"
              value={model}
              change={setModel}
            />
          )}
          {id === "workbuddy" && (
            <p className="notice">
              {!p.online
                ? "未读取到 CodeBuddy CLI 模型目录"
                : p.verified
                  ? "默认模型最近一次调用成功"
                  : "默认模型待验证，需指定该模型完成一次获授权的任务。已确认的限免模型单独判断"}
              。调用可扣除通用积分，已上报消耗不代表账户余额。
            </p>
          )}
          {id === "antigravity" && (
            <p className="notice">
              {!p.online
                ? "未连接：请检查 agy 安装和登录状态。"
                : p.left == null
                  ? "无法核验共享额度，派单暂停。"
                  : p.verified
                    ? "默认模型最近一次调用成功。"
                    : "模型目录与额度可读不代表当前地区或账号可调用。"}
              {p.manualOnly ? "仅手动派单" : "自动调度使用默认模型"}，禁用额外 AI 积分。
            </p>
          )}
          {id === "grok" && p.billing === "unlimited" && (
            <p className="notice warn">
              平台未设置超额消费上限。本地保护线不能保证单次请求不会跨过额度上限。
            </p>
          )}
          {id !== "codex" && (
            <label className="split">
              单日派单上限
              <input
                type="number"
                min="1"
                max="100"
                required
                value={cap}
                onChange={(e) => setCap(e.target.value)}
              />
            </label>
          )}
          {editable && (
            <>
              <div className="fields">
                <label>
                  手填剩余 (%)
                  <input
                    type="number"
                    placeholder="未提供"
                    min="0"
                    max="100"
                    step="0.01"
                    value={left}
                    onChange={(e) => setLeft(e.target.value)}
                  />
                </label>
                <label>
                  重置时间
                  <input
                    type="datetime-local"
                    min={localDate(Date.now() / 1000 + 60)}
                    required={left !== ""}
                    value={date}
                    onChange={(e) => setDate(e.target.value)}
                  />
                </label>
              </div>
              <label className="check">
                <input
                  type="checkbox"
                  disabled={left === ""}
                  checked={once && left !== ""}
                  onChange={(e) => setOnce(e.target.checked)}
                />
                允许使用手填额度自动派单一次，派单后清除
              </label>
            </>
          )}
        </div>
        <footer>
          {m && (
            <button type="button" onClick={() => apply(true)}>
              清除手填值
            </button>
          )}
          <button type="button" onClick={close}>
            关闭
          </button>
          {id !== "codex" && (
            <button className="primary" disabled={d.busy}>
              保存
            </button>
          )}
        </footer>
      </form>
    </Modal>
  );
}
const tiers = {
  free: "仅免费",
  economy: "经济",
  balanced: "均衡",
  quality: "质量",
};
const paidWorkers = ["doubao", "workbuddy"];
const freeModel = "hy4flash-free";
const points = (n) => (n == null ? "未知" : Number(n.toFixed(4)));
function TierSelect({ d, value, onChange, disabled = false }) {
  return (
    <label>
      成本档位
      <select
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(e.target.value)}
      >
        {Object.entries(tiers).map(([key, name]) => (
          <option
            key={key}
            value={key}
            disabled={d.config.pricing.budget === "free" && key !== "free"}
          >
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}
const sameRate = (a, b) =>
  a.worker === b.worker && a.model === b.model && a.effort === b.effort;
function RateEditor({ d, initial, rates, close, apply }) {
  const [r, set] = useState(
    initial || {
      worker: "doubao",
      model: d.providers.doubao.flash,
      effort: "",
      base: 0,
      multiplier: 1,
      allow: false,
      strengths: [],
    },
  );
  const change = (patch) => set({ ...r, ...patch });
  const model = models(d, r.worker).find((m) => m.id === r.model);
  const sample = d.costs.samples.find((x) => sameRate(r, x));
  const conflict = rates.some((x) => x !== initial && sameRate(r, x));
  return (
    <Modal title={initial ? "编辑价格档案" : "新增价格档案"} close={close}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (model && !conflict && r.model !== freeModel) apply(r);
        }}
      >
        <div className="formbody">
          <div className="dispatchFields">
            <label>
              平台
              <select
                value={r.worker}
                onChange={(e) => {
                  const worker = e.target.value;
                  change({
                    worker,
                    model: d.providers[worker].flash,
                    effort: "",
                    allow: false,
                    base: 0,
                    multiplier: 1,
                  });
                }}
              >
                {paidWorkers.map((id) => (
                  <option key={id} value={id}>
                    {names[id]}
                  </option>
                ))}
              </select>
            </label>
            <ModelSelect
              d={d}
              id={r.worker}
              label="模型"
              value={r.model}
              change={(model) => change({ model, effort: "", allow: false })}
            />
          </div>
          <small>{r.model}</small>
          {!!model?.efforts?.length && (
            <label>
              推理强度
              <select
                value={r.effort}
                onChange={(e) =>
                  change({ effort: e.target.value, allow: false })
                }
              >
                <option value="">模型默认</option>
                {model.efforts.map((k) => (
                  <option key={k} value={k}>
                    {strength[k]}
                  </option>
                ))}
              </select>
            </label>
          )}
          <div className="dispatchFields rates">
            <label>
              基准积分
              <input
                type="number"
                required
                min="0.0001"
                max="1000000"
                step="any"
                value={r.base || ""}
                onChange={(e) => change({ base: +e.target.value })}
              />
            </label>
            <label>
              消耗倍率
              <input
                type="number"
                required
                min="0.01"
                max="1000"
                step="any"
                value={r.multiplier || ""}
                onChange={(e) => change({ multiplier: +e.target.value })}
              />
            </label>
          </div>
          <div className="split">
            <b>每单预估 {points(r.base * r.multiplier)}</b>
            <small>30 天实扣均值 {points(sample?.mean)}</small>
          </div>
          <div>擅长任务</div>
          <div className="kindChecks">
            {Object.entries(kinds).map(([key, name]) => (
              <label className="check" key={key}>
                <input
                  type="checkbox"
                  checked={r.strengths.includes(key)}
                  onChange={(e) =>
                    change({
                      strengths: e.target.checked
                        ? [...r.strengths, key]
                        : r.strengths.filter((x) => x !== key),
                    })
                  }
                />
                {name}
              </label>
            ))}
          </div>
          <div className="split">
            授权均衡 / 质量档自动选用
            <Switch
              label="授权自动选用"
              value={r.allow}
              onChange={(allow) => change({ allow })}
            />
          </div>
          {r.allow && (
            <p className="notice warn">
              普通任务余额未知时也可使用此档案，可能扣除积分。
            </p>
          )}
          {conflict && (
            <p className="notice warn">已有相同模型及推理强度的档案</p>
          )}
          {r.model === freeModel && (
            <p className="notice warn">限免模型仅按活动截止时间校验</p>
          )}
        </div>
        <footer>
          <button type="button" onClick={close}>
            取消
          </button>
          <button
            className="primary"
            disabled={!model || conflict || r.model === freeModel}
          >
            <Check />
            确认档案
          </button>
        </footer>
      </form>
    </Modal>
  );
}
function Costs({ d, save }) {
  const [p, set] = useState(d.config.pricing),
    [editor, edit] = useState(null);
  useEffect(() => {
    set(d.config.pricing);
    edit(null);
  }, [d.config.version]);
  const change = (patch) => set({ ...p, ...patch });
  const dirty = JSON.stringify(p) !== JSON.stringify(d.config.pricing);
  const listed =
    d.providers.workbuddy.online &&
    models(d, "workbuddy").some((m) => m.id === freeModel);
  const status = !p.freeUntil
    ? "未确认"
    : p.freeUntil <= Date.now() / 1000 + 120
      ? "到期或即将到期"
      : !listed
        ? "目录不可用"
        : p.freeUntil !== d.config.pricing.freeUntil
          ? "待保存"
          : d.costs.freeActive
            ? "已确认"
            : "待同步";
  return (
    <>
      <form
        className="panel costs"
        onSubmit={(e) => {
          e.preventDefault();
          save({ ...d.config, pricing: p });
        }}
      >
        <div className={"sectionTitle" + (dirty ? " unsaved" : "")}>
          <h2>成本策略{dirty && <small> · 待保存</small>}</h2>
          <button className="primary" disabled={d.busy || !dirty}>
            <Check />
            保存策略
          </button>
        </div>
        <div className="strict-box">
          <div className="split">
            <b><ShieldCheck size={17} /> 严格费用保护</b>
            <Switch label="严格费用保护" value={!!p.strict} onChange={(strict) => change({ strict })} />
          </div>
          <small>开启后，Grok 须明确关闭超额计费。积分模型须有估价、单笔及每日上限，且当天没有未知账目。手动与自动派单都遵守，已确认限免单独判断。估价不能保证最终扣费。</small>
          {p.strict && !["off","disabled"].includes(d.providers.grok.billing) && <p className="strict-note">当前 Grok 超额计费未确认关闭，严格模式下将跳过 Grok。</p>}
          {p.strict && paidWorkers.some(id => !p.limits[id]?.daily || !p.limits[id]?.single) &&
            <p className="strict-note">未配齐两项上限的平台将暂停积分调用。请在下方设置积分预算。</p>}
        </div>
        <div className="costGrid">
          <section>
            <h3>默认档位</h3>
            <div className="modes">
              {Object.entries(tiers).map(([key, label]) => (
                <button
                  key={key}
                  type="button"
                  className={p.budget === key ? "picked" : ""}
                  aria-pressed={p.budget === key}
                  onClick={() => change({ budget: key })}
                >
                  {label}
                </button>
              ))}
            </div>
            <small>
              {
                {
                  free: "限免失效即停止，不切换收费模型",
                  economy:
                    d.config.preferred &&
                    d.config.preferred !== leadId(d) &&
                    d.config.mode !== "manual"
                      ? names[d.config.preferred] + " 优先，不可用时优先限免"
                      : "限免优先，其次为经济模型",
                  balanced: "综合成本、耗时与采用记录",
                  quality: "优先任务匹配度与采用记录",
                }[p.budget]
              }
            </small>
            <div className="split">
              低成本探索 · 约 10%
              <Switch
                label="低成本探索"
                value={p.explore}
                onChange={(explore) => change({ explore })}
              />
            </div>
          </section>
          <section>
            <div className="split">
              <h3 className="brand">
                <Logo id="workbuddy" size={20} />
                WorkBuddy 限免
              </h3>
              <b className={status === "已确认" ? "positive" : ""}>{status}</b>
            </div>
            <label>
              已核实的活动截止时间 · 本地时间
              <input
                type="datetime-local"
                disabled={!listed && !p.freeUntil}
                value={p.freeUntil ? localDate(p.freeUntil) : ""}
                max={localDate(Date.now() / 1000 + 365 * 86400)}
                onChange={(e) =>
                  change({
                    freeUntil: e.target.value
                      ? Math.floor(new Date(e.target.value).getTime() / 1000)
                      : 0,
                  })
                }
              />
            </label>
            <div className="split">
              <small>
                {freeModel} · {listed ? "目录可用" : "目录未发现"}
              </small>
              <button
                type="button"
                className="link"
                disabled={!p.freeUntil}
                onClick={() => change({ freeUntil: 0 })}
              >
                撤销确认
              </button>
            </div>
          </section>
        </div>
        <div className="sectionTitle">
          <h2>积分预算</h2>
          <small>本机预估 · 0 不限</small>
        </div>
        <div className="costGrid">
          {paidWorkers.map((id) => {
            const c = d.costs[id],
              l = p.limits[id] || { single: 0, daily: 0 };
            return (
              <section key={id}>
                <div className="split">
                  <h3 className="brand">
                    <Logo id={id} size={21} />
                    {names[id]}
                  </h3>
                  <small>{id === "workbuddy" ? "通用积分" : "豆包积分"}</small>
                </div>
                <div className="split">
                  <span>今日已计</span>
                  <b>
                    {points(c.accounted)}
                    {l.daily > 0 ? " / " + l.daily : ""}
                    {c.unknown > 0 && <em> · {c.unknown} 笔未知</em>}
                  </b>
                </div>
                <div className="rates dispatchFields">
                  {["single", "daily"].map((key) => (
                    <label key={key}>
                      {key === "single" ? "单笔上限" : "每日上限"}
                      <input
                        aria-label={
                          names[id] +
                          (key === "single" ? "单笔上限" : "每日上限")
                        }
                        type="number"
                        min="0"
                        max="10000000"
                        step="any"
                        placeholder="0"
                        value={l[key] || ""}
                        onChange={(e) =>
                          change({
                            limits: {
                              ...p.limits,
                              [id]: { ...l, [key]: +e.target.value },
                            },
                          })
                        }
                      />
                    </label>
                  ))}
                </div>
              </section>
            );
          })}
        </div>
        <div className="sectionTitle">
          <h2>价格档案</h2>
          <button
            type="button"
            className="link"
            onClick={() => edit({ index: -1 })}
          >
            <Plus size={16} />
            新增档案
          </button>
        </div>
        {p.rates.length === 0 && (
          <p className="emptyPrice">暂未录入价格 · 未知费用不按免费计算</p>
        )}
        {p.rates.map((r, i) => (
          <div className="priceRow" key={i}>
            <Logo id={r.worker} size={20} />
            <div>
              <b>
                {modelLabel(d, r.worker, r.model)} ·{" "}
                {strength[r.effort] || "默认"}
              </b>
              <small>
                {r.strengths.map((k) => kinds[k]).join("、") || r.model}
              </small>
            </div>
            <span>
              {r.base} × {r.multiplier} = {points(r.base * r.multiplier)}
            </span>
            <span>{r.allow ? "已授权" : "仅估价"}</span>
            <button
              type="button"
              className="icon"
              title="编辑档案"
              onClick={() => edit({ index: i })}
            >
              <Settings2 size={17} />
            </button>
            <button
              type="button"
              className="icon"
              title="移除档案"
              onClick={() => change({ rates: p.rates.filter((x) => x !== r) })}
            >
              <Trash2 size={17} />
            </button>
          </div>
        ))}
        <div className="sectionTitle">
          <h2>公开评测</h2>
          <a
            className="link"
            href="https://huggingface.co/moonshotai/Kimi-K3.1-Pro"
            rel="noreferrer"
            target="_blank"
          >
            Kimi 模型卡 · max
          </a>
        </div>
        <div className="tablewrap">
          <table>
            <thead>
              <tr>
                <th>豆包模型</th>
                <th>DeepSWE v1.1</th>
                <th>OfficeQA Pro v2</th>
              </tr>
            </thead>
            <tbody>
              {d.costs.benchmarks.map(([id, swe, office]) => (
                <tr key={id}>
                  <td>{modelLabel(d, "doubao", id)}</td>
                  <td>{swe}</td>
                  <td>{office}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </form>
      {editor && (
        <RateEditor
          d={d}
          rates={p.rates}
          initial={p.rates[editor.index]}
          close={() => edit(null)}
          apply={(r) => {
            const rates = p.rates.slice();
            rates[editor.index < 0 ? rates.length : editor.index] = r;
            change({ rates });
            edit(null);
          }}
        />
      )}
    </>
  );
}
function Rules({ d, save }) {
  const [c, set] = useState(d.config),
    lead = c.controller;
  const catalog = models(d, lead).filter((m) => m.id !== freeModel);
  const external = lead !== "codex";
  const switching =
    lead !== leadId(d) || c.controllerModel !== d.config.controllerModel;
  const unavailable =
    external &&
    (!d.providers[lead].online ||
      !catalog.some((m) => m.id === c.controllerModel));
  useEffect(() => set(d.config), [d.config.version]);
  return (
    <form
      className="panel rules"
      onSubmit={(e) => {
        e.preventDefault();
        if (
          switching &&
          external &&
          !window.confirm(
            "切换主控至 " +
              leadLabel(lead, c.controllerModel) +
              "？新会话可能消耗额外积分，不受派单预算限制。保存不会启动模型或迁移会话。",
          )
        )
          return;
        save(c);
      }}
    >
      <div className="sectionTitle">
        <h2>调用权限</h2>
        <button
          className="primary"
          disabled={
            d.busy ||
            (switching && unavailable) ||
            JSON.stringify(c) === JSON.stringify(d.config)
          }
        >
          <Check />
          保存策略
        </button>
      </div>
      <div className="leadSettings">
        <label>
          主控
          <select
            aria-label="主控"
            value={lead}
            onChange={(e) =>
              set({
                ...c,
                controller: e.target.value,
                controllerModel:
                  e.target.value === leadId(d) ? d.config.controllerModel : "",
              })
            }
          >
            {controllers.map((id) => (
              <option key={id} value={id}>
                {names[id]}
              </option>
            ))}
          </select>
        </label>
        {external ? (
          <label>
            主控模型
            <select
              aria-label="主控模型"
              value={c.controllerModel}
              onChange={(e) => set({ ...c, controllerModel: e.target.value })}
            >
              <option value="" disabled>
                {catalog.length ? "请选择模型" : "暂无可用目录"}
              </option>
              {c.controllerModel &&
                unavailable &&
                !catalog.some((m) => m.id === c.controllerModel) && (
                  <option value={c.controllerModel} disabled>
                    {c.controllerModel} · 暂不可用
                  </option>
                )}
              {catalog.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.id}
                </option>
              ))}
            </select>
          </label>
        ) : (
          <span className="brand">
            <Logo id="codex" size={20} />
            当前会话模型
          </span>
        )}
        <small>
          {external
            ? unavailable && c.controllerModel
              ? "主控目录不可用，Agent 派单暂停。"
              : "独立会话计费，派单预算不含主控消耗。"
            : "额度不足时不自动换主控。"}
        </small>
      </div>
      <div className="tablewrap">
        <table>
          <thead>
            <tr>
              <th>发起方 / 接收方</th>
              {ids.map((id) => (
                <th key={id} aria-label={names[id]} title={names[id]}>
                  <Logo id={id} size={19} />
                  <span>{names[id]}</span>
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {ids.map((id) => (
              <tr key={id}>
                <td>
                  <span className="brand">
                    <Logo id={id} />
                    {names[id]}
                  </span>
                </td>
                {ids.map((to) => (
                  <td key={to}>
                    {id === to || (id === lead && !workers.includes(to)) ? (
                      "—"
                    ) : id !== lead ? (
                      <LockKeyhole size={15} aria-label="禁止" />
                    ) : (
                      <Switch
                        label={"允许派单给 " + names[to]}
                        value={c.enabled[to]}
                        onChange={(val) =>
                          set({ ...c, enabled: { ...c.enabled, [to]: val } })
                        }
                      />
                    )}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <div className="settings">
        <h2>派单限制</h2>
        <div className="split">
          调度模式
          <select
            aria-label="调度模式"
            value={c.mode}
            onChange={(e) => set({ ...c, mode: e.target.value })}
          >
            {Object.keys(modes).map((m) => (
              <option key={m} value={m}>
                {modes[m]}
              </option>
            ))}
          </select>
        </div>
        <Preference config={c} change={set} busy={d.busy} />
        <div className="split">
          <div>
            Antigravity 自动调度
            <small className="trialNote">
              {modelLabel(d, "antigravity", c.models.antigravity)} · 共享额度 · 禁用额外 AI 积分
            </small>
          </div>
          <Switch
            label="Antigravity 自动调度"
            value={c.antigravityAuto}
            onChange={(antigravityAuto) =>
              set({
                ...c,
                antigravityAuto,
                preferred: !antigravityAuto && c.preferred === "antigravity" ? null : c.preferred,
              })
            }
          />
        </div>
        {c.preferred === "grok" &&
          c.mode !== "manual" &&
          c.pricing.budget !== "free" &&
          d.providers.grok.billing === "unlimited" && (
            <p className="notice warn">
              Grok 超额计费不限额 · 本地保护线 {c.reserve}% 不等于平台扣费上限
            </p>
          )}
        <label className="split">
          额度保护线{" "}
          <span className="brand">
            <input
              type="range"
              min={10}
              max={80}
              value={c.reserve}
              onChange={(e) => set({ ...c, reserve: +e.target.value })}
            />
            {c.reserve}%
          </span>
        </label>
        <label className="split">
          每日总派单上限
          <input
            type="number"
            min={1}
            max={100}
            required
            value={c.daily || ""}
            onChange={(e) => set({ ...c, daily: +e.target.value })}
          />
        </label>
        <div className="split">
          普通任务免余额确认 · 豆包 / WorkBuddy Flash
          <Switch
            label="允许积分普通任务"
            value={c.credits}
            onChange={(credits) => set({ ...c, credits })}
          />
        </div>
        <div className="split">
          Agent 派单权限
          <Switch
            label="允许 Agent 派单"
            value={c.mcp}
            onChange={(mcp) => set({ ...c, mcp })}
          />
        </div>
        <div className="split">
          <div>
            Codex 经济试派
            <small className="trialNote">
              单次一单 · 公开文本与虚构数据 · 允许普通积分
              {c.antigravityAuto && " · Antigravity 共享额度"}
              {" · 排除超额计费未关闭的 Grok"}
            </small>
          </div>
          <Switch
            label="Codex 经济试派"
            value={c.codexTrial}
            onChange={(codexTrial) => set({ ...c, codexTrial })}
          />
        </div>
        <div className="split">
          方案与最终验收
          <span className="brand">
            <LockKeyhole size={15} />仅 {names[lead]}
          </span>
        </div>
        <div className="split">
          执行端再次派单
          <span className="brand">
            <LockKeyhole size={15} />
            禁止
          </span>
        </div>
      </div>
    </form>
  );
}
function ModelSelect({ d, id, value, change, label }) {
  const list = models(d, id);
  return (
    <label>
      {label}
      <select
        aria-label={label}
        value={value || ""}
        disabled={!list.length}
        onChange={(e) => change(e.target.value)}
      >
        {!list.some((m) => m.id === value) && (
          <option disabled value={value || ""}>
            {value ? value + " · 暂不可用" : "暂无目录"}
          </option>
        )}
        {list.map((m) => (
          <option key={m.id} value={m.id}>
            {m.name}
            {list.filter((x) => x.name === m.name).length > 1
              ? " · " + m.id
              : ""}
            {m.id === d.config.models[id] ? "（默认）" : ""}
          </option>
        ))}
      </select>
    </label>
  );
}
function Library({ d, save, edit, show }) {
  const [id, select] = useState("doubao"),
    [q, search] = useState("");
  const p = d.providers[id],
    list = models(d, id),
    def = d.config.models[id];
  const filtered = list
    .filter((m) =>
      (m.name + " " + m.id).toLowerCase().includes(q.trim().toLowerCase()),
    )
    .sort((a, b) => Number(b.id === def) - Number(a.id === def));
  return (
    <section className="panel library">
      <div className="providers">
        {workers.map((key) => (
          <button
            className={id === key ? "picked" : ""}
            key={key}
            onClick={() => {
              select(key);
              search("");
            }}
          >
            <Logo id={key} size={22} />
            {names[key]}
            <small>{models(d, key).length}</small>
          </button>
        ))}
      </div>
      <div className="libhead">
        <div>
          <b>{names[id]}</b>
          <Status id={id} p={p} lead={id === leadId(d)} />
          <small>
            {id === "workbuddy" && p.online
              ? "CodeBuddy CLI 目录"
              : id === "antigravity" && p.online
                ? p.manualOnly ? "agy 目录 · 仅手动" : "agy 目录 · 共享额度"
                : id === "grok"
                  ? "仅 Grok 自有模型"
                  : p.online
                    ? "在线目录"
                    : "目录未连接"}
          </small>
        </div>
        <label className="find">
          <Search size={16} />
          <input
            value={q}
            onChange={(e) => search(e.target.value)}
            placeholder="搜索名称或 ID"
          />
        </label>
        <Button icon={Settings2} label="接入设置" onClick={() => edit(id)} />
      </div>
      <div className="catalogRow heading">
        <span>模型 / ID</span>
        <span>推理强度</span>
        <span>默认模型</span>
        <span>操作</span>
      </div>
      {filtered.map((m) => (
        <div className="catalogRow" key={m.id}>
          <div>
            <b>{m.name}</b>
            <small>{m.id}</small>
          </div>
          <span>
            {id === "antigravity"
              ? "随模型固定"
              : m.efforts?.map((k) => strength[k]).join(" · ") || "平台默认"}
          </span>
          <button
            className={def === m.id ? "favorite" : ""}
            disabled={d.busy || def === m.id}
            title={"设为默认模型：" + m.name}
            onClick={() =>
              save({ ...d.config, models: { ...d.config.models, [id]: m.id } })
            }
          >
            <Star size={16} fill={def === m.id ? "currentColor" : "none"} />
            {def === m.id ? "默认" : "设为默认"}
          </button>
          <button
            disabled={!p.ready || d.busy}
            onClick={() => show({ new: true, idHint: id, modelHint: m.id })}
          >
            <Send size={15} />
            派单
          </button>
        </div>
      ))}
      {!filtered.length && (
        <div className="empty">{q ? "未找到匹配模型" : "暂无可用目录"}</div>
      )}
    </section>
  );
}
function Composer({ d, close, submitted, report, initial }) {
  const [kind, setKind] = useState("summary"),
    [instruction, setInstruction] = useState(""),
    [source, setSource] = useState(""),
    [worker, setWorker] = useState(
      initial.idHint ||
        (d.auto
          ? "auto"
          : workers.find((id) => !d.providers[id].manualOnly && d.providers[id].manualReady) || "auto"),
    ),
    [confirm, setConfirm] = useState(false),
    [sending, setSending] = useState(false);
  const [override, change] = useState(initial.modelHint || ""),
    [effort, setEffort] = useState("");
  const eng = engineering(kind);
  const inputLength =
    Array.from(instruction.trim()).length + Array.from(source).length;
  const [budget, setBudget] = useState(d.config.pricing.budget);
  const [preview, update] = useState(null);
  const query = JSON.stringify({
    worker,
    kind,
    model: override || null,
    effort,
    budget,
    policyVersion: d.config.version,
    confirm: worker !== "auto",
    source: "preview",
  });
  const key = JSON.stringify([
    query,
    d.busy,
    d.syncing,
    d.today,
    d.updated,
    d.costs.freeActive,
  ]);
  useEffect(() => {
    let current = true;
    if (!d.syncing && !d.busy)
      api("preview", JSON.parse(query))
        .then((plan) => {
          if (current) {
            // A background refresh must not replace a free preview with a paid route.
            if (
              worker === "auto" &&
              plan.priceSource === "promotion" &&
              !override
            )
              change(plan.model);
            else update({ key, plan });
          }
        })
        .catch((e) => {
          if (current) update({ key, error: e.message });
        });
    return () => {
      current = false;
    };
  }, [key]);
  const ready = preview?.key === key ? preview : null,
    plan = ready?.plan;
  const auto = worker === "auto" ? plan?.worker : null;
  const target = auto || (worker !== "auto" ? worker : null);
  const model = plan?.model || override || d.config.models[target];
  const provider = d.providers[target];
  const current = models(d, target).find((m) => m.id === model);
  const credit =
    target &&
    paidWorkers.includes(target) &&
    !eng &&
    d.config.credits &&
    provider.left == null &&
    model === provider.flash &&
    (!effort || effort === "low");
  const need =
    plan &&
    target !== "grok" &&
    worker !== "auto" &&
    !credit &&
    plan.priceSource !== "promotion";
  function reset() {
    change("");
    setEffort("");
    setConfirm(false);
  }
  const reason = d.busy
    ? "已有任务执行中"
    : d.syncing
      ? "正在同步"
      : d.today >= d.config.daily
        ? "今日派单已满"
        : eng && !d.engineeringReady
          ? "未检测到 Node.js"
          : !ready
            ? "预览中"
            : !plan
              ? "不可派单"
              : "";
  async function send(e) {
    e.preventDefault();
    if (sending || reason || inputLength > 6000 || !source.trim()) return;
    setSending(true);
    try {
      const j = await api("dispatch", {
        kind,
        worker,
        instruction: instruction.trim(),
        source,
        confirm,
        expected: target,
        model: plan.model,
        effort: plan.effort,
        budget: plan.budget,
        policyVersion: plan.policyVersion,
      });
      submitted(j);
    } catch (e) {
      report(e.message);
      setSending(false);
    }
  }
  return (
    <Modal title="新建任务" close={close}>
      <form onSubmit={send}>
        <div className="formbody">
          <label>
            任务类型
            <select
              value={kind}
              onChange={(e) => {
                setKind(e.target.value);
                if (worker === "auto") reset();
                else setConfirm(false);
              }}
            >
              {Object.keys(kinds).map((k) => (
                <option key={k} value={k}>
                  {kinds[k]}
                </option>
              ))}
            </select>
          </label>
          <div className="dispatchFields">
            <label>
              执行端
              <select
                value={worker}
                onChange={(e) => {
                  setWorker(e.target.value);
                  reset();
                }}
              >
                <option value="auto" disabled={d.config.mode === "manual"}>
                  自动调度{auto ? " · " + names[auto] : ""}
                </option>
                {workers.map((id) => (
                  <option key={id} value={id} disabled={!d.providers[id].ready}>
                    {names[id]}
                    {id === leadId(d)
                      ? " · 主控"
                      : !d.providers[id].ready
                        ? " · 不可用"
                        : ""}
                  </option>
                ))}
              </select>
            </label>
            <ModelSelect
              d={d}
              id={target}
              label="本次模型"
              value={model}
              change={(m) => {
                setWorker(target);
                reset();
                change(m);
              }}
            />
          </div>
          <TierSelect
            d={d}
            value={budget}
            onChange={(b) => {
              setBudget(b);
              if (worker === "auto") change("");
              setConfirm(false);
            }}
          />
          {target === "doubao" && !!current?.efforts?.length && (
            <label>
              推理强度
              <select
                value={plan?.effort || effort}
                onChange={(e) => {
                  setEffort(e.target.value);
                  setWorker(target);
                  change(model);
                  setConfirm(false);
                }}
              >
                <option value="">模型默认</option>
                {current.efforts.map((k) => (
                  <option key={k} value={k}>
                    {strength[k]}
                  </option>
                ))}
              </select>
            </label>
          )}
          <label>
            任务要求（可选）
            <textarea
              rows={2}
              value={instruction}
              onChange={(e) => setInstruction(e.target.value)}
              placeholder={
                kind === "extract"
                  ? "指定字段与格式，留空提取待办、负责人和期限"
                  : kind === "translate"
                    ? "目标语言、术语和格式，留空译为简体中文"
                    : "处理目标、输出格式和验收标准"
              }
            />
          </label>
          <label>
            <div className="split">
              {eng ? "已授权代码或数据规格" : "待处理原文"}
              <em>合计 {inputLength} / 6000</em>
            </div>
            <textarea
              rows={4}
              placeholder="仅限已授权、非敏感的文本"
              required
              value={source}
              onChange={(e) => setSource(e.target.value)}
            />
          </label>
          {inputLength > 6000 && (
            <p className="notice warn" role="alert">
              任务要求和原文合计超出 {inputLength - 6000} 字
            </p>
          )}
          {eng && <p className="notice">单文件候选 · 仅归档，待主控复核</p>}
          {ready?.error && (
            <p className="notice warn" role="alert">
              {ready.error}
            </p>
          )}
          {plan && (
            <p className="notice" aria-live="polite">
              {names[target]} · {plan.label} · {plan.reason}
              {credit && " · 余额未提供"}
            </p>
          )}
          {need ? (
            <label className="check">
              <input
                type="checkbox"
                required
                checked={confirm}
                onChange={(e) => setConfirm(e.target.checked)}
              />
              {target === "antigravity"
                ? "确认使用一次 Antigravity 共享额度"
                : `确认使用 ${names[target]} 一次，可能扣除${target === "workbuddy" ? "通用" : ""}积分`}
            </label>
          ) : null}
        </div>
        <footer>
          <button type="button" onClick={close}>
            取消
          </button>
          <button
            className="primary"
            disabled={
              !!reason ||
              !source.trim() ||
              inputLength > 6000 ||
              sending ||
              (need && !confirm)
            }
          >
            <Send />
            {reason || "确认派单"}
          </button>
        </footer>
      </form>
    </Modal>
  );
}
function Result({ id, d, close, report, load }) {
  const [reviewing, mark] = useState(false);
  async function review(verdict) {
    mark(true);
    try {
      await api("review", { id, verdict });
      await load();
      report(verdict === "unrated" ? "已撤销评价" : "已记录采用情况");
    } catch (e) {
      report(e.message);
    } finally {
      mark(false);
    }
  }
  const j = d.jobs.find((j) => j.id === id),
    [r, set] = useState(null),
    [erase, ask] = useState(false);
  useEffect(() => {
    api("result", { id })
      .then(set)
      .catch((e) => report(e.message));
  }, [j?.state]);
  const running = !r || r.state === "running";
  return (
    <Modal
      title={
        (names[j?.worker] || "任务") + " · " + (kinds[j?.kind] || "派单中")
      }
      close={close}
    >
      <div className="formbody">
        {j && (
          <div className="split resultMeta">
            <span>
              <span>
                #{j.id} · {fmt(j.at)} · {j.size} 字
              </span>
              {j.tokens != null && <span>{j.tokens} Tokens</span>}
              {r?.credits != null && <span>{r.credits} 积分</span>}
            </span>
            <b>{taskState(j)}</b>
          </div>
        )}
        {j?.label && (
          <div className="runmodel">
            <b>
              {j.label}
              {j.effort ? " · " + strength[j.effort] : ""}
            </b>
            <small>{j.model}</small>
          </div>
        )}
        {r?.decision && (
          <p className="notice">
            {tiers[r.decision.budget]} · {r.decision.reason}
          </p>
        )}
        {!running &&
          r?.decision?.priceSource === "promotion" &&
          (r.credits !== 0 || r.state !== "done") && (
            <p className="notice warn">
              限免核验异常，已撤销确认。请核对 WorkBuddy 账单。
            </p>
          )}
        {r?.proof && (
          <div className="proof">
            <b>
              {r.proof.collector === "embedded" ? "本机归档" : "AgentDispatch"}{" "}
              · 已校验文件指纹 · 未运行测试
            </b>
            <code>{r.proof.path}</code>
            <small>SHA-256 · {r.proof.sha256}</small>
            <button
              className="link"
              onClick={() =>
                navigator.clipboard
                  .writeText(r.proof.path)
                  .then(() => report("路径已复制"))
              }
            >
              <Copy />
              复制路径
            </button>
          </div>
        )}
        {running ? (
          <div className="empty">
            <LoaderCircle className="spin" />
            执行中
          </div>
        ) : (
          <pre>{r.text || "该结果已清除"}</pre>
        )}
        {j && r?.state === "done" && !!r.text && (
          <div className="details">
            <div className="split">
              <b>采用情况</b>
              <span className="jobOrigin" title={j.reviewer || ""}>
                {j.reviewer === "Web" ? "工作台" : j.reviewer}
              </span>
            </div>
            <div className="modes" role="group" aria-label="采用情况">
              {Object.entries(verdicts).map(([key, label]) => {
                const picked = (j.verdict || "unrated") === key;
                return (
                  <button
                    key={key}
                    aria-pressed={picked}
                    className={picked ? "picked" : ""}
                    disabled={reviewing || picked}
                    onClick={() => review(key)}
                  >
                    {label}
                  </button>
                );
              })}
            </div>
          </div>
        )}
      </div>
      <footer>
        {!!r?.text && (
          <>
            <button
              onClick={async () => {
                if (!erase) {
                  ask(true);
                  return;
                }
                await api("erase", { id });
                close();
              }}
            >
              <Trash2 />
              {erase ? "确认清除" : r?.proof ? "清除显示文本" : "清除结果"}
            </button>
            <button
              onClick={async () => {
                await navigator.clipboard.writeText(r.text);
                report("已复制");
              }}
            >
              <Copy />
              复制
            </button>
          </>
        )}
        <button className="primary" onClick={close}>
          {running ? "后台执行" : "关闭"}
        </button>
      </footer>
    </Modal>
  );
}
const dimensions = {
  quality: "结果质量",
  fit: "需求契合",
  efficiency: "执行效率",
};
const marks = Object.keys(dimensions);
const average = (xs) =>
  xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : null;
const ratingScore = (r) =>
  r && marks.every((k) => r[k])
    ? Math.round(20 * average(marks.map((k) => r[k])))
    : null;
const adoptionScore = (rows) => {
  const n = rows.reduce((n, r) => n + r.reviewed, 0);
  return n
    ? Math.round(
        rows.reduce((sum, r) => sum + 100 * r.accepted + 50 * r.edited, 0) / n,
      )
    : null;
};
function ScoreEditor({ record, onSave, close }) {
  const [title, setTitle] = useState(record.title || "");
  const [r, setRating] = useState(
    record.rating || { quality: 0, fit: 0, efficiency: 0, note: "" },
  );
  const [busy, setBusy] = useState(false),
    [error, fail] = useState(""),
    [removing, remove] = useState(false);
  async function send(action) {
    if (busy) return;
    setBusy(true);
    const args = record.id
      ? { id: record.id, revision: record.revision }
      : { title, policyVersion: record.policyVersion };
    if (action === "update" || action === "create") args.rating = r;
    try {
      await api("rate", { action, ...args });
      onSave(action);
    } catch (e) {
      fail(e.message);
      setBusy(false);
    }
  }
  const score = ratingScore(r);
  return (
    <Modal
      title={
        removing
          ? "删除交付记录"
          : "评分 · " + leadLabel(record.controller, record.model)
      }
      close={close}
    >
      {removing ? (
        <>
          <div className="formbody">
            <p className="notice warn">删除「{title}」及其全部评分？</p>
            {error && <p role="alert">{error}</p>}
          </div>
          <footer>
            <button onClick={() => remove(false)}>取消</button>
            <button
              className="primary"
              disabled={busy}
              onClick={() => send("delete")}
            >
              确认删除
            </button>
          </footer>
        </>
      ) : (
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (score && title.trim()) send(record.id ? "update" : "create");
          }}
        >
          <div className="formbody">
            {record.id ? (
              <b className="workTitle">{title}</b>
            ) : (
              <label>
                交付名称
                <input
                  required
                  maxLength={80}
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  placeholder="任务或交付成果"
                />
              </label>
            )}
            {Object.entries(dimensions).map(([k, name]) => (
              <div
                key={k}
                className="split starField"
                role="group"
                aria-label={name}
              >
                <span>{name}</span>
                <div>
                  {[1, 2, 3, 4, 5].map((n) => (
                    <button
                      key={n}
                      type="button"
                      className={r[k] >= n ? "lit" : ""}
                      aria-pressed={r[k] === n}
                      title={name + " " + n + " 星"}
                      aria-label={name + " " + n + " 星"}
                      onClick={() => setRating({ ...r, [k]: n })}
                    >
                      <Star
                        size={23}
                        fill={r[k] >= n ? "currentColor" : "none"}
                      />
                    </button>
                  ))}
                </div>
              </div>
            ))}
            <label>
              反馈与改进建议（选填）
              <textarea
                maxLength={300}
                value={r.note}
                onChange={(e) => setRating({ ...r, note: e.target.value })}
                rows={3}
              />
            </label>
            <div className="split">
              <span>三项等权 · 满分 100</span>
              <b>{score == null ? "待评" : score + " 分"}</b>
            </div>
            {error && (
              <p role="alert" className="notice warn">
                {error}
              </p>
            )}
          </div>
          <footer className="ratingFooter">
            {record.id && (
              <button
                type="button"
                className="icon"
                title="删除交付记录"
                disabled={busy}
                onClick={() => remove(true)}
              >
                <Trash2 />
              </button>
            )}
            {record.rating && record.reflection && (
              <button
                type="button"
                disabled={busy}
                onClick={() => send("retract")}
              >
                撤销评分
              </button>
            )}
            <button type="button" onClick={close}>
              取消
            </button>
            <button
              className="primary"
              disabled={busy || !score || !title.trim()}
            >
              保存评分
            </button>
          </footer>
        </form>
      )}
    </Modal>
  );
}
function RatingGroup({ records, field, label }) {
  const ratings = records.map((x) => x[field]).filter(Boolean);
  const averages = marks.map((k) => average(ratings.map((r) => r[k])));
  const total = ratings.length ? Math.round(20 * average(averages)) : null;
  return (
    <div className={"ratingGroup " + field}>
      <div>
        <div>{label}</div>
        <strong>{total ?? "待评"}</strong>
        {total != null && <em> / 100</em>}
        <small>{ratings.length} 条评价</small>
      </div>
      <div className="dimensions">
        {marks.map((k, i) => (
          <div key={k}>
            <span>{dimensions[k]}</span>
            <div>
              <i style={{ width: (averages[i] || 0) * 20 + "%" }} />
            </div>
            <b>{averages[i]?.toFixed(1) ?? "–"}</b>
          </div>
        ))}
      </div>
    </div>
  );
}
function Scores({ d, report, go }) {
  const [days, setDays] = useState(30),
    [data, setData] = useState(null),
    [error, fail] = useState(""),
    [editor, edit] = useState(null);
  const [version, refresh] = useState(0),
    [limit, more] = useState(5),
    [filter, filterBy] = useState(""),
    [selected, selectLead] = useState("");
  useEffect(() => {
    let current = true;
    api("scores", { days })
      .then((v) => {
        if (current) {
          setData(v);
          fail("");
        }
      })
      .catch((e) => {
        if (current) fail(e.message);
      });
    return () => {
      current = false;
    };
  }, [days, d, version]);
  if (error) return <p className="notice warn">{error}</p>;
  if (data?.days !== days)
    return (
      <div className="empty">
        <LoaderCircle className="spin" />
      </div>
    );
  const current = leadLabel(leadId(d), d.config.controllerModel);
  const owner = (x) => leadLabel(x.controller, x.model);
  const labels = [...new Set([current, ...data.records.map(owner)])];
  const active = labels.includes(selected) ? selected : current;
  const records = data.records.filter((x) => owner(x) === active);
  const rows = data.workers.filter((r) => !filter || filter === r.worker);
  return (
    <>
      <section className="panel scorePanel">
        <div className="sectionTitle">
          <h2 className="brand">交付评分</h2>
          <select
            aria-label="评分主控"
            value={active}
            onChange={(e) => {
              selectLead(e.target.value === current ? "" : e.target.value);
              more(5);
            }}
          >
            {labels.map((l) => (
              <option key={l} value={l}>
                {l}
                {l === current ? "（当前）" : ""}
              </option>
            ))}
          </select>
          <select
            aria-label="评分周期"
            value={days}
            onChange={(e) => {
              setDays(+e.target.value);
              more(5);
            }}
          >
            {[7, 30, 90].map((n) => (
              <option key={n} value={n}>
                近 {n} 天
              </option>
            ))}
          </select>
        </div>
        <div className="ratingGrid">
          <RatingGroup records={records} field="rating" label="你的评分" />
          <RatingGroup records={records} field="reflection" label="主控自评" />
        </div>
        <div className="scoreLegend">
          <small>单项 5 星 · 三项等权折算为百分制 · 自评独立统计</small>
        </div>
      </section>
      <section className="panel scorePanel">
        <div className="sectionTitle">
          <h2>
            交付复盘 <em>{records.length} 项</em>
          </h2>
          <button
            className="primary"
            disabled={active !== current}
            onClick={() =>
              edit({
                controller: leadId(d),
                model: d.config.controllerModel,
                policyVersion: d.config.version,
              })
            }
          >
            <Star size={16} />
            给主控评分
          </button>
        </div>
        {records.length === 0 && <div className="empty">本期暂无交付记录</div>}
        {records.slice(0, limit).map((x) => (
          <div className="workRow" key={x.id}>
            <div className="workTitle">
              <b>{x.title}</b>
              <small>{fmt(x.at)}</small>
            </div>
            {["rating", "reflection"].map((field) => (
              <div key={field}>
                <div className="brand">
                  <small>{field === "rating" ? "你的评分" : "自评"}</small>
                  <b>{ratingScore(x[field]) ?? "待评"}</b>
                </div>
                {x[field] && (
                  <small>
                    {marks
                      .map((k) => dimensions[k].slice(2) + " " + x[field][k])
                      .join(" · ")}
                  </small>
                )}
                {x[field]?.note && <p>{x[field].note}</p>}
              </div>
            ))}
            <button className="link" onClick={() => edit(x)}>
              {x.rating ? "编辑" : "评分"}
              <ChevronRight />
            </button>
          </div>
        ))}
        {limit < records.length && (
          <div className="pager">
            <button className="link" onClick={() => more(limit + 10)}>
              更多记录
              <ChevronRight />
            </button>
          </div>
        )}
      </section>
      <section className="panel scorePanel">
        <div className="sectionTitle">
          <h2>执行端 · 采用评分</h2>
          <button className="link" onClick={() => go(1)}>
            任务记录
            <ChevronRight />
          </button>
        </div>
        <div className="workerScores">
          {workers.map((id) => {
            const group = data.workers.filter((r) => r.worker === id);
            const count = (key) => group.reduce((n, r) => n + r[key], 0);
            const score = adoptionScore(group);
            return (
              <button
                key={id}
                aria-pressed={filter === id}
                onClick={() => filterBy(filter === id ? "" : id)}
              >
                <div className="split">
                  <span className="brand">
                    <Logo id={id} size={22} />
                    {names[id]}
                  </span>
                  <b>{score == null ? "待评" : score + " 分"}</b>
                </div>
                <div className="ratingMeter">
                  <i style={{ width: (score || 0) + "%" }} />
                </div>
                <small>
                  已评 {count("reviewed")} / 完成 {count("done")}
                </small>
              </button>
            );
          })}
        </div>
        <div className="scoreLegend split">
          <small>直接采用 100 · 修改后用 50 · 未采用 0 · 未评价不计分</small>
          {filter && (
            <button className="link" onClick={() => filterBy("")}>
              全部平台
              <X />
            </button>
          )}
        </div>
        {rows.length ? (
          <div className="tablewrap">
            <table className="scoreTable">
              <thead>
                <tr>
                  {[
                    "模型",
                    "任务",
                    "分数",
                    "已评 / 完成",
                    "直接采用",
                    "修改后用",
                    "未采用",
                    "人工 / Agent",
                  ].map((label) => (
                    <th key={label}>{label}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => (
                  <tr key={JSON.stringify([r.worker, r.model, r.kind])}>
                    <td>
                      <span className="brand" title={r.model}>
                        <Logo id={r.worker} size={18} />
                        {modelLabel(d, r.worker, r.model)}
                      </span>
                    </td>
                    <td>{kinds[r.kind]}</td>
                    <td>
                      <b>{adoptionScore([r]) ?? "待评"}</b>
                    </td>
                    <td>
                      {r.reviewed} / {r.done}
                    </td>
                    <td>{r.accepted}</td>
                    <td>{r.edited}</td>
                    <td>{r.rejected}</td>
                    <td>
                      {r.human} / {r.reviewed - r.human}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <div className="empty">本期暂无已完成任务</div>
        )}
      </section>
      {editor && (
        <ScoreEditor
          record={editor}
          close={() => edit(null)}
          onSave={(action) => {
            edit(null);
            refresh((n) => n + 1);
            report(
              action === "delete"
                ? "交付记录已删除"
                : action === "retract"
                  ? "已撤销评分"
                  : "已保存评分",
            );
          }}
        />
      )}
    </>
  );
}
function Analytics({ d }) {
  const [data, set] = useState(null);
  const reviewKey = JSON.stringify(d.jobs.map((j) => j.verdict));
  useEffect(() => {
    api("analytics")
      .then(set)
      .catch(() => set({ error: true }));
  }, [d.updated, d.busy, reviewKey]);
  if (!data || data.error)
    return <div className="empty">{data ? "无法读取用量" : "正在汇总"}</div>;
  const p = d.providers.grok;
  const samples = data.samples.filter((s) => s.reset === p.reset);
  const rate =
    p.left == null || !p.reset || p.stale
      ? null
      : Math.max(0, p.left - d.config.reserve) /
        Math.max(1, (p.reset - Date.now() / 1000) / 86400);
  const start = samples[0]?.at,
    end = samples.at(-1)?.at;
  return (
    <>
      <section className="panel">
        <div className="sectionTitle">
          <h2>Grok · 本周期剩余</h2>
          <em>
            {p.stale ? "历史快照" : p.reset ? countdown(p.reset) : "暂无记录"}
          </em>
        </div>
        <div className="usage">
          <div>
            <small>剩余额度</small>
            <b>{p.left != null ? p.left.toFixed(2) + "%" : "--"}</b>
          </div>
          <div>
            <small>保护线以上可用</small>
            <b>
              {rate != null
                ? Math.max(0, p.left - d.config.reserve).toFixed(2) + "%"
                : "--"}
            </b>
          </div>
          <div>
            <small>日均可用（估算）</small>
            <b>{rate != null ? rate.toFixed(2) + "%" : "--"}</b>
          </div>
        </div>
        {samples.length > 1 ? (
          <div className="trend">
            <svg viewBox="0 0 700 125" preserveAspectRatio="none">
              <polyline
                points={samples
                  .map((s) =>
                    [
                      (700 * (s.at - start)) / (end - start),
                      120 - 1.15 * s.left,
                    ].join(","),
                  )
                  .join(" ")}
                stroke="#087e66"
                strokeWidth="2"
                fill="none"
                vectorEffect="non-scaling-stroke"
              />
            </svg>
            <div className="split">
              <em>
                {fmt(start)} · {samples[0].left.toFixed(2)}%
              </em>
              <em>
                {fmt(end)} · {samples.at(-1).left.toFixed(2)}%
              </em>
            </div>
          </div>
        ) : (
          <p className="empty">
            <Clock3 />
            每小时保留一个采样点，暂无趋势
          </p>
        )}
      </section>
      <section className="panel">
        <div className="sectionTitle">
          <h2>近 30 天派单用量</h2>
          <em>仅本机 AI Hub</em>
        </div>
        <div className="tablewrap">
          <table>
            <thead>
              <tr>
                {[
                  "日期",
                  "执行端",
                  "派单",
                  "完成",
                  "原文字数",
                  "已上报 Tokens",
                  "已上报积分",
                ].map((t) => (
                  <th key={t}>{t}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {data.days.map((j) => (
                <tr key={j.day + j.worker}>
                  <td>{j.day}</td>
                  <td>
                    <span className="brand">
                      <Logo id={j.worker} size={18} />
                      {names[j.worker]}
                    </span>
                  </td>
                  <td>{j.calls}</td>
                  <td>{j.done}</td>
                  <td>{j.size}</td>
                  <td>{j.tokens ?? "未提供"}</td>
                  <td>
                    {j.credits == null
                      ? "未提供"
                      : Number(j.credits.toFixed(5))}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        {!data.days.length && <div className="empty">暂无派单记录</div>}
      </section>
      <section className="panel">
        <div className="sectionTitle">
          <h2>近 30 天采用情况</h2>
          <em>仅已评价任务</em>
        </div>
        {data.reviews?.length ? (
          <div className="tablewrap">
            <table>
              <thead>
                <tr>
                  {[
                    "模型",
                    "任务类型",
                    "已评价",
                    "直接采用",
                    "修改后用",
                    "未采用",
                  ].map((t) => (
                    <th key={t}>{t}</th>
                  ))}
                </tr>
              </thead>
              <tbody>
                {data.reviews.map((row) => (
                  <tr key={JSON.stringify([row.worker, row.model, row.kind])}>
                    <td>
                      <span className="brand">
                        <Logo id={row.worker} size={18} />
                        {row.model}
                      </span>
                    </td>
                    <td>{kinds[row.kind]}</td>
                    <td>{row.reviewed}</td>
                    <td>{row.accepted}</td>
                    <td>{row.edited}</td>
                    <td>{row.rejected}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        ) : (
          <div className="empty">暂无评价</div>
        )}
      </section>
    </>
  );
}
function Connect({ d, report, go }) {
  const [info, setInfo] = useState(null),
    client = leadId(d),
    [format, setFormat] = useState(0),
    [kind, setKind] = useState("summary"),
    [budget, setBudget] = useState(d.config.pricing.budget),
    [preview, setPreview] = useState(null),
    [pending, setPending] = useState(false);
  useEffect(() => {
    api("connection")
      .then(setInfo)
      .catch((e) => setInfo({ error: e.message }));
  }, []);
  useEffect(() => {
    setPreview(null);
  }, [kind, client, budget, d.config.version, d.updated]);
  if (!info) return <LoaderCircle className="spin" />;
  if (info.error) return <p className="notice warn">{info.error}</p>;
  const quote = (s) => "'" + s.replaceAll("'", "''") + "'";
  const exe = quote(info.exe);
  const args = [
    "--client",
    client,
    ...(client === "codex"
      ? []
      : ["--controller-model", d.config.controllerModel]),
    "mcp",
  ];
  const mcp = { mcpServers: { "ai-hub": { command: info.exe, args } } };
  const model = quote(d.config.controllerModel);
  const cli =
    exe +
    " --client " +
    client +
    (client === "codex" ? "" : " --controller-model " + model);
  const missing =
    client === "doubao"
      ? !info.system.doubaoPath
      : client === "workbuddy" &&
        (!info.system.nodePath || !info.system.codebuddyPath);
  const unavailable =
    client !== "codex" &&
    (!d.providers[client].online ||
      !models(d, client).some((m) => m.id === d.config.controllerModel));
  const launch =
    missing || unavailable
      ? null
      : client === "codex"
        ? "codex mcp add ai-hub -- " + cli + " mcp"
        : client === "doubao"
          ? "# AI Hub: & " +
            cli +
            " status\n& " +
            quote(info.system.doubaoPath) +
            " --model " +
            model +
            " --permission-mode ask_always"
          : [
              "$cfg = [IO.Path]::GetTempFileName()",
              "try {",
              "  [IO.File]::WriteAllText($cfg, " +
                quote(JSON.stringify(mcp)) +
                ")",
              "  & " +
                quote(info.system.nodePath) +
                " " +
                quote(info.system.codebuddyPath) +
                " --model " +
                model +
                " --strict-mcp-config --mcp-config $cfg",
              "} finally { Remove-Item -LiteralPath $cfg }",
            ].join("\n");
  const snippet = [
    launch,
    JSON.stringify(mcp, null, 2),
    quote(JSON.stringify({ kind, budget })) + " | & " + cli + " preview",
  ][format];
  const check = async () => {
    setPending(true);
    try {
      setPreview(
        await api("agent", {
          client,
          clientModel: d.config.controllerModel,
          op: "preview",
          args: { kind, budget },
        }),
      );
    } catch (e) {
      setPreview({ error: e.message });
    } finally {
      setPending(false);
    }
  };
  return (
    <div className="agentGrid">
      <section className="panel agentPane">
        <div className="split">
          <h2>客户端配置</h2>
          <span className="status green">
            <i />
            本机 · v{info.version}
          </span>
        </div>
        <div className="brand sessionName">
          <Logo id={client} />
          {leadLabel(client, d.config.controllerModel)}
        </div>
        <p className="notice">
          {client === "codex"
            ? "Codex 主控 · 本机注册"
            : client === "doubao"
              ? "豆包独立会话 · 通过 CLI 接入，不自动接续对话"
              : "WorkBuddy 独立会话 · 仅加载本次 MCP 配置"}
        </p>
        <div className="modes">
          {[
            client === "codex" ? "注册 MCP" : "启动命令",
            "MCP JSON",
            "预览命令",
          ].map((label, i) => (
            <button
              key={label}
              className={format === i ? "picked" : ""}
              onClick={() => {
                setFormat(i);
              }}
            >
              {label}
            </button>
          ))}
        </div>
        {!snippet ? (
          <p className="notice warn">
            {missing
              ? "未找到本机主控 CLI，请检查安装路径。"
              : "主控模型目录不可用，请刷新或手动切换主控。"}
          </p>
        ) : (
          <div className="snippet">
            <Button
              icon={Copy}
              label="复制配置"
              onClick={async () => {
                try {
                  await navigator.clipboard.writeText(snippet);
                  report("已复制");
                } catch {
                  report("无法访问剪贴板");
                }
              }}
            />
            <pre>{snippet}</pre>
          </div>
        )}
      </section>
      <section className="panel agentPane">
        <div className="split">
          <h2>调度预览</h2>
          <span className="status">不调用模型</span>
        </div>
        <div className="split">
          派单权限
          <button className="link" onClick={() => go(2)}>
            {d.config.mcp ? "已开启" : "已关闭"}
            <ChevronRight size={16} />
          </button>
        </div>
        <div className="split">
          调度策略<b>{modes[d.config.mode]}</b>
        </div>
        <div className="split">
          今日派单
          <b>
            {d.today} / {d.config.daily}
          </b>
        </div>
        <div className="split">
          工程归档
          <b>
            {info.system.node
              ? info.system.collector === "embedded"
                ? "本机归档"
                : "AgentDispatch"
              : "缺少 Node.js"}
          </b>
        </div>
        <label>
          任务类型
          <select
            value={kind}
            disabled={pending}
            onChange={(e) => setKind(e.target.value)}
          >
            {Object.entries(kinds).map(([key, label]) => (
              <option key={key} value={key}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <TierSelect
          d={d}
          value={budget}
          onChange={setBudget}
          disabled={pending}
        />
        <button
          className="primary"
          disabled={pending || !d.config.mcp || d.syncing || d.busy}
          onClick={check}
        >
          <Workflow />
          {pending
            ? "预览中"
            : d.syncing
              ? "正在同步"
              : d.busy
                ? "执行端忙碌"
                : "预览派单"}
        </button>
        {preview &&
          (preview.error ? (
            <p className="notice warn">{preview.error}</p>
          ) : (
            <div className="proof">
              <b className="brand">
                <Logo id={preview.worker} size={18} />
                {names[preview.worker]} · 未发送
              </b>
              <code>{preview.model}</code>
              <span>
                {tiers[preview.budget]} · {preview.reason}
              </span>
              <small>
                {preview.reviews30d
                  ? "近 30 天同类任务 · 直接采用 " +
                    preview.reviews30d.accepted +
                    " · 修改后用 " +
                    preview.reviews30d.edited +
                    " · 未采用 " +
                    preview.reviews30d.rejected
                  : "近 30 天同类任务暂无评价"}
              </small>
            </div>
          ))}
      </section>
    </div>
  );
}
function App() {
  const [d, setData] = useState(null),
    [tab, setTab] = useState(location.hash === "#health" ? 8 : location.hash === "#scores" ? 7 : 0),
    [modal, show] = useState(null),
    [msg, setMsg] = useState(""),
    [offline, setOffline] = useState(false),
    [menu, setMenu] = useState(false);
  const timer = useRef(null);
  function report(s) {
    clearTimeout(timer.current);
    setMsg(s);
    timer.current = setTimeout(() => setMsg(""), 3000);
  }
  async function load() {
    try {
      setData(await api("state"));
      setOffline(false);
    } catch {
      setOffline(true);
    }
  }
  useEffect(() => {
    load();
    const t = setInterval(load, d?.busy || d?.syncing ? 1200 : 8000);
    return () => clearInterval(t);
  }, [d?.busy, d?.syncing]);
  async function save(c) {
    try {
      setData(await api("config", c));
      report("设置已保存");
      return true;
    } catch (e) {
      report(e.message);
      return false;
    }
  }
  function go(i) {
    if (i === 7 || i === 8 || ["#scores","#health"].includes(location.hash))
      window.history.replaceState(
        null,
        "",
        i === 8 ? "#health" : i === 7 ? "#scores" : location.pathname,
      );
    setTab(i);
    setMenu(false);
    window.scrollTo(0, 0);
  }
  const edit = (id) => {
      show({ id });
      setMenu(false);
    },
    view = (j) => show({ job: j.id }),
    close = () => show(null);
  if (!d)
    return (
      <div className="loading">
        {offline ? (
          <button onClick={load}>重新连接本地服务</button>
        ) : (
          <LoaderCircle className="spin" />
        )}
      </div>
    );
  return (
    <>
      {menu && <div className="scrim" onClick={() => setMenu(false)} />}
      <aside className={menu ? "open" : ""}>
        <div className="identity">
          <Logo id="hub" size={35} />
          AI Hub
        </div>
        <nav>
          {nav.map(([name, Icon], i) => (
            <button
              key={i}
              className={i === tab ? "active" : ""}
              onClick={() => go(i)}
            >
              <Icon size={18} />
              {name}
            </button>
          ))}
        </nav>
        <div className="sidegroup">
          <h3>模型节点</h3>
          {ids.map((id) => (
            <button key={id} onClick={() => edit(id)}>
              <Logo id={id} size={19} />
              {names[id]}
              <i className={d.providers[id].online ? "up" : ""} />
            </button>
          ))}
        </div>
        <div className="bottom">
          <Server size={19} />
          <div>
            <b>本地服务</b>
            <small>127.0.0.1:19427</small>
          </div>
          <i className={offline ? "" : "up"} />
        </div>
      </aside>
      <main>
        <div className="content">
          <header className="top">
            <Button
              cls="hamb"
              icon={Menu}
              label="导航"
              onClick={() => setMenu(true)}
            />
            <h1>{nav[tab][0]}</h1>
            <div className="tools">
              <span>
                {offline
                  ? "已断开"
                  : d.syncing
                    ? "同步中"
                    : "更新于 " + time(d.updated)}
              </span>
              <Button
                label="同步用量"
                cls={d.syncing ? "refreshing" : ""}
                icon={RefreshCw}
                disabled={d.syncing || d.busy}
                onClick={async () => {
                  try {
                    await api("refresh");
                    load();
                  } catch {
                    report("连接失败");
                  }
                }}
              />
              <button
                className="primary"
                disabled={offline}
                onClick={() => show({ new: true })}
              >
                <Plus />
                新建任务
              </button>
            </div>
          </header>
          {offline && (
            <p className="notice warn">
              本地服务已断开，当前显示最后一次同步的数据。
            </p>
          )}
          {tab === 0 && (
            <>
              <HealthStrip d={d} go={go} />
              <div className="stats">
                {ids.map((id) => (
                  <Stat key={id} id={id} d={d} open={() => edit(id)} />
                ))}
              </div>
              <div className="middle">
                <Circuit d={d} edit={edit} go={() => go(2)} />
                <Quick d={d} save={save} go={() => go(2)} />
              </div>
              <HistoryView d={d} go={() => go(1)} view={view} />
            </>
          )}
          {tab === 1 && <TaskRecords d={d} view={view} />}
          {tab === 2 && <Rules d={d} save={save} />}
          {tab === 3 && <Library d={d} save={save} edit={edit} show={show} />}
          {tab === 4 && <Analytics d={d} />}
          {tab === 5 && <Connect d={d} report={report} go={go} />}
          {tab === 6 && <Costs d={d} save={save} />}
          {tab === 7 && <Scores d={d} report={report} go={go} />}
          {tab === 8 && <Health d={d} api={api} names={names} Logo={Logo} go={go} report={report} load={load} />}
        </div>
      </main>
      {modal?.id && <ModelInfo id={modal.id} d={d} close={close} save={save} />}
      {modal?.new && (
        <Composer
          initial={modal}
          d={d}
          report={report}
          close={close}
          submitted={(j) => {
            view(j);
            load();
          }}
        />
      )}
      {modal?.job && (
        <Result
          id={modal.job}
          d={d}
          close={close}
          report={report}
          load={load}
        />
      )}
      {msg && <Toast msg={msg} />}
    </>
  );
}
function Toast({ msg }) {
  const ref = useRef(null);
  useEffect(() => {
    ref.current?.showPopover();
  }, [msg]);
  return (
    <div ref={ref} popover="manual" className="toast" role="status">
      {msg}
    </div>
  );
}
createRoot(document.getElementById("root")).render(<App />);
