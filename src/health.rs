use super::*;
use std::{
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
    time::Instant,
};

impl Hub {
    pub(super) fn last_controller_call(&self) -> Option<i64> {
        self.last_mcp
            .as_ref()
            .filter(|(id, model, _)| self.check_controller(id, model).is_ok())
            .map(|x| x.2)
    }

    // Match the web summary form, including explicit consent for the manual column.
    // "Automatic" describes eligibility, not a promise of selection.
    pub(super) fn summary_access(&self, id: &str, count: u32) -> (bool, bool) {
        if count >= self.config.daily || id == self.controller() || !self.eligible(id, true) {
            return (false, false);
        }
        let mut job = Self::sample_job("summary");
        let others = IDS[1..]
            .iter()
            .filter(|&&w| w != id)
            .map(|&s| s.to_owned())
            .collect::<Vec<_>>();
        let automatic = self.plan(&job, false, &others).is_ok();
        job.worker = id.to_string();
        job.confirm = true;
        (self.plan(&job, false, &[]).is_ok(), automatic)
    }

    // No jobs, history aggregation, rate cards, model lists or local paths on the hot path.
    pub(super) fn compact_status(&self) -> Result<Value> {
        let c = &self.config;
        let mut nodes = json!({});
        for id in &IDS[1..] {
            let p = self.info(id);
            nodes[id] = json!({"online":p["online"],"left":p["left"],"calls":p["calls"],
                "cap":c.caps[*id],"enabled":c.enabled.get(*id).copied().unwrap_or(false)});
        }
        nodes["grok"]["billing"] = self.probes["grok"]["billing"].clone();
        nodes["antigravity"]["manualOnly"] = json!(!c.antigravity_auto);
        nodes["workbuddy"]["verified"] = json!(self.verified_model(&c.models["workbuddy"]));
        Ok(
            json!({"busy":self.busy,"syncing":self.syncing,"today":self.count()?,"updated":self.updated,
            "providers":nodes,"config":{"version":c.version,"controller":c.controller,
            "codexTrial":c.codex_trial,"antigravityAuto":c.antigravity_auto,"models":c.models,
            "controllerModel":c.controller_model,"mcp":c.mcp,"mode":c.mode,"preferred":c.preferred,
            "reserve":c.reserve,"daily":c.daily,"pricing":{"budget":c.pricing.budget,"strict":c.pricing.strict}}}),
        )
    }

    pub(super) fn efficiency(&self) -> Result<Value> {
        let from = (Local::now() - chrono::Duration::days(29))
            .format("%Y-%m-%d")
            .to_string();
        Ok(self.db.query_row(
            "SELECT count(*), count(CASE WHEN state='done' THEN 1 END),
             count(CASE WHEN state='failed' THEN 1 END), count(r.job),
             count(CASE WHEN verdict='accepted' THEN 1 END),
             count(CASE WHEN verdict='edited' THEN 1 END),
             avg(CASE WHEN state='done' THEN elapsed END),
             sum(tokens),count(tokens)
             FROM jobs j LEFT JOIN reviews r ON r.job=j.id
             WHERE day>=? AND origin LIKE 'Agent:%' AND state!='running'",[from], |r|
            Ok(json!({"finished":r.get::<_,u32>(0)?,"done":r.get::<_,u32>(1)?,"failed":r.get::<_,u32>(2)?,
            "reviewed":r.get::<_,u32>(3)?,"accepted":r.get::<_,u32>(4)?,"edited":r.get::<_,u32>(5)?,
            "meanMs":r.get::<_,Option<f64>>(6)?,"tokens":r.get::<_,Option<i64>>(7)?,"reported":r.get::<_,u32>(8)?}))
        )?)
    }
}

