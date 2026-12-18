use super::*;

// Keep the decision trail separate from jobs: previews and skips never consume quota.
fn trim(db: &Connection) -> Result<()> {
    db.execute(
        "DELETE FROM activity WHERE id <= (SELECT max(id) FROM activity) - 300",
        [],
    )?;
    Ok(())
}

pub(super) fn route(db: &Connection, plan: &routing::Plan, job: Option<i64>) -> Result<()> {
    let event = if job.is_some() { "dispatch" } else { "preview" };
    db.execute(
        "INSERT INTO activity(at,event,controller,kind,worker,model,reason,job)
                VALUES(?,?,?,?,?,?,?,?)",
        params![
            now(),
            event,
            plan.review,
            plan.kind,
            plan.worker,
            plan.model,
            plan.reason,
            job
        ],
    )?;
    trim(db)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct LocalDecision {
    kind: String,
    reason: String,
}

pub(super) fn stay_local(h: &Hub, decision: LocalDecision) -> Result<Value> {
    if !KINDS.contains(&decision.kind.as_str()) {
        return Err("未知任务类型".into());
    }
    let reason = match decision.reason.as_str() {
        "authorization" => "缺少外发授权",
        "budget" => "费用不在授权范围内",
        "quality" => "同类任务采用记录不佳",
        "verification" => "核验成本过高",
        "unavailable" => "当前没有可用的授权路线",
        _ => return Err("仅接受固定的本地处理原因".into()),
    };
    h.db.execute(
        "INSERT INTO activity(at,event,controller,kind,reason) VALUES(?,'local',?,?,?)",
        params![now(), h.controller(), decision.kind, reason],
    )?;
    trim(&h.db)?;
    Ok(json!({"sent":false,"local":true}))
}

pub(super) fn recent(db: &Connection) -> Result<Value> {
    let mut stmt = db.prepare(
        "SELECT a.at,a.event,a.controller,a.kind,a.worker,a.model,a.reason,a.job,j.state
        FROM activity a LEFT JOIN jobs j ON j.id=a.job ORDER BY a.id DESC LIMIT 300",
    )?;
    let rows=stmt.query_map([],|r|Ok(json!({
        "at":r.get::<_,i64>(0)?,"event":r.get::<_,String>(1)?,"controller":r.get::<_,String>(2)?,
        "kind":r.get::<_,String>(3)?,"worker":r.get::<_,Option<String>>(4)?,
        "model":r.get::<_,Option<String>>(5)?,"reason":r.get::<_,String>(6)?,
        "job":r.get::<_,Option<i64>>(7)?,"state":r.get::<_,Option<String>>(8)?
    })))?;
    Ok(json!(rows.collect::<rusqlite::Result<Vec<_>>>()?))
}
