use super::*;
use std::path::Path;

const UNIFIED_SESSION: &str = ".gemini/antigravity-unified-session";

pub(super) fn worker_home(dir: &Path, profile: &Path) -> Result<PathBuf> {
    let home = dir.join("profile");
    fs::create_dir(&home)?;
    // agy 1.6.1 selects Windows unified login via an empty marker. Only mirror
    // that mode; agy itself handles authentication, without sharing the profile.
    match fs::symlink_metadata(profile.join(UNIFIED_SESSION)) {
        Ok(meta) if meta.is_file() && meta.len() == 0 => {
            fs::create_dir(home.join(".gemini"))?;
            fs::File::create_new(home.join(UNIFIED_SESSION))?;
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
        _ => return Err("Antigravity 统一登录标记不可用，请检查 CLI 版本和登录状态".into()),
    }
    Ok(home)
}

fn models(raw: &str) -> Result<Vec<Value>> {
    // agy models prints one slug and display name per line, including effort in the slug.
    let items = raw.lines().filter_map(|line| {
        let (id, label) = line.trim().split_once('\t')?;
        (id.starts_with("gemini-") && allowed_id(id) && !id.contains(['/', ':']))
            .then(|| json!({"id":id,"name":label.trim()}))
    });
    catalog(&Value::Array(items.collect()))
}

fn quota(raw: &str) -> Result<Value> {
    let v: Value = serde_json::from_str(raw)?;
    if v["status"] != "SUCCESS" || v["command"]["name"] != "usage" {
        return Err("Antigravity 额度查询失败".into());
    }
    // Group descriptions are prose, not a stable slug mapping. Use the tightest
    // window across groups rather than assuming every model has the first quota.
    let groups = v["command"]["data"]["groups"]
        .as_array()
        .ok_or("缺少额度组")?;
    let mut lowest = None;
    for group in groups {
        let buckets = group["buckets"]
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or("额度组不完整")?;
        for b in buckets {
            let fraction = b["remaining_fraction"]
                .as_f64()
                .filter(|n| (0.0..=1.0).contains(n))
                .ok_or("无效剩余额度")?;
            let reset =
                DateTime::parse_from_rfc3339(b["reset_time"].as_str().ok_or("无重置时间")?)?
                    .timestamp();
            if reset <= now() {
                return Err("额度已过期".into());
            }
            if lowest.is_none_or(|(n, _, _)| fraction < n) {
                lowest = Some((fraction, reset, &b["window"]));
            }
        }
    }
    let (fraction, reset, period) = lowest.ok_or("无可用额度")?;
    Ok(json!({"left":fraction * 100.0,"reset":reset,"period":period}))
}

pub(super) fn probe() -> Result<Value> {
    run("antigravity", &["login", "--status"], "", 10)?;
    let list = models(&run("antigravity", &["models"], "", 20)?)?;
    let mut state = run("antigravity", &["usage", "--json"], "", 20)
        .and_then(|raw| quota(&raw))
        .unwrap_or_else(|_| json!({}));
    state["online"] = json!(true);
    state["models"] = json!(list);
    Ok(state)
}

// CLI errors may echo user input. Only expose recognized, fixed diagnostics.
pub(super) fn failure(raw: &str) -> &'static str {
    for line in raw.lines() {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if event["event"] != "result" {
            continue;
        }
        let error = event["result"]["error"].as_str().unwrap_or_default();
        if error.contains("User location is not supported") {
            return "Antigravity：Google 暂不支持当前地区使用此 API，未重试";
        }
        if error.contains("RESOURCE_EXHAUSTED") {
            return "Antigravity 额度或请求频率受限，未重试";
        }
    }
    "Antigravity 调用失败，请检查登录、模型权限和网络，未重试"
}

fn output(raw: &str, model: &str) -> Result<Output> {
    let mut events = raw
        .lines()
        .filter(|s| !s.trim().is_empty())
        .map(serde_json::from_str::<Value>);
    let start = events.next().ok_or("Antigravity 未返回会话")??;
    if start["event"] != "init"
        || start["init"]["model"] != model
        || start["init"]["permission_mode"] != "strict"
    {
        return Err("Antigravity 模型或权限模式不符".into());
    }
    let mut result = None;
    for event in events {
        let v = event?;
        if result.is_some() {
            return Err("Antigravity 返回多余事件".into());
        }
        match v["event"].as_str() {
            Some("step_update")
                if v["step_update"]["step_type"] != "tool"
                    && v["step_update"]["tool_name"].is_null() =>
            {
                ()
            }
            Some("result") => result = Some(v),
            _ => return Err("Antigravity 返回工具调用或未知事件，未采用结果".into()),
        }
    }
    let end = result.ok_or("Antigravity 未返回结果")?;
    let r = &end["result"];
    let text = r["response"].as_str().unwrap_or_default().trim();
    if r["status"] != "SUCCESS" {
        return Err(failure(raw).into());
    }
    if r["num_turns"] != 1
        || start["conversation_id"].as_str().is_none_or(str::is_empty)
        || r["conversation_id"] != start["conversation_id"]
        || text.is_empty()
        || text.len() > 160000
    {
        return Err("Antigravity 未成功返回单轮结果".into());
    }
    Ok(Output {
        text: text.to_owned(),
        tokens: r["usage"]["total_tokens"].as_i64().filter(|n| *n >= 0),
        credits: None,
    })
}

