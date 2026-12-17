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
mod agent;
mod mcp;
mod providers;
const VERSION: &str = env!("CARGO_PKG_VERSION");
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const ADDR: &str = "127.0.0.1:19427";
const IDS: [&str; 4] = ["codex", "grok", "doubao", "workbuddy"];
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
    #[serde(default = "defaults")]
    models: BTreeMap<String, String>,
    #[serde(default = "yes")]
    credits: bool,
    #[serde(default)]
    version: u64,
    caps: BTreeMap<String, u32>,
    enabled: BTreeMap<String, bool>,
    manual: BTreeMap<String, Estimate>,
    mode: String,
    reserve: u32,
    daily: u32,
    mcp: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            version: 0,
            models: defaults(),
            credits: true,
            caps: IDS[1..].iter().map(|id| (id.to_string(), 10)).collect(),
            enabled: IDS[1..].iter().map(|id| (id.to_string(), true)).collect(),
            manual: BTreeMap::new(),
            mode: "daily".into(),
            reserve: 15,
            daily: 20,
            mcp: true,
        }
    }
}
impl Config {
    fn valid(&self) -> bool {
        (10..=80).contains(&self.reserve)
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
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Job {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    effort: String,
    #[serde(default)]
    expected: Option<String>,
    kind: String,
    source: String,
    worker: String,
    #[serde(default)]
    confirm: bool,
}
impl Job {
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
}
type Shared = Arc<Mutex<Hub>>;
impl Hub {
    fn open(db: Connection) -> Result<Self> {
        db.execute_batch("CREATE TABLE IF NOT EXISTS snapshots(at INTEGER PRIMARY KEY, quota REAL, resets INTEGER, cost INTEGER);
        CREATE TABLE IF NOT EXISTS requests(client TEXT,request_id TEXT,job INTEGER UNIQUE,PRIMARY KEY(client,request_id));
        CREATE TABLE IF NOT EXISTS codebuddy_usage(job INTEGER PRIMARY KEY,credits REAL);
        CREATE TABLE IF NOT EXISTS reviews(job INTEGER PRIMARY KEY,verdict TEXT NOT NULL,reviewer TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS settings(id INTEGER PRIMARY KEY,data TEXT);
        CREATE TABLE IF NOT EXISTS runs(job INTEGER PRIMARY KEY, model TEXT NOT NULL, label TEXT NOT NULL, effort TEXT, proof TEXT);
        CREATE TABLE IF NOT EXISTS jobs(id INTEGER PRIMARY KEY,day TEXT,time INTEGER,origin TEXT,worker TEXT,kind TEXT,size INTEGER,state TEXT,result TEXT,elapsed INTEGER,tokens INTEGER);
        UPDATE jobs SET state='failed',result='服务中断，未自动重试' WHERE state='running'")?;
        let config = match db.query_row("SELECT data FROM settings WHERE id=1", [], |r| {
            r.get::<_, String>(0)
        }) {
            Ok(s) => serde_json::from_str::<Config>(&s)?,
            Err(rusqlite::Error::QueryReturnedNoRows) => Config::default(),
            Err(e) => return Err(e.into()),
        };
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
        if id == "workbuddy" && v["transport"] == "codebuddy-cli" {
            v["verified"]=json!(self.db.query_row(
                "SELECT state='done' AND codebuddy_usage.job IS NOT NULL FROM jobs JOIN runs ON runs.job=jobs.id LEFT JOIN codebuddy_usage ON codebuddy_usage.job=jobs.id WHERE worker='workbuddy' AND model=? AND state!='running' ORDER BY jobs.id DESC LIMIT 1",
                [&self.config.models[id]], |r| r.get::<_,bool>(0)).unwrap_or(false));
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
        if !IDS[1..].contains(&id)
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
            None => manual_confirmation && id != "grok",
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
    fn auto(&self, engineering: bool) -> Option<&'static str> {
        if self.config.mode == "manual" {
            return None;
        }
        let score = |id: &str| {
            let v = self.info(id);
            let left = v["left"].as_f64().unwrap_or(0.);
            if self.config.mode == "daily" && !engineering && id != "grok" {
                200. - v["calls"].as_f64().unwrap_or(100.)
            } else if self.config.mode == "balance" {
                left
            } else {
                left / (1. + (v["reset"].as_i64().unwrap_or(0) - now()).max(0) as f64 / 86400.)
            }
        };
        IDS[1..]
            .iter()
            .copied()
            .filter(|id| {
                let m = &self.config.models[*id];
                let credit = !engineering && self.credits_allowed(id, m);
                self.eligible(id, credit)
                    && self.info(id)["verified"] != false
                    && self.probes[*id]["models"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|x| x["id"] == m.as_str()))
                    && self.info(id)["calls"].as_u64().unwrap_or(100) < self.config.caps[*id] as u64
            })
            .max_by(|a, b| score(a).total_cmp(&score(b)))
    }
    fn state(&self) -> Result<Value> {
        let mut p = json!({});
        for id in IDS {
            p[id] = self.info(id);
            p[id]["flash"] = json!(providers::default_model(id));
            p[id]["ready"] = json!(
                self.eligible(id, true)
                    && p[id]["calls"].as_u64().unwrap_or(100) < self.config.caps[id] as u64
            )
        }
        let mut stmt=self.db.prepare("SELECT id,time,origin,worker,kind,size,state,elapsed,tokens,model,label,effort,verdict,reviewer FROM jobs LEFT JOIN runs ON jobs.id=runs.job LEFT JOIN reviews ON jobs.id=reviews.job ORDER BY id DESC LIMIT 300")?;
        let jobs=stmt.query_map([],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"at":r.get::<_,i64>(1)?,"origin":r.get::<_,String>(2)?,
        "worker":r.get::<_,String>(3)?,"kind":r.get::<_,String>(4)?,"size":r.get::<_,i64>(5)?,"state":r.get::<_,String>(6)?,
        "elapsed":r.get::<_,i64>(7)?,"tokens":r.get::<_,Option<i64>>(8)?,"model":r.get::<_,Option<String>>(9)?,"label":r.get::<_,Option<String>>(10)?,"effort":r.get::<_,Option<String>>(11)?,
        "verdict":r.get::<_,Option<String>>(12)?,"reviewer":r.get::<_,Option<String>>(13)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(
            json!({"providers":p,"auto":self.auto(false),"engineeringAuto":self.auto(true),"engineeringReady":providers::engineering_ready(),"config":self.config,"busy":self.busy,"syncing":self.syncing,
            "updated":self.updated,"today":self.count()?,"jobs":jobs}),
        )
    }
    fn result(&self, id: i64, owner: Option<&str>) -> Result<Value> {
        Ok(self.db.query_row(
            "SELECT state,result,origin,model,proof,effort,tokens,credits FROM jobs LEFT JOIN runs ON jobs.id=runs.job LEFT JOIN codebuddy_usage ON jobs.id=codebuddy_usage.job WHERE id=? AND (? IS NULL OR origin=?)",
            params![id,owner,owner],
            |r| Ok(json!({"state":r.get::<_,String>(0)?,"text":r.get::<_,String>(1)?,"model":r.get::<_,Option<String>>(3)?,"proof":r.get::<_,Option<String>>(4)?.and_then(|s|serde_json::from_str::<Value>(&s).ok()),"effort":r.get::<_,Option<String>>(5)?,"tokens":r.get::<_,Option<i64>>(6)?,"credits":r.get::<_,Option<f64>>(7)?})),
        )?)
    }
    fn choose(&self, job: &Job, mcp: bool) -> Result<String> {
        if !KINDS.contains(&job.kind.as_str())
            || job.source.trim().is_empty()
            || job.source.chars().count() > 6000
        {
            return Err("仅接受限定任务，输入限 1 至 6000 字".into());
        }
        if job.engineering() && !providers::engineering_ready() {
            return Err("未检测到 Node.js，无法归档工程候选".into());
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
        let id = if job.worker == "auto" {
            self.auto(job.engineering())
                .ok_or("暂无符合自动调度条件的执行端")?
        } else {
            &job.worker
        };
        if job.expected.as_ref().is_some_and(|s| s != id) {
            return Err("执行端已变化，请重新确认".into());
        }
        if self.info(id)["calls"].as_u64().unwrap_or(100)
            >= self.config.caps.get(id).copied().unwrap_or(0) as u64
        {
            return Err("执行端今日派单已达上限".into());
        }
        let (model, _) = self.model(id, job)?;
        let permit = !job.engineering() && self.credits_allowed(id, &model);
        if !self.eligible(id, permit || (!mcp && job.confirm && job.worker != "auto")) {
            return Err("无权限、额度不足或状态未核实".into());
        }
        Ok(id.to_string())
    }
}
fn refresh(hub: Shared) {
    {
        let mut h = hub.lock().unwrap();
        if h.syncing || h.busy {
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
    let mut h = hub.lock().unwrap();
    let mcp = origin != "Web";
    if let Some(key) = request_id {
        if let Some(old) = agent::prior(&h, origin, key)? {
            return Ok(old);
        }
    }
    let id = h.choose(&job, mcp)?;
    let (model, label) = h.model(&id, &job)?;
    let consent = (!job.engineering() && h.credits_allowed(&id, &model))
        || (!mcp && job.confirm && job.worker != "auto");
    let tx = h.db.transaction()?;
    tx.execute("INSERT INTO jobs(day,time,origin,worker,kind,size,state,result,elapsed) VALUES(?,?,?,?,?,?,'running','',0)",
        params![today(),now(),origin,id,job.kind,job.source.chars().count()])?;
    let key = tx.last_insert_rowid();
    if let Some(req) = request_id {
        tx.execute(
            "INSERT INTO requests(client,request_id,job) VALUES(?,?,?)",
            params![origin, req, key],
        )?;
    }
    tx.execute(
        "INSERT INTO runs(job,model,label,effort) VALUES(?,?,?,?)",
        params![key, model, label, job.effort],
    )?;
    tx.commit()?;
    let reply = json!({"id":key,"worker":id,"model":model,"request_id":request_id,"state":"running","reused":false});
    h.busy = true;
    drop(h);
    let worker = id.clone();
    thread::spawn(move || {
        let start = std::time::Instant::now();
        let attempt = (|| -> Result<providers::Output> {
            let v = providers::probe(&worker);
            {
                let mut h = hub.lock().unwrap();
                h.observe(&worker, v);
                h.model(&worker, &job)?;
                if !h.eligible(&worker, consent) {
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
            providers::execute(&worker, &job.kind, &job.source, &model, &job.effort)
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
        h.busy = false;
        if worker == "grok" {
            h.probes["grok"]["checked"] = json!(0);
            drop(h);
            refresh(hub)
        }
    });
    Ok(reply)
}
fn api(hub: Shared, path: &str, body: &str) -> Result<Value> {
    match path {
        "/api/identity" => Ok(agent::identity()),
        "/api/agent" => agent::route(hub, serde_json::from_str(body)?),
        "/api/connection" => Ok(agent::connection()),
        "/api/state" => hub.lock().unwrap().state(),
        "/api/analytics" => hub.lock().unwrap().analytics(),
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
            if h.config.version != cfg.version {
                return Err("策略已更新，请刷新页面后重试".into());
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
                || req.body_length().unwrap_or(99999) > 50000))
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
