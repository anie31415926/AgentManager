use super::*;
fn sample() -> Hub {
    let mut h = Hub::open(Connection::open_in_memory().unwrap()).unwrap();
    for id in IDS {
        h.probes[id] = json!({"online":true,"left":72,"reset":now()+3600,"cost":0,"checked":now(),"models":[{"id":providers::default_model(id)}]});
    }
    h
}
#[test]
fn history_and_stale_readings() {
    let mut h = sample();
    h.observe(
        "grok",
        json!({"online":true,"left":85.2,"reset":now()+3600,"cost":0,"checked":now()}),
    );
    assert_eq!(h.analytics().unwrap()["samples"][0]["left"], 85.2);
    h.observe("grok", json!({"online":false,"checked":now()}));
    assert_eq!(h.info("grok")["left"], 85.2);
    assert!(!h.eligible("grok", true));
}
#[test]
fn manual_and_consent() {
    let mut h = sample();
    h.probes["doubao"]["left"] = Value::Null;
    h.config.manual.insert(
        "doubao".into(),
        Estimate {
            left: 88.,
            reset: now() + 600,
            auto_once: false,
        },
    );
    assert!(h.choose(&job("doubao"), true).is_err());
    h.config.manual.get_mut("doubao").unwrap().auto_once = true;
    assert!(h.choose(&job("doubao"), true).is_ok());
    let mut j = job("auto");
    j.expected = Some("grok".into());
    assert!(h.choose(&j, false).is_err());
}
fn job(worker: &str) -> Job {
    Job {
        model: None,
        effort: String::new(),
        expected: None,
        kind: "summary".into(),
        source: "Hello".into(),
        worker: worker.into(),
        confirm: false,
    }
}
#[test]
fn scope() {
    let mut h = sample();
    assert!(h.choose(&job("codex"), false).is_err());
    for kind in ["plan", "design", "shell", "review"] {
        let mut j = job("auto");
        j.kind = kind.into();
        assert!(h.choose(&j, false).is_err())
    }
    h.config.mcp = false;
    assert!(h.choose(&job("auto"), true).is_err());
    h.busy = true;
    assert!(h.choose(&job("auto"), false).is_err());
}
#[test]
fn limits() {
    let mut h = sample();
    for val in [
        json!({"left":15}),
        json!({"cost":3}),
        json!({"checked":0}),
        json!({"reset":0}),
        json!({"left":null}),
    ] {
        let mut x = sample();
        x.probes["grok"]
            .as_object_mut()
            .unwrap()
            .extend(val.as_object().unwrap().clone());
        assert!(!x.eligible("grok", true));
    }
    h.config.daily = 1;
    h.db.execute("INSERT INTO jobs(day,state) VALUES(?,'failed')", [today()])
        .unwrap();
    assert!(h.choose(&job("auto"), false).is_err());
}
#[test]
fn routing() {
    let mut h = sample();
    h.config.mode = "expiry".into();
    h.probes["doubao"]["reset"] = json!(now() + 1400);
    assert_eq!(h.auto(false), Some("doubao"));
    h.config.credits = false;
    h.probes["doubao"]["left"] = Value::Null;
    let mut j = job("doubao");
    assert!(h.choose(&j, false).is_err());
    j.confirm = true;
    assert!(h.choose(&j, false).is_ok());
    assert!(h.choose(&j, true).is_err());
    h.config.enabled.insert("doubao".into(), false);
    assert!(h.choose(&j, false).is_err());
    h.config.mode = "manual".into();
    assert!(h.choose(&job("auto"), false).is_err());
}
#[test]
fn model_selection_and_gift_limits() {
    let mut h = sample();
    let mut j = job("doubao");
    h.probes["doubao"]["left"] = Value::Null;
    assert!(h.choose(&j, true).is_ok());
    j.model = Some("not-listed".into());
    assert!(h.choose(&j, true).is_err());
    h.probes["doubao"]["models"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"other","efforts":["low"]}));
    j.model = Some("other".into());
    assert!(h.choose(&j, true).is_err());
    j.confirm = true;
    assert!(h.choose(&j, false).is_ok());
    j.effort = "high".into();
    assert!(h.choose(&j, false).is_err());
    j.effort = "low".into();
    assert!(h.choose(&j, false).is_ok());
    h.config.enabled.insert("grok".into(), false);
    h.config.enabled.insert("workbuddy".into(), false);
    assert_eq!(h.auto(false), Some("doubao"));
    assert_eq!(h.auto(true), None);
}
#[test]
fn config_version_and_access() {
    let hub = Arc::new(Mutex::new(sample()));
    let mut c = hub.lock().unwrap().config.clone();
    c.enabled.insert("grok".into(), false);
    let update = serde_json::to_string(&c).unwrap();
    assert!(api(hub.clone(), "/api/config", &update).is_ok());
    assert!(api(hub.clone(), "/api/config", &update).is_err());
    let h = hub.lock().unwrap();
    assert!(h.choose(&job("grok"), false).is_err());
    assert!(h.choose(&job("grok"), true).is_err());
}
#[test]
fn daily_credits_dont_reroute_engineering() {
    let mut h = sample();
    h.config.mode = "daily".into();
    for id in ["doubao", "workbuddy"] {
        h.probes[id]["left"] = Value::Null;
    }
    h.db.execute(
        "INSERT INTO jobs(day,worker,state) VALUES(?,'workbuddy','done')",
        [today()],
    )
    .unwrap();
    assert_eq!(h.auto(false), Some("doubao"));
    assert_eq!(h.auto(true), Some("grok"));
    h.config.credits = false;
    assert_eq!(h.auto(false), Some("grok"));
    h.config.credits = true;
    h.probes["doubao"]["models"] = json!([]);
    assert_eq!(h.auto(false), Some("workbuddy"));
    h.probes["workbuddy"]["online"] = json!(false);
    assert_eq!(h.auto(false), Some("grok"));
}
#[test]
fn agent_preview_is_local_and_enforces_rules() {
    let hub = Arc::new(Mutex::new(sample()));
    let ask = |op: &str, args: Value| {
        agent::route(hub.clone(), json!({"op":op,"client":"codex","args":args}))
    };
    let v = ask("preview", json!({"kind":"proof","worker":"doubao"})).unwrap();
    assert_eq!(v["sent"], false);
    assert_eq!(v["model"], providers::default_model("doubao"));
    assert!(ask("preview", json!({"kind":"design"})).is_err());
    assert!(ask("preview", json!({"kind":"summary","confirm":true})).is_err());
    assert!(ask("dispatch", json!({"kind":"summary","source":"missing key"})).is_err());
    assert!(ask("config", json!({})).is_err());
    assert_eq!(hub.lock().unwrap().count().unwrap(), 0);
    hub.lock().unwrap().config.mcp = false;
    assert!(ask("preview", json!({"kind":"proof"})).is_err());
}
#[test]
fn agent_recovery_and_separation() {
    let h = sample();
    h.db.execute("INSERT INTO jobs(id,day,time,kind,state,origin,worker,result) VALUES(17,?,1,'proof','done','Agent:alpha','grok','example')",[today()]).unwrap();
    h.db.execute(
        "INSERT INTO runs(job,model,label) VALUES(17,'grok-4.7','Grok')",
        [],
    )
    .unwrap();
    h.db.execute(
        "INSERT INTO requests VALUES('Agent:alpha','sample-key',17)",
        [],
    )
    .unwrap();
    let hub = Arc::new(Mutex::new(h));
    let ask = |c: &str, op: &str, args: Value| {
        agent::route(hub.clone(), json!({"op":op,"client":c,"args":args}))
    };
    assert_eq!(
        ask("alpha", "result", json!({"id":17})).unwrap()["text"],
        "example"
    );
    assert!(ask("beta", "result", json!({"id":17})).is_err());
    assert!(ask("beta", "review", json!({"id":17,"verdict":"accepted"})).is_err());
    assert!(ask("alpha", "review", json!({"id":17,"verdict":"done"})).is_err());
    let preview = || ask("alpha", "preview", json!({"worker":"grok","kind":"proof"})).unwrap();
    assert!(preview()["reviews30d"].is_null());
    for value in ["accepted", "edited", "edited"] {
        ask("alpha", "review", json!({"id":17,"verdict":value})).unwrap();
    }
    let counts = preview()["reviews30d"].clone();
    assert_eq!(counts["reviewed"], 1);
    assert_eq!(counts["edited"], 1);
    assert_eq!(counts["accepted"], 0);
    assert!(ask(
        "alpha",
        "preview",
        json!({"worker":"grok","kind":"summary"})
    )
    .unwrap()["reviews30d"]
        .is_null());
    assert!(hub
        .lock()
        .unwrap()
        .reviews(Some(("grok", "other", "proof")))
        .unwrap()
        .is_empty());
    api(
        hub.clone(),
        "/api/review",
        r#"{"id":17,"verdict":"rejected"}"#,
    )
    .unwrap();
    assert!(ask("alpha", "review", json!({"id":17,"verdict":"accepted"})).is_err());
    assert_eq!(preview()["reviews30d"]["rejected"], 1);
    api(
        hub.clone(),
        "/api/review",
        r#"{"id":17,"verdict":"unrated"}"#,
    )
    .unwrap();
    assert!(preview()["reviews30d"].is_null());
    assert_eq!(ask("beta", "jobs", json!({})).unwrap()["jobs"], json!([]));
    assert_eq!(
        ask("alpha", "jobs", json!({})).unwrap()["jobs"][0]["id"],
        17
    );
    let repeated = ask(
        "alpha",
        "dispatch",
        json!({"kind":"proof","source":"test","request_id":"sample-key"}),
    )
    .unwrap();
    assert_eq!(repeated["reused"], true);
    assert_eq!(repeated["id"], 17);
    assert_eq!(hub.lock().unwrap().count().unwrap(), 1);
}
#[test]
fn no_review_for_missing_results_or_old_samples() {
    let h = sample();
    h.db.execute("INSERT INTO jobs(id,day,kind,worker,state,result) VALUES(1,'2000-01-01','proof','grok','running','test')",[]).unwrap();
    h.db.execute(
        "INSERT INTO runs(job,model,label) VALUES(1,'grok-4.7','test')",
        [],
    )
    .unwrap();
    let rating = json!({"id":1,"verdict":"accepted"});
    assert!(h.review(&rating, None).is_err());
    h.db.execute("UPDATE jobs SET state='failed'", []).unwrap();
    assert!(h.review(&rating, None).is_err());
    h.db.execute("UPDATE jobs SET state='done',result=''", [])
        .unwrap();
    assert!(h.review(&rating, None).is_err());
    h.db.execute("UPDATE jobs SET result='ok'", []).unwrap();
    h.review(&rating, None).unwrap();
    assert!(h.reviews(None).unwrap().is_empty());
}
#[test]
fn codebuddy_cli_catalog_and_snapshot() {
    let models=providers::codebuddy_models("  --model <model>  Currently supported: (deepseek-v4.1-flash, custom-local:test, auto, deepseek-v4.1-flash, next-model)\n  --other").unwrap();
    assert_eq!(models.len(), 2);
    assert!(
        providers::codebuddy_models("--model <model> No models\n  --other supported: (oops)")
            .is_err()
    );
    let stage = json!({"type":"system","_meta":{"codebuddy.ai/turnUsage":{"kind":"stage","total":{"creditStatus":"known","credits":0.06}}}});
    let snap = json!({"type":"system","_meta":{"codebuddy.ai/turnUsage":{"kind":"snapshot","total":{"creditStatus":"known","credits":0.12}}}});
    let result = json!({"type":"result","subtype":"success","is_error":false,"result":"Hello","modelUsage":{"next-model":{}},"usage":{"input_tokens":7,"output_tokens":3,"cache_creation_input_tokens":1,"cache_read_input_tokens":2}});
    let out =
        providers::codebuddy_output(&format!("{stage}\n{snap}\n{result}"), "next-model").unwrap();
    assert_eq!(out.tokens, Some(13));
    assert_eq!(out.credits, Some(0.12));
    assert_eq!(
        providers::codebuddy_output(&format!("{stage}\n{result}"), "next-model")
            .unwrap()
            .credits,
        None
    );
    assert!(providers::codebuddy_output(&result.to_string(), "other").is_err());
    assert!(providers::codebuddy_output("", "next-model").is_err());
    assert!(providers::codebuddy_output("Authentication required", "next-model").is_err());
}
#[test]
fn codebuddy_auto_requires_verified_default() {
    let mut h = sample();
    h.config.enabled.insert("doubao".into(), false);
    h.probes["workbuddy"]["transport"] = json!("codebuddy-cli");
    h.probes["workbuddy"]["left"] = Value::Null;
    assert_eq!(h.auto(false), Some("grok"));
    assert!(h.choose(&job("workbuddy"), true).is_ok());
    h.db.execute(
        "INSERT INTO jobs(id,day,state,worker,origin,size) VALUES(11,?,'done','workbuddy','Web',5)",
        [today()],
    )
    .unwrap();
    h.db.execute(
        "INSERT INTO runs(job,model,label) VALUES(11,?,'Flash')",
        [providers::default_model("workbuddy")],
    )
    .unwrap();
    assert_eq!(h.auto(false), Some("grok"));
    h.db.execute("INSERT INTO codebuddy_usage VALUES(11,0.125)", [])
        .unwrap();
    assert_eq!(h.info("workbuddy")["creditsToday"], 0.125);
    assert_eq!(h.analytics().unwrap()["days"][0]["credits"], 0.125);
    assert_eq!(h.auto(false), Some("workbuddy"));
    h.db.execute("UPDATE jobs SET state='failed' WHERE id=11", [])
        .unwrap();
    assert_eq!(h.auto(false), Some("grok"));
}
#[test]
fn embedded_collection() {
    if !providers::engineering_ready() {
        return;
    }
    let mut sample = job("doubao");
    sample.kind = "fixtures".to_string();
    let v = providers::collect(0, "doubao", "offline", &sample, "[1,2]").unwrap();
    assert_eq!(v["review"], "pending");
    assert_eq!(v["tested"], false);
    assert!(v["sha256"].as_str().unwrap().len() == 64);
}