#[cfg(not(test))]
pub(super) fn execute(prompt: &str, model: &str) -> Result<Output> {
    let input = json!({"event":"user","message":{"content":prompt}});
    let raw = run(
        "antigravity",
        &[
            "--no-server",
            "--disable-slash-commands",
            "--settings",
            r#"{"agentMode":"plan","toolPermission":"strict","useG1Credits":false,"allowNonWorkspaceAccess":false}"#,
            "--model",
            model,
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--print-timeout",
            "110s",
        ],
        &format!("{input}\n"),
        120,
    )?;
    output(&raw, model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_home_only_mirrors_empty_login_marker() {
        let root = env::temp_dir().join(format!(
            "AIHub-agy-test-{}-{}",
            std::process::id(),
            Utc::now().timestamp_nanos_opt().unwrap()
        ));
        fs::create_dir(&root).unwrap();
        let user = root.join("user");
        fs::create_dir_all(user.join(".gemini")).unwrap();
        fs::write(user.join(".gemini/GEMINI.md"), "unrelated").unwrap();
        let prepare = |name: &str| {
            let dir = root.join(name);
            fs::create_dir(&dir).unwrap();
            worker_home(&dir, &user)
        };
        let legacy = prepare("legacy").unwrap();
        assert_eq!(fs::read_dir(legacy).unwrap().count(), 0);
        fs::File::create_new(user.join(UNIFIED_SESSION)).unwrap();
        let unified = prepare("unified").unwrap();
        assert_eq!(fs::read_dir(unified.join(".gemini")).unwrap().count(), 1);
        assert_eq!(
            fs::metadata(unified.join(UNIFIED_SESSION)).unwrap().len(),
            0
        );
        fs::write(user.join(UNIFIED_SESSION), "unknown format").unwrap();
        assert!(prepare("changed").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exact_catalog_only() {
        let list = models("Fetching available models...\ncustom:test\tOther\ngemini-4-hydrogen-low\tGemini Hydrogen (Low)\r\ngemini-4-hydrogen-low\tDuplicate").unwrap();
        assert_eq!(
            Value::Array(list),
            json!([{"id":"gemini-4-hydrogen-low","name":"Gemini Hydrogen (Low)","efforts":[]}])
        );
        assert!(models("auto\tAuto").is_err());
    }

    #[test]
    fn binding_window_and_invalid_quota() {
        let reset = (Utc::now() + chrono::Duration::days(1)).to_rfc3339();
        let mut sample = json!({"status":"SUCCESS","command":{"name":"usage","data":{"groups":[
            {"buckets":[{"remaining_fraction":0.8,"reset_time":reset}]},
            {"buckets":[{"remaining_fraction":0.25,"reset_time":reset,"window":"weekly"}]}
        ]}}});
        let q = quota(&sample.to_string()).unwrap();
        assert_eq!(q["left"], 25.);
        assert_eq!(q["period"], "weekly");
        for bad in [Value::Null, json!(-0.5), json!(1.1)] {
            sample["command"]["data"]["groups"][1]["buckets"][0]["remaining_fraction"] = bad;
            assert!(quota(&sample.to_string()).is_err());
        }
    }

    #[test]
    fn location_diagnostic_does_not_echo_input() {
        let raw = json!({"event":"result","result":{"status":"ERROR","error":"FAILED_PRECONDITION (code 400): User location is not supported for the API use. sample"}}).to_string();
        assert!(failure(&raw).contains("当前地区"));
        assert!(!failure(&raw).contains("sample"));
    }

    #[test]
    fn strict_single_result() {
        let init = json!({"event":"init","conversation_id":"a","init":{"model":"gemini-x","permission_mode":"strict"}});
        let end = json!({"event":"result","result":{"conversation_id":"a","status":"SUCCESS","num_turns":1,"response":" OK\n","usage":{"total_tokens":23}}});
        let raw = format!("{init}\n{end}");
        let good = output(&raw, "gemini-x").unwrap();
        assert_eq!(good.text, "OK");
        assert_eq!(good.tokens, Some(23));
        assert!(output(&raw, "gemini-y").is_err());
        for bad in [
            format!("{raw}\n{end}"),
            raw.replace("SUCCESS", "ERROR"),
            raw.replace("strict", "auto"),
            format!(
                "{init}\n{}\n{end}",
                json!({"event":"step_update","step_update":{"step_type":"tool"}})
            ),
        ] {
            assert!(output(&bad, "gemini-x").is_err());
        }
    }
}