fn registration(v: &Value, exe: &Path) -> &'static str {
    let t = &v["transport"];
    if v["enabled"] != true {
        return "disabled";
    }
    if t["args"] != json!(["--client", "codex", "mcp"]) && t["args"] != json!(["mcp"]) {
        return "custom";
    }
    let Some(cmd) = t["command"].as_str() else {
        return "custom";
    };
    if cmd.eq_ignore_ascii_case(&exe.to_string_lossy()) {
        return "ready";
    }
    let path = Path::new(cmd);
    if path.is_absolute()
        && path
            .file_name()
            .is_some_and(|v| v.eq_ignore_ascii_case("AI-Hub.exe"))
        && path.try_exists().ok() == Some(false)
    {
        return "stale";
    }
    "custom"
}

// Only interrogate the official CLI. Do not expose environment entries or credentials in HTTP.
fn codex_registration(exe: &Path) -> Option<&'static str> {
    let mut paths = env::split_paths(&env::var_os("PATH")?)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("codex.exe"))
        .collect::<Vec<_>>();
    if let Some(appdata) = env::var_os("APPDATA") {
        paths.push(PathBuf::from(appdata).join("npm/node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"));
    }
    let cli = paths.iter().find(|p| p.is_file())?;
    let mut child = Command::new(cli)
        .args(["mcp", "get", "ai-hub", "--json"])
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    while child.try_wait().ok()?.is_none() {
        if start.elapsed() > Duration::from_secs(5) {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(30));
    }
    let out = child.wait_with_output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(registration(
        &serde_json::from_slice(&out.stdout).ok()?,
        exe,
    ))
}

pub(super) fn check(hub: &Shared) -> Result<Value> {
    let exe = env::current_exe()?;
    let root = exe.parent().ok_or("无法定位运行目录")?;
    let source = if !root.join("Cargo.toml").exists() {
        "packaged"
    } else {
        match fingerprint::inputs(root) {
            Ok(digest) if digest == env!("AI_HUB_SOURCE") => "match",
            Ok(_) => "changed",
            Err(_) => "incomplete",
        }
    };
    // Do not hold the dispatch lock while waiting on a child process or reading source files.
    let registration = codex_registration(&exe).unwrap_or("unknown");
    let system = providers::diagnostics();
    let h = hub.lock().unwrap();
    let db_ok =
        h.db.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))
            .is_ok_and(|s| s == "ok");
    let stored =
        h.db.query_row("SELECT data FROM settings WHERE id=1", [], |r| {
            r.get::<_, String>(0)
        })
        .ok()
        .and_then(|s| serde_json::from_str::<Config>(&s).ok());
    let same = stored.is_some_and(|mut v| {
        v.upgrade();
        json!(v) == json!(h.config)
    });
    let seen = h.last_controller_call();
    let can = h.config.mcp && h.check_catalog(&h.config).is_ok();
    Ok(
        json!({"version":VERSION,"exe":exe,"source":source,"build":env!("AI_HUB_SOURCE"),
        "registration":registration,"lastMcp":seen,"controller":h.controller(),"canDelegate":can,
        "system":system,"dbOk":db_ok,"settingsMatch":same,"policyVersion":h.config.version,
        "efficiency":h.efficiency()?,"checked":now(),"update":root.join("Update.cmd").is_file(),
        "repair":root.join("Repair-MCP.cmd").is_file()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registration_distinguishes_moved_disabled_and_custom() {
        let path = Path::new(r"D:\New Folder\AI-Hub.exe");
        let mut v = json!({"enabled":true,"transport":{"command":r"d:\new folder\AI-HUB.exe","args":["--client","codex","mcp"]}});
        assert_eq!(registration(&v, path), "ready");
        v["transport"]["command"] =
            json!(env::temp_dir().join("ai-hub-test-nonexistent-82726/AI-Hub.exe"));
        assert_eq!(registration(&v, path), "stale");
        v["transport"]["args"] = json!(["--client", "editor", "mcp"]);
        assert_eq!(registration(&v, path), "custom");
        v["enabled"] = json!(false);
        assert_eq!(registration(&v, path), "disabled");
    }
}
