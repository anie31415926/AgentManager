use super::*;
use std::collections::HashSet;

pub const FREE: &str = "hy4flash-free";

// Kimi K3.1 Pro public model card, max effort. Do not extrapolate to aliases or other effort levels.
const BENCHMARKS: [(&str, f64, f64); 3] = [
    ("person-kimi-k3-1-pro-261111", 75.5, 64.4),
    ("person-deepseek-v4-1-flash-261017", 77., 40.4),
    ("person-glm-5-3-261111", 66.9, 31.1),
];
fn benchmark(worker: &str, model: &str, effort: &str, kind: &str) -> Option<(&'static str, f64)> {
    if worker != "doubao" || effort != "max" {
        return None;
    }
    let &(_, swe, office) = BENCHMARKS.iter().find(|x| x.0 == model)?;
    match kind {
        "tests" | "annotate" => Some(("DeepSWE v1.1", swe)),
        "extract" | "summary" => Some(("OfficeQA Pro v2", office)),
        _ => None,
    }
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Budget {
    Free,
    #[default]
    Economy,
    Balanced,
    Quality,
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Pricing {
    pub budget: Budget,
    pub free_until: i64,
    pub limits: BTreeMap<String, Limits>,
    pub rates: Vec<Rate>,
    pub explore: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub strict: bool,
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    pub single: f64,
    pub daily: f64,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rate {
    pub worker: String,
    pub model: String,
    pub effort: String,
    pub base: f64,
    pub multiplier: f64,
    pub allow: bool,
    pub strengths: Vec<String>,
}
fn is_false(b: &bool) -> bool {
    !b
}

impl Pricing {
    // The same check applies to automatic, pinned, manual and batch routes.
    pub(super) fn credit_guard(
        &self,
        id: &str,
        estimate: Option<f64>,
        spent: f64,
        unknown: i64,
    ) -> std::result::Result<(), &'static str> {
        let limits = self.limits.get(id);
        if self.strict {
            if !estimate.is_some_and(|n| n.is_finite() && n > 0.) {
                return Err("严格费用保护：缺少有效估价，请设置价格档案");
            }
            if !limits.is_some_and(|l| l.single > 0. && l.daily > 0.) {
                return Err("严格费用保护：请设置单笔和每日积分上限");
            }
        }
        if let Some(l) = limits {
            if l.single > 0. && estimate.is_none_or(|n| n > l.single + 1e-9) {
                return Err("预估超出单笔积分上限或费用未知");
            }
            if l.daily > 0. && (unknown > 0 || estimate.is_none_or(|n| spent + n > l.daily + 1e-9))
            {
                return Err("预估超出每日积分上限或今日有未知费用");
            }
        }
        Ok(())
    }
    pub(super) fn grok_guard(&self, v: &Value) -> bool {
        !self.strict || matches!(v["billing"].as_str(), Some("disabled" | "off"))
    }
    pub fn valid(&self) -> bool {
        let mut seen = HashSet::new();
        let credit = |s: &str| matches!(s, "doubao" | "workbuddy");
        self.free_until >= 0
            && self.free_until <= now() + 366 * 86400
            && self.rates.len() <= 200
            && self.limits.iter().all(|(k, l)| {
                credit(k) && (0.0..=1e7).contains(&l.single) && (0.0..=1e7).contains(&l.daily)
            })
            && self.rates.iter().all(|r| {
                credit(&r.worker)
                    && r.model != FREE
                    && !r.model.is_empty()
                    && r.model.len() < 128
                    && (r.effort.is_empty()
                        || (r.worker == "doubao"
                            && ["low", "medium", "high", "xhigh", "max"]
                                .contains(&r.effort.as_str())))
                    && seen.insert((&r.worker, &r.model, &r.effort))
                    && (0.0001..=1e6).contains(&r.base)
                    && (0.01..=1000.).contains(&r.multiplier)
                    && r.strengths.len() <= KINDS.len()
                    && r.strengths
                        .iter()
                        .all(|kind| KINDS.contains(&kind.as_str()))
            })
    }
    pub fn portable(&mut self) {
        self.free_until = 0;
        self.explore = false;
        for r in &mut self.rates {
            r.allow = false
        }
    }
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    #[serde(skip)]
    pub trial: bool,
    pub review: String,
    pub controller_model: String,
    pub worker: String,
    pub model: String,
    pub label: String,
    pub effort: String,
    pub kind: String,
    pub budget: Budget,
    pub policy_version: u64,
    pub reason: String,
    pub estimate: Option<f64>,
    pub price_source: &'static str,
    pub reviews30d: Option<Value>,
    pub exploration: bool,
    #[serde(skip)]
    pub consent: bool,
    #[serde(skip)]
    score: f64,
}
impl Plan {
    pub fn preview(&self) -> Value {
        let mut v = json!(self);
        v["sent"] = json!(false);
        v
    }
}

impl Hub {
    // Never pool Doubao quotas with WorkBuddy credits. Unknown older jobs stay visible.
    fn spent(&self, worker: &str) -> Result<(f64, i64)> {
        Ok(self.db.query_row(
            "SELECT coalesce(sum(coalesce(u.credits,d.estimate)),0),
          count(*)-count(coalesce(u.credits,d.estimate)) FROM jobs j
          LEFT JOIN codebuddy_usage u ON u.job=j.id LEFT JOIN decisions d ON d.job=j.id
          WHERE j.day=? AND j.worker=?",
            params![today(), worker],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?)
    }
    pub fn free_active(&self) -> bool {
        self.config.pricing.free_until > now() + 120
            && now() - self.probes["workbuddy"]["checked"].as_i64().unwrap_or(0) <= 660
            && self.probes["workbuddy"]["online"] == true
            && self.probes["workbuddy"]["models"]
                .as_array()
                .is_some_and(|ms| ms.iter().any(|m| m["id"] == FREE))
    }
    pub fn costs(&self) -> Result<Value> {
        let mut v = json!({"freeActive":self.free_active(),"benchmarks":BENCHMARKS});
        for id in ["doubao", "workbuddy"] {
            let (spent, unknown) = self.spent(id)?;
            v[id] = json!({"accounted":spent,"unknown":unknown});
        }
        let from = (Local::now() - chrono::Duration::days(29))
            .format("%Y-%m-%d")
            .to_string();
        let mut q = self.db.prepare(
            "SELECT worker,model,coalesce(effort,''),count(*),avg(credits),avg(elapsed)
          FROM jobs j JOIN runs r ON r.job=j.id LEFT JOIN codebuddy_usage u ON u.job=j.id
          WHERE day>=? AND state='done' GROUP BY worker,model,coalesce(effort,'')",
        )?;
        v["samples"]=json!(q.query_map([from],|r|Ok(json!({"worker":r.get::<_,String>(0)?,"model":r.get::<_,String>(1)?,
            "effort":r.get::<_,String>(2)?,"calls":r.get::<_,u32>(3)?,"mean":r.get::<_,Option<f64>>(4)?,"ms":r.get::<_,Option<f64>>(5)?})))?.collect::<rusqlite::Result<Vec<_>>>()?);
        Ok(v)
    }
    pub fn plan(&self, job: &Job, agent: bool, occupied: &[String]) -> Result<Plan> {
        let prices = &self.config.pricing;
        let tier = job.budget.unwrap_or(prices.budget);
        let trial = agent && self.trial();
        if trial
            && (matches!(tier, Budget::Balanced | Budget::Quality)
                || (job.engineering() && job.kind != "fixtures"))
        {
            return Err("Codex 试派仅限经济或免费档的公开文本与虚构数据".into());
        }
        let auto = job.worker == "auto";
        let preferred = self
            .config
            .preferred
            .as_deref()
            .filter(|_| auto && tier != Budget::Free);
        if prices.budget == Budget::Free && tier != Budget::Free {
            return Err("全局仅免费，不能切换收费档".into());
        }
        if auto && self.config.mode == "manual" {
            return Err("策略要求指定执行端".into());
        }
        if !auto && !IDS[1..].contains(&job.worker.as_str()) {
            return Err("无效执行端".into());
        }
        if job.worker == self.controller() {
            return Err("主控不能向自己派单".into());
        }
        let manual = !agent && !auto && job.confirm;
        let mut choices = Vec::new();
        let mut last_error = "没有符合当前档位、额度与权限的模型";
        for &id in &IDS[1..] {
            if (!auto && job.worker != id) || occupied.iter().any(|x| x == id) {
                continue;
            }
            // The effort is part of the agy slug. Only the saved model is approved
            // for automatic selection and pinned Agent submissions.
            if id == "antigravity" && !manual {
                if !self.config.antigravity_auto {
                    if !auto {
                        return Err("Antigravity 自动调度未开启，请在工作台逐单确认".into());
                    }
                    continue;
                }
                if job
                    .model
                    .as_ref()
                    .is_some_and(|m| *m != self.config.models[id])
                {
                    if !auto {
                        return Err("Antigravity 自动调度仅限策略中的默认模型".into());
                    }
                    continue;
                }
            }
            if trial && !self.trial_worker(id) {
                last_error = "Grok 超额计费未确认关闭，不参与 Codex 经济试派";
                continue;
            }
            let p = self.info(id);
            let calls = p["calls"].as_u64().unwrap_or(100);
            if calls >= self.config.caps[id] as u64 || !self.eligible(id, true) {
                continue;
            }
            let configured = &self.config.models[id];
            let default = if id == "workbuddy" && tier == Budget::Free {
                FREE
            } else {
                configured
            };
            let mut candidates =
                vec![(job.model.as_deref().unwrap_or(default), job.effort.as_str())];
            if job.model.is_none() && auto && job.effort.is_empty() {
                if id == "workbuddy" && default != FREE && self.free_active() {
                    candidates.push((FREE, ""))
                }
                if configured != FREE && matches!(tier, Budget::Balanced | Budget::Quality) {
                    for r in prices.rates.iter().filter(|r| r.worker == id && r.allow) {
                        let pair = (r.model.as_str(), r.effort.as_str());
                        if !candidates.contains(&pair) {
                            candidates.push(pair)
                        }
                    }
                }
            }
            let (spent, unknown) = self.spent(id)?;
            for (model, effort) in candidates {
                let free = id == "workbuddy" && model == FREE;
                if tier == Budget::Free && !free {
                    continue;
                }
                if free && !self.free_active() {
                    last_error = "限免未确认、目录缺失或剩余不足两分钟";
                    continue;
                }
                if !effort.is_empty() && id != "doubao" {
                    continue;
                }
                let Some(entry) = p["models"]
                    .as_array()
                    .and_then(|a| a.iter().find(|m| m["id"] == model))
                else {
                    continue;
                };
                if !effort.is_empty()
                    && !entry["efforts"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|x| x == effort))
                {
                    continue;
                }
                let rate = prices
                    .rates
                    .iter()
                    .find(|r| r.worker == id && r.model == model && r.effort == effort);
                let subscription = matches!(id, "grok" | "antigravity");
                let premium = !subscription
                    && !free
                    && (model != providers::default_model(id) || !matches!(effort, "" | "low"));
                let approved = matches!(tier, Budget::Balanced | Budget::Quality)
                    && rate.is_some_and(|r| r.allow);
                if premium && !manual && !approved {
                    last_error = "高价或未知档位需要授权价格档案与均衡/质量档";
                    continue;
                }
                if trial && (premium || (!free && !subscription && !self.config.credits)) {
                    continue;
                }
                if (auto || trial)
                    && !free
                    && id == "workbuddy"
                    && !self.verified_model(model)
                    && p["transport"] == "codebuddy-cli"
                {
                    continue;
                }
                let consent = manual
                    || free
                    || ((!job.engineering() || (trial && job.kind == "fixtures"))
                        && (self.credits_allowed(id, model) || (approved && p["left"].is_null())));
                if !self.eligible(id, consent) {
                    continue;
                }
                let (mean,elapsed):(Option<f64>,Option<f64>)=self.db.query_row(
                    "SELECT avg(u.credits),avg(j.elapsed) FROM jobs j JOIN runs r ON r.job=j.id LEFT JOIN codebuddy_usage u ON u.job=j.id
                    WHERE j.worker=? AND r.model=? AND coalesce(r.effort,'')=? AND j.kind=? AND j.state='done' AND j.time>=?",
                    params![id,model,effort,job.kind,now()-30*86400], |r|Ok((r.get(0)?,r.get(1)?)))?;
                let (estimate, source) = if free {
                    (Some(0.), "promotion")
                } else if subscription {
                    (None, "subscription")
                } else if let Some(r) = rate {
                    let price = r.base * r.multiplier;
                    if let Some(observed) = mean.filter(|n| *n > price) {
                        (Some(observed), "observed")
                    } else {
                        (Some(price), "profile")
                    }
                } else if let Some(n) = mean.filter(|n| *n > 0.) {
                    (Some(n), "observed")
                } else {
                    (None, "unknown")
                };
                if id == "grok" {
                    if !prices.grok_guard(&p) {
                        last_error = "严格费用保护：未确认 Grok 已关闭超额计费";
                        continue;
                    }
                } else if !free && !subscription {
                    if let Err(reason) = prices.credit_guard(id, estimate, spent, unknown) {
                        last_error = reason;
                        continue;
                    }
                }
                let history = self.reviews(Some((id, model, &job.kind)))?.pop();
                let n = history
                    .as_ref()
                    .and_then(|r| r["reviewed"].as_f64())
                    .unwrap_or_default();
                let mut feedback = 0.;
                if let Some(h) = &history {
                    if (auto || trial)
                        && n >= 3.
                        && h["rejected"].as_f64().unwrap_or_default() * 2. >= n
                    {
                        continue;
                    }
                    feedback = (h["accepted"].as_f64().unwrap_or_default()
                        - h["rejected"].as_f64().unwrap_or_default())
                        / (n + 3.);
                }
                let fit = rate.is_some_and(|r| r.strengths.contains(&job.kind));
                let left = p["left"].as_f64().unwrap_or_default();
                let tie = match self.config.mode.as_str() {
                    "daily" if !job.engineering() && !subscription => 2. - calls as f64 / 100.,
                    "balance" => left / 100.,
                    _ => {
                        left / 100.
                            / (1.
                                + (p["reset"].as_i64().unwrap_or(now()) - now()).max(0) as f64
                                    / 86400.)
                    }
                };
                // Compare costs as a ratio to each platform's own reference, never raw cross-platform units.
                let baseline = prices
                    .rates
                    .iter()
                    .find(|r| {
                        r.worker == id
                            && r.model == providers::default_model(id)
                            && r.effort.is_empty()
                    })
                    .map(|r| r.base * r.multiplier);
                let relative = match (estimate, baseline) {
                    (Some(cost), Some(base)) => (cost / base).clamp(0.1, 20.),
                    _ => rate.map_or(1., |r| r.multiplier.clamp(0.1, 20.)),
                };
                let penalty = if free {
                    0.
                } else if subscription {
                    3.
                } else {
                    relative + if premium { 1. } else { 0. }
                };
                let prior = benchmark(id, model, effort, &job.kind);
                let quality = feedback * 10.
                    + if fit { 4. } else { 0. }
                    + prior.map_or(0., |(_, v)| (v - 50.) / 100. / (1. + n));
                let score = tie
                    + match tier {
                        Budget::Free => 0.,
                        Budget::Economy => {
                            (if free {
                                100.
                            } else if subscription {
                                -50.
                            } else {
                                0.
                            }) + feedback * 3.
                                - penalty
                        }
                        Budget::Balanced => {
                            quality - penalty * 2. - elapsed.unwrap_or(0.).min(120000.) / 60000.
                        }
                        Budget::Quality => quality - penalty * 0.25,
                    };
                let cost = if free {
                    "限免已手动确认"
                } else if id == "antigravity" {
                    "共享额度 · 禁用额外 AI 积分"
                } else if id == "grok" {
                    "订阅额度"
                } else if premium {
                    "单独授权模型"
                } else {
                    "Flash 经济候选"
                };
                let mut reason = vec![cost.to_owned()];
                if !job.instruction.trim().is_empty() {
                    reason.push("自定义要求".into());
                }
                if let Some(target) = preferred {
                    let name = match target {
                        "grok" => "Grok",
                        "antigravity" => "Antigravity",
                        "workbuddy" => "WorkBuddy",
                        _ => "豆包",
                    };
                    if id == target {
                        reason.push(format!("首选 {name}"));
                    } else if occupied.iter().any(|x| x == target) {
                        reason.push(format!("首选 {name} 已分配给同批任务"));
                    } else {
                        reason.push(format!("首选 {name} 不符合本次条件"));
                    }
                }
                if subscription {
                    reason.push(format!("剩余 {left:.1}% · 保护线 {}%", self.config.reserve));
                    if p["billing"] == "unlimited" {
                        reason.push("平台超额计费不限额".into());
                    }
                }
                if let Some((name, score)) = prior {
                    reason.push(format!("{name} {score:.1}（弱参考）"))
                }
                if fit {
                    reason.push("匹配擅长任务".into())
                }
                if n > 0. {
                    reason.push(format!("{n} 次同类评价"))
                }
                if let Some(cost) = estimate {
                    let unit = if id == "workbuddy" {
                        "通用积分"
                    } else {
                        "豆包积分"
                    };
                    let basis = match source {
                        "observed" => "同类实扣均值",
                        "profile" => "档案估价",
                        _ => "预计",
                    };
                    let amount = if cost > 0. && cost < 0.001 {
                        "<0.001".to_string()
                    } else {
                        format!("{cost:.3}")
                    };
                    reason.push(format!("{basis} {amount} {unit}"))
                } else if !subscription {
                    reason.push("价格未知".into())
                }
                choices.push(Plan {
                    trial,
                    review: self.controller().into(),
                    controller_model: self.config.controller_model.clone(),
                    worker: id.into(),
                    model: model.into(),
                    label: entry["name"].as_str().unwrap_or(model).into(),
                    effort: effort.into(),
                    kind: job.kind.clone(),
                    budget: tier,
                    policy_version: self.config.version,
                    reason: reason.join(" · "),
                    estimate,
                    price_source: source,
                    reviews30d: history,
                    exploration: false,
                    consent,
                    score,
                });
            }
        }
        // Preference orders eligible candidates, never bypasses a filter or changes a pinned route.
        let first = |plan: &Plan| preferred == Some(plan.worker.as_str());
        choices.sort_by(|a, b| {
            first(b)
                .cmp(&first(a))
                .then_with(|| b.score.total_cmp(&a.score))
        });
        let mut iter = choices.into_iter();
        let best = iter.next().ok_or(if tier == Budget::Free {
            "仅免费：没有已确认且可用的免费模型，未转为收费"
        } else {
            last_error
        })?;
        // Deterministic tenth opportunity, never charge more to collect a sample.
        if auto
            && prices.explore
            && !job.engineering()
            && matches!(tier, Budget::Balanced | Budget::Quality)
            && (self.count()? + occupied.len() as u32) % 10 == 9
            && best.reviews30d.is_some()
        {
            if let Some(mut other) = iter.find(|x| {
                x.worker == best.worker
                    && x.reviews30d.is_none()
                    && x.estimate.zip(best.estimate).is_some_and(|(a, b)| a <= b)
            }) {
                other.exploration = true;
                other.reason.push_str(" · 同平台低成本探索");
                return Ok(other);
            }
        }
        Ok(best)
    }
    pub fn verified_model(&self, model: &str) -> bool {
        self.db.query_row("SELECT state='done' AND codebuddy_usage.job IS NOT NULL FROM jobs JOIN runs ON runs.job=jobs.id LEFT JOIN codebuddy_usage ON codebuddy_usage.job=jobs.id WHERE worker='workbuddy' AND model=? AND state!='running' ORDER BY jobs.id DESC LIMIT 1",
          [model],|r|r.get(0)).unwrap_or(false)
    }
}
