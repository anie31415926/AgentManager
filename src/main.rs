use chrono::{Local, Utc};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    env, fs,
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tiny_http::{Header, Request, Response, Server};
mod activity;
mod agent;
mod fingerprint;
mod health;
mod mcp;
mod providers;
#[cfg(not(test))]
use providers as executor;
#[cfg(test)]
use tests::offline as executor;
mod routing;
mod scores;
use routing::{Budget, Pricing};
const VERSION: &str = env!("CARGO_PKG_VERSION");
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const ADDR: &str = "127.0.0.1:19427";
const IDS: [&str; 5] = ["codex", "grok", "doubao", "workbuddy", "antigravity"];
const KINDS: [&str; 7] = [
    "summary",
    "extract",
    "proof",
    "translate",
    "tests",
    "annotate",
    "fixtures",
];
fn defaults() -> BTreeMap<String, String> {
    IDS[1..]
        .iter()
        .map(|id| (id.to_string(), providers::default_model(id).to_string()))
        .collect()
}
fn yes() -> bool {
    true
}
fn now() -> i64 {
    Utc::now().timestamp()
}
fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Estimate {
    left: f64,
    reset: i64,
    auto_once: bool,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Config {
    #[serde(default, rename = "codexTrial")]
    codex_trial: bool,
    #[serde(default, rename = "antigravityAuto")]
    antigravity_auto: bool,
    #[serde(default = "default_controller")]
    controller: String,
    #[serde(default, rename = "controllerModel")]
    controller_model: String,
    #[serde(default)]
    pricing: Pricing,
    #[serde(default = "defaults")]
    models: BTreeMap<String, String>,
    #[serde(default = "yes")]
    credits: bool,
    #[serde(default)]
    version: u64,
    caps: BTreeMap<String, u32>,
    enabled: BTreeMap<String, bool>,
    manual: BTreeMap<String, Estimate>,
    #[serde(default)]
    preferred: Option<String>,
    mode: String,
    reserve: u32,
    daily: u32,
    mcp: bool,
}
fn default_controller() -> String {
    "codex".into()
}
impl Default for Config {
    fn default() -> Self {
        Self {
            controller: default_controller(),
            codex_trial: false,
            antigravity_auto: false,
            controller_model: String::new(),
            pricing: Pricing::default(),
            version: 0,
            models: defaults(),
            credits: true,
            caps: IDS[1..].iter().map(|id| (id.to_string(), 10)).collect(),
            enabled: IDS[1..].iter().map(|id| (id.to_string(), true)).collect(),
            manual: BTreeMap::new(),
            preferred: None,
            mode: "daily".into(),
            reserve: 15,
            daily: 20,
            mcp: true,
        }
    }
}
impl Config {
    fn upgrade(&mut self) {
        // Pre-0.5.3 policies have no Antigravity entries. Preserve all previous choices.
        let id = "antigravity";
        if !self.caps.contains_key(id) && !self.enabled.contains_key(id) {
            self.caps.insert(id.into(), 10);
            self.enabled.insert(id.into(), true);
            self.models
                .insert(id.into(), providers::default_model(id).into());
        }
    }
    fn portable(&mut self) {
        self.codex_trial = false;
        self.antigravity_auto = false;
        if self.preferred.as_deref() == Some("antigravity") {
            self.preferred = None;
        }
        self.version = 0;
        self.manual.clear();
        self.pricing.portable();
        self.controller = default_controller();
        self.controller_model.clear();
    }
    fn valid(&self) -> bool {
        let valid_controller = match self.controller.as_str() {
            "codex" => self.controller_model.is_empty(),
            "doubao" | "workbuddy" => {
                providers::allowed_id(&self.controller_model)
                    && self.controller_model != routing::FREE
            }
            _ => false,
        };
        valid_controller
            && self.pricing.valid()
            && self
                .preferred
                .as_deref()
                .is_none_or(|id| IDS[1..].contains(&id))
            && (10..=80).contains(&self.reserve)
            && IDS[1..].iter().all(|id| {
                self.models
                    .get(*id)
                    .is_some_and(|m| !m.is_empty() && m.len() < 128)
            })
            && IDS[1..]
                .iter()
                .all(|id| self.caps.get(*id).is_some_and(|n| (1..=100).contains(n)))
            && (1..=100).contains(&self.daily)
            && ["expiry", "balance", "manual", "daily"].contains(&self.mode.as_str())
            && self.enabled.keys().all(|k| IDS[1..].contains(&k.as_str()))
            && self.manual.iter().all(|(k, v)| {
                ["doubao", "workbuddy"].contains(&k.as_str())
                    && (0.0..=100.).contains(&v.left)
                    && v.reset < now() + 366 * 86400
            })
    }
}
#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
struct Job {
    #[serde(default)]
    budget: Option<Budget>,
    #[serde(default, rename = "policyVersion")]
    policy_version: Option<u64>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    effort: String,
    #[serde(default)]
    expected: Option<String>,
    kind: String,
    #[serde(default)]
    instruction: String,
    source: String,
    worker: String,
    #[serde(default)]
    confirm: bool,
}
impl Job {
    fn input_len(&self) -> usize {
        self.instruction.chars().count() + self.source.chars().count()
    }
    fn engineering(&self) -> bool {
        KINDS[4..].contains(&self.kind.as_str())
    }
}
struct Hub {
    db: Connection,
    config: Config,
    probes: Value,
    syncing: bool,
    busy: bool,
    updated: i64,
    // Volatile evidence only. A registration or a CLI probe is not an MCP call.
    last_mcp: Option<(String, String, i64)>,
    maintenance_until: i64,
}
type Shared = Arc<Mutex<Hub>>;
impl Hub {
    fn trial(&self) -> bool {
        self.config.codex_trial && self.controller() == "codex"
    }
    fn trial_worker(&self, id: &str) -> bool {
        // Unknown billing data must not silently authorize overage.
        id != "grok"
            || matches!(
                self.probes[id]["billing"].as_str(),
                Some("disabled" | "off")
            )
    }
    fn open(db: Connection) -> Result<Self> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS snapshots(at INTEGER PRIMARY KEY, quota REAL, resets INTEGER, cost INTEGER);
        CREATE TABLE IF NOT EXISTS requests(client TEXT,request_id TEXT,job INTEGER UNIQUE,PRIMARY KEY(client,request_id));
        CREATE TABLE IF NOT EXISTS codebuddy_usage(job INTEGER PRIMARY KEY,credits REAL);
        CREATE TABLE IF NOT EXISTS reviews(job INTEGER PRIMARY KEY,verdict TEXT NOT NULL,reviewer TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS codex_work(
            id INTEGER PRIMARY KEY AUTOINCREMENT, ref TEXT UNIQUE, day TEXT NOT NULL, at INTEGER NOT NULL,
            title TEXT NOT NULL, reflection TEXT, rating TEXT, revision INTEGER NOT NULL DEFAULT 0);
        CREATE TABLE IF NOT EXISTS decisions(job INTEGER PRIMARY KEY,estimate REAL,data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS activity(
            id INTEGER PRIMARY KEY, at INTEGER NOT NULL, event TEXT NOT NULL, controller TEXT NOT NULL,
            kind TEXT NOT NULL, worker TEXT, model TEXT, reason TEXT NOT NULL, job INTEGER UNIQUE);
        CREATE TABLE IF NOT EXISTS settings(id INTEGER PRIMARY KEY,data TEXT);
        CREATE TABLE IF NOT EXISTS runs(job INTEGER PRIMARY KEY, model TEXT NOT NULL, label TEXT NOT NULL, effort TEXT, proof TEXT);
        CREATE TABLE IF NOT EXISTS jobs(id INTEGER PRIMARY KEY,day TEXT,time INTEGER,origin TEXT,worker TEXT,kind TEXT,size INTEGER,state TEXT,result TEXT,elapsed INTEGER,tokens INTEGER);
        CREATE INDEX IF NOT EXISTS jobs_day_worker ON jobs(day,worker);
        UPDATE jobs SET state='failed',result='服务中断，未自动重试' WHERE state='running'")?;
        scores::migrate(&db)?;
        let mut config = match db.query_row("SELECT data FROM settings WHERE id=1", [], |r| {
            r.get::<_, String>(0)
        }) {
            Ok(s) => serde_json::from_str::<Config>(&s)?,
            Err(rusqlite::Error::QueryReturnedNoRows) => Config::default(),
            Err(e) => return Err(e.into()),
        };
        config.upgrade();
        if !config.valid() {
            return Err("本地策略异常，服务未启动".into());
        }
        Ok(Self {
            db,
            config,
            probes: json!({}),
            syncing: false,
            busy: false,
            updated: 0,
            last_mcp: None,
            maintenance_until: 0,
        })
    }
    fn count(&self) -> Result<u32> {
        Ok(self
            .db
            .query_row("SELECT COUNT(*) FROM jobs WHERE day=?", [today()], |r| {
                r.get(0)
            })?)
    }
    fn observe(&mut self, id: &str, mut v: Value) {
        if id == "grok" {
            if v["online"] == true {
                let _ = self.db.execute(
                    "INSERT OR REPLACE INTO snapshots(at,quota,resets,cost) VALUES(?,?,?,?)",
                    params![
                        now(),
                        v["left"].as_f64(),
                        v["reset"].as_i64(),
                        v["cost"].as_i64()
                    ],
                );
                let _ = self
                    .db
                    .execute("DELETE FROM snapshots WHERE at<?", [now() - 90 * 86400]);
            } else if let Ok((at, quota, reset)) = self.db.query_row(
                "SELECT at,quota,resets FROM snapshots ORDER BY at DESC LIMIT 1",
                [],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, f64>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                },
            ) {
                if reset > now() {
                    v["left"] = json!(quota);
                    v["reset"] = json!(reset);
                    v["stale"] = json!(at);
                }
            }
        }
        self.probes[id] = v;
    }
    fn analytics(&self) -> Result<Value> {
        let mut stmt=self.db.prepare("SELECT day,worker,count(*),sum(state='done'),sum(size),sum(tokens),sum(credits) FROM jobs LEFT JOIN codebuddy_usage ON jobs.id=codebuddy_usage.job WHERE day>=? GROUP BY day,worker ORDER BY day DESC")?;
        let from = (Local::now() - chrono::Duration::days(29))
            .format("%Y-%m-%d")
            .to_string();
        let days=stmt.query_map([from],|r|Ok(json!({"day":r.get::<_,String>(0)?,"worker":r.get::<_,String>(1)?,"calls":r.get::<_,i64>(2)?,"done":r.get::<_,i64>(3)?,"size":r.get::<_,i64>(4)?,"tokens":r.get::<_,Option<i64>>(5)?,"credits":r.get::<_,Option<f64>>(6)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut stmt=self.db.prepare("SELECT max(at),quota,resets FROM snapshots WHERE at>=? GROUP BY at/3600,resets ORDER BY max(at)")?;
        let samples=stmt.query_map([now()-7*86400],|r|Ok(json!({"at":r.get::<_,i64>(0)?,"left":r.get::<_,f64>(1)?,"reset":r.get::<_,i64>(2)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!({"days":days,"samples":samples,"reviews":self.reviews(None)?}))
    }
    fn review(&self, data: &Value, owner: Option<&str>) -> Result<Value> {
        let id = data["id"].as_i64().ok_or("缺少任务编号")?;
        let verdict = data["verdict"].as_str().ok_or("缺少评价")?;
        if !matches!(verdict, "accepted" | "edited" | "rejected" | "unrated") {
            return Err("无效的评价".into());
        }
        let allowed:bool=self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM jobs LEFT JOIN reviews ON reviews.job=jobs.id
             WHERE id=? AND state='done' AND result!='' AND (? IS NULL OR (origin=? AND COALESCE(reviewer,'')!='Web')))",
             params![id,owner,owner], |r|r.get(0))?;
        if !allowed {
            return Err("只能评价有结果的已完成任务，Agent 不能修改他人或工作台的评价".into());
        }
        if verdict == "unrated" {
            self.db.execute("DELETE FROM reviews WHERE job=?", [id])?;
        } else {
            self.db.execute(
                "INSERT OR REPLACE INTO reviews(job,verdict,reviewer) VALUES(?,?,?)",
                params![id, verdict, owner.unwrap_or("Web")],
            )?;
        }
        Ok(json!({"id":id,"verdict":verdict}))
    }
    fn reviews(&self, route: Option<(&str, &str, &str)>) -> Result<Vec<Value>> {
        let from = (Local::now() - chrono::Duration::days(29))
            .format("%Y-%m-%d")
            .to_string();
        let (worker, model, kind) = route.unwrap_or_default();
        let mut stmt=self.db.prepare(
            "SELECT worker,model,kind,count(*),sum(verdict='accepted'),sum(verdict='edited'),sum(verdict='rejected')
             FROM reviews JOIN jobs ON reviews.job=jobs.id JOIN runs ON runs.job=jobs.id
             WHERE day>=? AND (?='' OR (worker=? AND model=? AND kind=?))
             GROUP BY worker,model,kind ORDER BY count(*) DESC,worker,model,kind")?;
        let rows=stmt.query_map(params![from,worker,worker,model,kind], |r|Ok(json!({
            "worker":r.get::<_,String>(0)?,"model":r.get::<_,String>(1)?,"kind":r.get::<_,String>(2)?,
            "reviewed":r.get::<_,u32>(3)?,"accepted":r.get::<_,u32>(4)?,
            "edited":r.get::<_,u32>(5)?,"rejected":r.get::<_,u32>(6)?
        })))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
    fn info(&self, id: &str) -> Value {
        let mut v = self.probes.get(id).cloned().unwrap_or_else(|| json!({}));
        if id == "antigravity" {
            v["manualOnly"] = json!(!self.config.antigravity_auto);
            v["verified"] = json!(self.db.query_row(
                "SELECT state='done' FROM jobs JOIN runs ON runs.job=jobs.id WHERE worker=? AND model=? AND state!='running' ORDER BY jobs.id DESC LIMIT 1",
                params![id, self.config.models[id]], |r| r.get::<_,bool>(0)
            ).unwrap_or(false));
        }
        if id == "workbuddy" && v["transport"] == "codebuddy-cli" {
            v["verified"] = json!(self.verified_model(&self.config.models[id]));
            v["creditsToday"]=json!(self.db.query_row("SELECT sum(credits) FROM codebuddy_usage JOIN jobs ON jobs.id=codebuddy_usage.job WHERE day=?", [today()],|r| r.get::<_,Option<f64>>(0)).unwrap_or(None));
        }
        v["calls"] = json!(self
            .db
            .query_row(
                "SELECT count(*) FROM jobs WHERE day=? AND worker=?",
                params![today(), id],
                |r| r.get::<_, u32>(0)
            )
            .unwrap_or(100));
        if let Some(m) = self.config.manual.get(id).filter(|m| m.reset > now()) {
            v["reset"] = json!(m.reset);
            v["left"] = json!(m.left);
            v["manual"] = json!(true)
        }
        if v["reset"].as_i64().unwrap_or(0) <= now() {
            v["left"] = Value::Null
        }
        v
    }
    fn eligible(&self, id: &str, manual_confirmation: bool) -> bool {
        let v = self.info(id);
        if id == self.controller()
            || !IDS[1..].contains(&id)
            || self.config.enabled.get(id) != Some(&true)
            || v["online"] != true
            || now() - v["checked"].as_i64().unwrap_or(0) > 660
        {
            return false;
        }
        if id == "grok" && (v["cost"].as_i64() != Some(0) || v["left"].is_null()) {
            return false;
        }
        if v["manual"] == true && !manual_confirmation && !self.config.manual[id].auto_once {
            return false;
        }
        match v["left"].as_f64() {
            Some(n) => n > self.config.reserve as f64,
            None => manual_confirmation && !matches!(id, "grok" | "antigravity"),
        }
    }
    fn credits_allowed(&self, id: &str, model: &str) -> bool {
        self.config.credits
            && matches!(id, "doubao" | "workbuddy")
            && model == providers::default_model(id)
            && self.info(id)["left"].is_null()
    }
    fn model(&self, id: &str, job: &Job) -> Result<(String, String)> {
        let requested = job
            .model
            .as_ref()
            .or_else(|| self.config.models.get(id))
            .ok_or("未指定模型")?;
        let item = self.probes[id]["models"]
            .as_array()
            .and_then(|a| {
                a.iter()
                    .find(|m| m["id"].as_str() == Some(requested.as_str()))
            })
            .ok_or("模型不在当前目录，未自动替换")?;
        if !job.effort.is_empty()
            && (id != "doubao"
                || !item["efforts"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|v| v == &job.effort)))
        {
            return Err("该模型不支持所选推理强度".into());
        }
        Ok((
            requested.clone(),
            item["name"].as_str().unwrap_or(requested).to_owned(),
        ))
    }
    fn controller(&self) -> &str {
        &self.config.controller
    }
    fn check_controller(&self, client: &str, model: &str) -> Result<()> {
        if client != self.controller() {
            return Err(format!("当前主控为 {}，该客户端不能发起此操作", self.controller()).into());
        }
        if model != self.config.controller_model {
            return Err("主控模型不一致，请核对会话与 Agent 接入配置".into());
        }
        Ok(())
    }
    fn check_catalog(&self, cfg: &Config) -> Result<()> {
        // Codex counters are optional telemetry, not a login probe.
        if cfg.controller == "codex" {
            return Ok(());
        }
        let p = &self.probes[&cfg.controller];
        if p["online"] != true
            || now() - p["checked"].as_i64().unwrap_or_default() > 660
            || !p["models"]
                .as_array()
                .is_some_and(|ms| ms.iter().any(|m| m["id"] == cfg.controller_model))
        {
            return Err("主控模型目录不可用，请刷新或手动切换主控".into());
        }
        Ok(())
    }
    fn sample_job(kind: &str) -> Job {
        Job {
            worker: "auto".into(),
            kind: kind.into(),
            instruction: String::new(),
            source: String::new(),
            effort: String::new(),
            model: None,
            confirm: false,
            expected: None,
            policy_version: None,
            budget: None,
        }
    }
    fn auto(&self, engineering: bool) -> Option<&'static str> {
        self.suggest(if engineering { "tests" } else { "summary" }, false)
    }
    fn suggest(&self, kind: &str, agent: bool) -> Option<&'static str> {
        if self.count().ok()? >= self.config.daily {
            return None;
        }
        let plan = self.plan(&Self::sample_job(kind), agent, &[]).ok()?;
        IDS.iter().copied().find(|id| *id == plan.worker)
    }
    fn state(&self) -> Result<Value> {
        let mut p = json!({});
        let today = self.count()?;
        for id in IDS {
            p[id] = self.info(id);
            p[id]["flash"] = json!(providers::default_model(id));
            if id != "codex" {
                let (manual, automatic) = self.summary_access(id, today);
                // A different, explicitly selected model may still be affordable.
                p[id]["ready"] = json!(
                    today < self.config.daily
                        && self.eligible(id, true)
                        && p[id]["calls"].as_u64().unwrap_or(100) < self.config.caps[id] as u64
                );
                p[id]["manualReady"] = json!(manual);
                p[id]["autoReady"] = json!(automatic);
            } else {
                p[id]["ready"] = json!(false);
            }
        }
        let mut stmt=self.db.prepare("SELECT id,time,origin,worker,kind,size,state,elapsed,tokens,model,label,effort,verdict,reviewer FROM jobs LEFT JOIN runs ON jobs.id=runs.job LEFT JOIN reviews ON jobs.id=reviews.job ORDER BY id DESC LIMIT 300")?;
        let jobs=stmt.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"at":r.get::<_,i64>(1)?,"origin":r.get::<_,String>(2)?,
        "worker":r.get::<_,String>(3)?,"kind":r.get::<_,String>(4)?,"size":r.get::<_,i64>(5)?,"state":r.get::<_,String>(6)?,
        "elapsed":r.get::<_,i64>(7)?,"tokens":r.get::<_,Option<i64>>(8)?,"model":r.get::<_,Option<String>>(9)?,"label":r.get::<_,Option<String>>(10)?,"effort":r.get::<_,Option<String>>(11)?,
        "verdict":r.get::<_,Option<String>>(12)?,"reviewer":r.get::<_,Option<String>>(13)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(
            json!({"version":VERSION,"lastMcp":self.last_controller_call(),"providers":p,"controller":self.controller(),"auto":self.auto(false),"engineeringAuto":self.auto(true),"engineeringReady":providers::engineering_ready(),"config":self.config,"busy":self.busy,"syncing":self.syncing,"costs":self.costs()?,
            "updated":self.updated,"today":today,"jobs":jobs}),
        )
    }
    fn result(&self, id: i64, owner: Option<&str>) -> Result<Value> {
        Ok(self.db.query_row(
            "SELECT state,result,origin,model,proof,effort,tokens,credits,decisions.data FROM jobs LEFT JOIN runs ON jobs.id=runs.job LEFT JOIN codebuddy_usage ON jobs.id=codebuddy_usage.job LEFT JOIN decisions ON decisions.job=jobs.id WHERE id=? AND (? IS NULL OR origin=?)",
            params![id,owner,owner],
            |r| Ok(json!({"state":r.get::<_,String>(0)?,"text":r.get::<_,String>(1)?,"model":r.get::<_,Option<String>>(3)?,"proof":r.get::<_,Option<String>>(4)?.and_then(|s|serde_json::from_str::<Value>(&s).ok()),"effort":r.get::<_,Option<String>>(5)?,"tokens":r.get::<_,Option<i64>>(6)?,"credits":r.get::<_,Option<f64>>(7)?,"decision":r.get::<_,Option<String>>(8)?.and_then(|s|serde_json::from_str::<Value>(&s).ok())})),
        )?)
    }
    fn check(&self, job: &Job, mcp: bool) -> Result<()> {
        if job.policy_version.is_some_and(|v| v != self.config.version) {
            return Err("策略已变化，请重新预览".into());
        }
        if !KINDS.contains(&job.kind.as_str())
            || job.source.trim().is_empty()
            || job.input_len() > 6000
        {
            return Err("仅接受限定任务，原文不能为空，任务要求和原文合计最多 6000 字".into());
        }
        if job.engineering() && !providers::engineering_ready() {
            return Err("未检测到 Node.js，无法归档工程候选".into());
        }
        if self.maintenance_until > now() {
            return Err("本机维护中，请稍后重试".into());
        }
        if self.busy || self.syncing {
            return Err("正在执行或同步，请稍后再试".into());
        }
        if mcp && !self.config.mcp {
            return Err("Agent 派单已关闭".into());
        }
        if self.count()? >= self.config.daily {
            return Err("已达今日派单上限".into());
        }
        Ok(())
    }
    #[cfg(test)]
    fn choose(&self, job: &Job, agent: bool) -> Result<String> {
        self.check(job, agent)?;
        let plan = self.plan(job, agent, &[])?;
        if job.expected.as_ref().is_some_and(|x| *x != plan.worker) {
            return Err("执行端已变化".into());
        }
        Ok(plan.worker)
    }
}
fn refresh(hub: Shared) {
    {
        let mut h = hub.lock().unwrap();
        if h.syncing || h.busy || h.maintenance_until > now() {
            return;
        }
        h.syncing = true;
    }
    thread::spawn(move || {
        thread::scope(|scope| {
            for id in IDS {
                let h = hub.clone();
                scope.spawn(move || {
                    let mut v = providers::probe(id);
                    if matches!(id, "grok" | "doubao") && v["online"] != true {
                        thread::sleep(Duration::from_secs(1));
                        v = providers::probe(id);
                    }
                    h.lock().unwrap().observe(id, v);
                });
            }
        });
        let mut h = hub.lock().unwrap();
        h.syncing = false;
        h.updated = now();
    });
}
fn dispatch(hub: Shared, job: Job, origin: &str, request_id: Option<&str>) -> Result<Value> {
    let mut jobs = submit(
        hub,
        vec![(job, request_id.map(str::to_owned))],
        origin,
        "",
        false,
    )?;
    Ok(jobs.remove(0))
}

// Validate the entire batch under one lock, then reserve all quotas in one transaction.
fn submit(
    hub: Shared,
    items: Vec<(Job, Option<String>)>,
    origin: &str,
    controller_model: &str,
    preview: bool,
) -> Result<Vec<Value>> {
    let mut h = hub.lock().unwrap();
    if items.is_empty() || items.len() > 3 {
        return Err("一次允许 1 至 3 个独立任务".into());
    }
    let mut existing = vec![];
    let mut keys = std::collections::HashSet::new();
    for (_, key) in &items {
        if let Some(k) = key {
            if !keys.insert(k) {
                return Err("批次内 request_id 重复".into());
            }
            if let Some(v) = agent::prior(&h, origin, k)? {
                existing.push(v)
            }
        }
    }
    if !existing.is_empty() {
        if existing.len() == items.len() {
            return Ok(existing);
        }
        return Err("批次包含历史任务，未提交新任务".into());
    }
    if let Some(client) = origin.strip_prefix("Agent:") {
        h.check_controller(client, controller_model)?;
        h.check_catalog(&h.config)?;
        if h.trial() && items.len() != 1 {
            return Err("Codex 经济试派每次只允许一单".into());
        }
    }
    if h.count()? + items.len() as u32 > h.config.daily {
        return Err("超过今日派单上限".into());
    }
    let agent = origin != "Web";
    if agent
        && !preview
        && items.iter().any(|(job, _)| {
            job.worker == "auto"
                || job.model.is_none()
                || job.policy_version.is_none()
                || job.budget.is_none()
        })
    {
        return Err("Agent 派单需固定预览的 worker、model、budget 和 policyVersion".into());
    }
    // Reserve specific platforms and free-only slots before choosing flexible routes.
    let mut order: Vec<_> = (0..items.len()).collect();
    order.sort_by_key(|&i| {
        let j = &items[i].0;
        (
            j.worker == "auto",
            j.budget.unwrap_or(h.config.pricing.budget) != Budget::Free,
            j.model.is_none(),
            j.effort.is_empty(),
            !j.engineering(),
        )
    });
    let mut plans = vec![None; items.len()];
    let mut workers = vec![];
    for i in order {
        let job = &items[i].0;
        h.check(job, agent)?;
        let plan = h.plan(job, agent, &workers)?;
        if job.expected.as_ref().is_some_and(|x| *x != plan.worker) {
            return Err("执行端已变化，请重新预览".into());
        }
        workers.push(plan.worker.clone());
        plans[i] = Some(plan);
    }
    let plans: Vec<_> = plans.into_iter().flatten().collect();
    if preview {
        for plan in &plans {
            activity::route(&h.db, plan, None)?;
        }
        return Ok(plans.iter().map(|p| p.preview()).collect());
    }
    let mut replies = vec![];
    let mut work = vec![];
    let tx = h.db.transaction()?;
    for ((mut job, req), plan) in items.into_iter().zip(plans) {
        let id = &plan.worker;
        tx.execute("INSERT INTO jobs(day,time,origin,worker,kind,size,state,result,elapsed) VALUES(?,?,?,?,?,?,'running','',0)",
            params![today(),now(),origin,id,job.kind,job.input_len()])?;
        let key = tx.last_insert_rowid();
        if let Some(ref k) = req {
            tx.execute(
                "INSERT INTO requests(client,request_id,job) VALUES(?,?,?)",
                params![origin, k, key],
            )?;
        }
        tx.execute(
            "INSERT INTO runs(job,model,label,effort) VALUES(?,?,?,?)",
            params![key, plan.model, plan.label, plan.effort],
        )?;
        tx.execute(
            "INSERT INTO decisions(job,estimate,data) VALUES(?,?,?)",
            params![key, plan.estimate, serde_json::to_string(&plan)?],
        )?;
        if agent {
            activity::route(&tx, &plan, Some(key))?;
        }
        replies.push(json!({"id":key,"worker":id,"model":plan.model,"request_id":req,"state":"running","reused":false,"decision":plan}));
        job.model = Some(plan.model.clone());
        job.effort = plan.effort.clone();
        work.push((key, job, plan));
    }
    tx.commit()?;
    h.busy = true;
    drop(h);
    thread::spawn(move || {
        let sync = work
            .iter()
            .any(|(_, _, p)| matches!(p.worker.as_str(), "grok" | "antigravity"));
        thread::scope(|scope| {
            for (key, job, plan) in work {
                let h = hub.clone();
                scope.spawn(move || run_job(h, key, job, plan));
            }
        });
        hub.lock().unwrap().busy = false;
        if sync {
            refresh(hub)
        }
    });
    Ok(replies)
}

fn run_job(hub: Shared, key: i64, job: Job, plan: routing::Plan) {
    let routing::Plan {
        worker,
        model,
        consent,
        ..
    } = plan;
    let start = std::time::Instant::now();
    let attempt = (|| -> Result<providers::Output> {
        let v = executor::probe(&worker);
        {
            let mut h = hub.lock().unwrap();
            h.observe(&worker, v);
            h.model(&worker, &job)?;
            if !h.eligible(&worker, consent)
                || (model == routing::FREE && !h.free_active())
                || (worker == "grok" && !h.config.pricing.grok_guard(&h.probes["grok"]))
                || (plan.trial && !h.trial_worker(&worker))
            {
                return Err("派单前复查未通过，未发送正文".into());
            }
            if h.config.manual.contains_key(&worker) {
                let mut next = h.config.clone();
                next.manual.remove(&worker);
                next.version += 1;
                h.db.execute(
                    "INSERT OR REPLACE INTO settings(id,data) VALUES(1,?)",
                    [serde_json::to_string(&next)?],
                )?;
                h.config = next;
            }
        }
        executor::execute(&worker, &job, &model)
    })();
    let mut proof = None;
    let usage = attempt
        .as_ref()
        .ok()
        .filter(|_| worker == "workbuddy")
        .map(|out| out.credits);
    let (state, answer, tokens) = match attempt {
        Ok(providers::Output {
            text: answer,
            tokens,
            ..
        }) if job.engineering() => {
            let clean = answer
                .strip_prefix("```")
                .and_then(|s| s.split_once('\n'))
                .and_then(|(_, s)| s.strip_suffix("```"))
                .unwrap_or(&answer)
                .trim_end();
            match providers::collect(key, &worker, &model, &job, clean) {
                Ok(v) => {
                    proof = Some(v.to_string());
                    ("done", clean.to_string(), tokens)
                }
                Err(_) => (
                    "failed",
                    format!("候选文件校验失败，未重试。原始结果：\n{answer}"),
                    tokens,
                ),
            }
        }
        Ok(out) => ("done", out.text, out.tokens),
        Err(e) => ("failed", e.to_string(), None),
    };
    let mut h = hub.lock().unwrap();
    if let Some(credits) = usage {
        if h.db
            .execute(
                "INSERT INTO codebuddy_usage(job,credits) VALUES(?,?)",
                params![key, credits],
            )
            .is_err()
        {
            eprintln!("CodeBuddy 用量写入失败");
        }
    }
    if let Some(data) = proof {
        if h.db
            .execute("UPDATE runs SET proof=? WHERE job=?", params![data, key])
            .is_err()
        {
            eprintln!("交付记录写入失败")
        }
    }
    if h.db
        .execute(
            "UPDATE jobs SET state=?,result=?,elapsed=?,tokens=? WHERE id=?",
            params![
                state,
                answer,
                start.elapsed().as_millis() as i64,
                tokens,
                key
            ],
        )
        .is_err()
    {
        eprintln!("结果保存失败")
    }
    if matches!(worker.as_str(), "grok" | "antigravity") {
        h.probes[&worker]["checked"] = json!(0);
    }
    if model == routing::FREE && (usage != Some(Some(0.)) || state != "done") {
        if usage.flatten().is_none() {
            let _ =
                h.db.execute("UPDATE decisions SET estimate=NULL WHERE job=?", [key]);
        }
        h.config.pricing.free_until = 0;
        h.config.version += 1;
        if h.db
            .execute(
                "UPDATE settings SET data=? WHERE id=1",
                [json!(h.config).to_string()],
            )
            .is_err()
        {
            eprintln!("限免状态写入失败");
        }
    }
}
fn api(hub: Shared, path: &str, body: &str) -> Result<Value> {
    match path {
        "/api/health" => health::check(&hub),
        "/api/account" => Ok(json!({"hasAccount":providers::codebuddy_account(),"checked":now()})),
        "/api/maintenance" => {
            let mut h = hub.lock().unwrap();
            if h.busy || h.syncing || h.maintenance_until > now() {
                return Err("服务忙，请稍后再试".into());
            }
            h.maintenance_until = now() + 30;
            Ok(json!({"idle":true}))
        }
        "/api/identity" => Ok(agent::identity()),
        "/api/agent" => agent::route(hub, serde_json::from_str(body)?),
        "/api/connection" => Ok(agent::connection()),
        "/api/state" => hub.lock().unwrap().state(),
        "/api/analytics" => hub.lock().unwrap().analytics(),
        "/api/activity" => activity::recent(&hub.lock().unwrap().db),
        "/api/scores" => hub.lock().unwrap().scores(
            serde_json::from_str::<Value>(body)?["days"]
                .as_i64()
                .unwrap_or(30),
        ),
        "/api/rate" => hub.lock().unwrap().rate(serde_json::from_str(body)?),
        "/api/preview" => {
            let job: Job = serde_json::from_str(body)?;
            let h = hub.lock().unwrap();
            h.check(&job, false)?;
            Ok(h.plan(&job, false, &[])?.preview())
        }
        "/api/refresh" => {
            refresh(hub);
            Ok(json!({}))
        }
        "/api/config" => {
            let mut cfg: Config = serde_json::from_str(body)?;
            if !cfg.valid() {
                return Err("设置超出允许范围".into());
            }
            let mut h = hub.lock().unwrap();
            if h.maintenance_until > now() {
                return Err("维护中，请稍后重试".into());
            }
            if h.config.version != cfg.version {
                return Err("策略已更新，请刷新页面后重试".into());
            }
            if cfg.controller != h.config.controller
                || cfg.controller_model != h.config.controller_model
            {
                h.check_catalog(&cfg)?;
            }
            if cfg.pricing.free_until != 0
                && cfg.pricing.free_until != h.config.pricing.free_until
                && (cfg.pricing.free_until <= now() + 120
                    || h.probes["workbuddy"]["online"] != true
                    || !h.probes["workbuddy"]["models"]
                        .as_array()
                        .is_some_and(|ms| ms.iter().any(|m| m["id"] == routing::FREE)))
            {
                return Err("请检查限免目录和到期时间，至少预留两分钟".into());
            }
            for id in IDS[1..].iter().copied() {
                if cfg.models[id] != h.config.models[id]
                    && !h.probes[id]["models"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|m| m["id"] == cfg.models[id]))
                {
                    return Err("请从已读取的目录中选择模型".into());
                }
            }
            cfg.version += 1;
            if h.busy {
                return Err("有任务正在执行".into());
            }
            h.db.execute(
                "INSERT OR REPLACE INTO settings(id,data) VALUES(1,?)",
                [serde_json::to_string(&cfg)?],
            )?;
            h.config = cfg;
            h.state()
        }
        "/api/dispatch" => dispatch(hub, serde_json::from_str(body)?, "Web", None),
        "/api/review" => hub
            .lock()
            .unwrap()
            .review(&serde_json::from_str(body)?, None),
        "/api/result" | "/api/erase" => {
            let id = serde_json::from_str::<Value>(body)?["id"]
                .as_i64()
                .ok_or("任务编号无效")?;
            let h = hub.lock().unwrap();
            if path.ends_with("erase") {
                h.db.execute(
                    "UPDATE jobs SET result='' WHERE id=? AND state!='running'",
                    [id],
                )?;
                Ok(json!({}))
            } else {
                h.result(id, None)
            }
        }
        _ => Err("无此操作".into()),
    }
}
fn asset(path: &str) -> Option<(&'static str, &'static str)> {
    Some(match path {
        "/" => (
            "text/html; charset=utf-8",
            include_str!("../static/index.html"),
        ),
        "/app.js" => (
            "application/javascript; charset=utf-8",
            include_str!("../static/app.js"),
        ),
        "/app.css" => ("text/css; charset=utf-8", include_str!("../static/app.css")),
        "/hub.svg" => ("image/svg+xml", include_str!("../static/hub.svg")),
        "/codex.svg" => ("image/svg+xml", include_str!("../static/codex-color.svg")),
        "/doubao.svg" => ("image/svg+xml", include_str!("../static/doubao-color.svg")),
        "/workbuddy.svg" => (
            "image/svg+xml",
            include_str!("../static/workbuddy-color.svg"),
        ),
        "/grok.svg" => ("image/svg+xml", include_str!("../static/grok.svg")),
        "/antigravity.svg" => (
            "image/svg+xml",
            include_str!("../static/antigravity-color.svg"),
        ),
        _ => return None,
    })
}
fn handle(mut req: Request, hub: Shared) {
    let header = |name: &str| {
        req.headers()
            .iter()
            .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(name))
            .map(|h| h.value.as_str())
            .unwrap_or("")
    };
    let path = req.url().to_owned();
    let origin = header("Origin");
    if header("Host") != ADDR
        || (!origin.is_empty() && origin != format!("http://{ADDR}"))
        || (path.starts_with("/api/")
            && (req.method().as_str() != "POST"
                || header("X-AI-Hub") != "local"
                || req.body_length().is_none_or(|size| size > 131072)))
    {
        let _ = req.respond(Response::empty(403));
        return;
    }
    let (code, typ, content) = if let Some((t, s)) = asset(&path) {
        (200, t, s.to_owned())
    } else {
        let mut body = String::new();
        if req.as_reader().read_to_string(&mut body).is_err() {
            return;
        }
        let (code, result) = match api(hub, &path, &body) {
            Ok(v) => (200, v),
            Err(e) => (400, json!({"error":e.to_string()})),
        };
        (code, "application/json; charset=utf-8", result.to_string())
    };
    let mut resp = Response::from_string(content).with_status_code(code);
    for (key,value) in [("Content-Type",typ),("Cache-Control","no-store"),("X-Content-Type-Options","nosniff"),("Content-Security-Policy","default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")]{
        resp.add_header(Header::from_bytes(key,value).unwrap())
    }
    let _ = req.respond(resp);
}
fn main() -> Result<()> {
    if env::var_os("AI_HUB_EXECUTOR").is_some() {
        return Err("执行端禁止再次派单".into());
    }
    if env::args().nth(1).is_some_and(|s| s != "serve") {
        return agent::cli();
    }
    let server = Server::http(ADDR)?;
    let dir = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("无本地数据目录")?).join("AI-Hub");
    fs::create_dir_all(&dir)?;
    let db = Connection::open(dir.join("hub.db"))?;
    let mut state = Hub::open(db)?;
    agent::initialize(&mut state)?;
    let hub = Arc::new(Mutex::new(state));
    let bg = hub.clone();
    refresh(hub.clone());
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(300));
        refresh(bg.clone());
    });
    println!("AI Hub http://{ADDR}");
    let server = Arc::new(server);
    for _ in 0..4 {
        let server = server.clone();
        let hub = hub.clone();
        thread::spawn(move || {
            for req in server.incoming_requests() {
                handle(req, hub.clone())
            }
        });
    }
    loop {
        thread::park()
    }
}
#[cfg(test)]
mod tests;
