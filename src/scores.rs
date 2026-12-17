use super::*;
use rusqlite::OptionalExtension;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rating {
    quality: u8,
    fit: u8,
    efficiency: u8,
    #[serde(default)]
    note: String,
}

impl Rating {
    fn encode(&self) -> Result<String> {
        if ![self.quality, self.fit, self.efficiency]
            .iter()
            .all(|n| (1..=5).contains(n))
            || self.note.chars().count() > 300
        {
            return Err("三个维度均需 1 至 5 星，评语最多 300 字".into());
        }
        Ok(serde_json::to_string(self)?)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Reflection {
    key: String,
    title: String,
    reflection: Rating,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Edit {
    Create {
        title: String,
        rating: Rating,
    },
    Update {
        id: i64,
        revision: u32,
        rating: Rating,
    },
    Retract {
        id: i64,
        revision: u32,
    },
    Delete {
        id: i64,
        revision: u32,
    },
}

fn title(s: &str) -> Result<&str> {
    let text = s.trim();
    if text.is_empty() || text.chars().count() > 80 || text.contains(['\n', '\r']) {
        return Err("交付名称需为 1 至 80 字的单行文本".into());
    }
    Ok(text)
}

fn read_rating(row: &rusqlite::Row, col: usize) -> rusqlite::Result<Option<Value>> {
    row.get::<_, Option<String>>(col)?
        .map(|s| {
            serde_json::from_str(&s).map_err(|e| {
                rusqlite::Error::FromSqlConversionFailure(
                    col,
                    rusqlite::types::Type::Text,
                    Box::new(e),
                )
            })
        })
        .transpose()
}

impl Hub {
    // A reflection cannot overwrite a human rating or create a worker job.
    pub(super) fn reflect(&self, entry: Reflection) -> Result<Value> {
        if !agent::valid_name(&entry.key) || entry.reflection.note.trim().is_empty() {
            return Err("自评需要独立标识和具体复盘说明".into());
        }
        let label = title(&entry.title)?;
        let text = entry.reflection.encode()?;
        let prior = self
            .db
            .query_row(
                "SELECT id,title,reflection FROM codex_work WHERE ref=?",
                [&entry.key],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()?;
        if let Some((id, old, review)) = prior {
            if old != label || review != text {
                return Err("该交付已复盘，未覆盖原记录".into());
            }
            return Ok(json!({"id":id,"reused":true}));
        }
        self.db.execute(
            "INSERT INTO codex_work(ref,day,at,title,reflection) VALUES(?,?,?,?,?)",
            params![entry.key, today(), now(), label, text],
        )?;
        Ok(json!({"id":self.db.last_insert_rowid(),"reused":false}))
    }

    pub(super) fn rate(&self, edit: Edit) -> Result<Value> {
        let changed=match edit {
            Edit::Create{title:label,rating}=>self.db.execute(
                "INSERT INTO codex_work(day,at,title,rating) VALUES(?,?,?,?)",
                params![today(),now(),title(&label)?,rating.encode()?])?,
            Edit::Update{id,revision,rating}=>self.db.execute(
                "UPDATE codex_work SET rating=?,revision=revision+1 WHERE id=? AND revision=?",
                params![rating.encode()?,id,revision])?,
            Edit::Retract{id,revision}=>self.db.execute(
                "UPDATE codex_work SET rating=NULL,revision=revision+1 WHERE id=? AND revision=? AND reflection IS NOT NULL AND rating IS NOT NULL",
                params![id,revision])?,
            Edit::Delete{id,revision}=>self.db.execute(
                "DELETE FROM codex_work WHERE id=? AND revision=?",params![id,revision])?,
        };
        if changed != 1 {
            return Err("记录已变化，请刷新后重试".into());
        }
        Ok(json!({"ok":true}))
    }

    pub(super) fn feedback(&self) -> Result<Value> {
        let mut stmt=self.db.prepare("SELECT day,title,rating FROM codex_work WHERE rating IS NOT NULL ORDER BY id DESC LIMIT 5")?;
        let records = stmt
            .query_map([], |r| {
                Ok(
                    json!({"day":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,
            "rating":read_rating(r,2)?}),
                )
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!({"feedback":records}))
    }

    pub(super) fn scores(&self, days: i64) -> Result<Value> {
        if !matches!(days, 7 | 30 | 90) {
            return Err("仅支持 7、30 或 90 天".into());
        }
        let from = (Local::now().date_naive() - chrono::Duration::days(days - 1)).to_string();
        let mut stmt=self.db.prepare(
            "SELECT id,at,title,reflection,rating,revision FROM codex_work WHERE day>=? ORDER BY id DESC")?;
        let records=stmt.query_map([&from],|r|Ok(json!({
            "id":r.get::<_,i64>(0)?,"at":r.get::<_,i64>(1)?,"title":r.get::<_,String>(2)?,
            "reflection":read_rating(r,3)?,"rating":read_rating(r,4)?,"revision":r.get::<_,u32>(5)?
        })))?.collect::<rusqlite::Result<Vec<_>>>()?;
        let mut stmt=self.db.prepare(
            "SELECT j.worker,r.model,j.kind,count(*),count(v.job),
              count(CASE WHEN verdict='accepted' THEN 1 END),count(CASE WHEN verdict='edited' THEN 1 END),
              count(CASE WHEN verdict='rejected' THEN 1 END),count(CASE WHEN reviewer='Web' THEN 1 END)
             FROM jobs j JOIN runs r ON r.job=j.id LEFT JOIN reviews v ON v.job=j.id
             WHERE j.day>=? AND j.state='done' GROUP BY j.worker,r.model,j.kind
             ORDER BY count(v.job) DESC,j.worker,r.model,j.kind")?;
        let workers=stmt.query_map([&from],|r|Ok(json!({
            "worker":r.get::<_,String>(0)?,"model":r.get::<_,String>(1)?,"kind":r.get::<_,String>(2)?,
            "done":r.get::<_,u32>(3)?,"reviewed":r.get::<_,u32>(4)?,"accepted":r.get::<_,u32>(5)?,
            "edited":r.get::<_,u32>(6)?,"rejected":r.get::<_,u32>(7)?,"human":r.get::<_,u32>(8)?
        })))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!({"days":days,"records":records,"workers":workers}))
    }
}
