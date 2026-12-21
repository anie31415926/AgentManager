use super::*;
use rusqlite::OptionalExtension;
use std::{
    io::{self, Read},
    net::{SocketAddr, TcpStream},
    os::windows::ffi::OsStrExt,
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{CreateProcessW, CREATE_NO_WINDOW, PROCESS_INFORMATION, STARTUPINFOW},
};

pub fn identity() -> Value {
    json!({"application":"AI-Hub","version":VERSION,"exe":env::current_exe().ok()})
}
pub fn connection() -> Value {
    let mut v = identity();
    v["system"] = providers::diagnostics();
    v["address"] = json!(ADDR);
    v
}
pub fn initialize(h: &mut Hub) -> Result<()> {
    if h.db
        .query_row("SELECT COUNT(*) FROM settings WHERE id=1", [], |r| {
            r.get::<_, i64>(0)
        })?
        == 0
    {
        let path = env::current_exe()?.with_file_name("policy.json");
        if path.is_file() {
            let mut cfg: Config = serde_json::from_slice(&fs::read(path)?)?;
            cfg.upgrade();
            cfg.portable();
            if !cfg.valid() {
                return Err("迁移策略格式不正确".into());
            }
            h.config = cfg;
        }
        h.db.execute(
            "INSERT INTO settings(id,data) VALUES(1,?)",
            [serde_json::to_string(&h.config)?],
        )?;
    }
    Ok(())
}
pub(super) fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
}
pub fn prior(h: &Hub, client: &str, key: &str) -> Result<Option<Value>> {
    Ok(h.db.query_row("SELECT j.id,j.worker,r.model,j.state FROM requests q JOIN jobs j ON j.id=q.job JOIN runs r ON r.job=q.job WHERE q.client=? AND q.request_id=?",params![client,key],
        |r|Ok(json!({"id":r.get::<_,i64>(0)?,"worker":r.get::<_,String>(1)?,"model":r.get::<_,String>(2)?,"state":r.get::<_,String>(3)?,"request_id":key,"reused":true}))).optional()?)
}
pub fn route(hub: Shared, req: Value) -> Result<Value> {
    let client = req["client"]
        .as_str()
        .filter(|x| valid_name(x))
        .ok_or("无效的客户端名称")?;
    let origin = format!("Agent:{client}");
    let model = req["clientModel"].as_str().unwrap_or_default();
    let args = req["args"].clone();
    if req["mcpVersion"] == VERSION && matches!(client, "codex" | "workbuddy" | "doubao") {
        let mut h = hub.lock().unwrap();
        if h.check_controller(client, model).is_ok() {
            h.last_mcp = Some((client.to_string(), model.to_string(), now()));
        }
    }
    match req["op"].as_str().unwrap_or_default() {
        "stay-local" => {
            let h = hub.lock().unwrap();
            h.check_controller(client, model)?;
            activity::stay_local(&h, serde_json::from_value(args)?)
        }
        "reflect" | "feedback" => {
            let h = hub.lock().unwrap();
            h.check_controller(client, model)?;
            if req["op"] == "feedback" {
                h.feedback()
            } else {
                h.reflect(serde_json::from_value(args)?)
            }
        }
        "status" | "doctor" => {
            let h = hub.lock().unwrap();
            // Web routes can include manually approved workers unavailable to this client.
            let allowed = h.config.mcp
                && h.check_controller(client, model).is_ok()
                && h.check_catalog(&h.config).is_ok();
            let mut v = if req["op"] == "status" && args["compact"] == true {
                h.compact_status()?
            } else {
                let mut v = h.state()?;
                v.as_object_mut().unwrap().remove("jobs");
                for (key, kind) in [
                    ("auto", "summary"),
                    ("engineeringAuto", "tests"),
                    ("fixturesAuto", "fixtures"),
                ] {
                    v[key] = if allowed {
                        json!(h.suggest(kind, true))
                    } else {
                        Value::Null
                    };
                }
                for id in IDS {
                    let p = &mut v["providers"][id];
                    if !allowed || p["manualOnly"] == true || (h.trial() && !h.trial_worker(id)) {
                        p["ready"] = json!(false);
                        p["autoReady"] = json!(false);
                    }
                    p["modelCount"] = json!(p["models"].as_array().map_or(0, Vec::len));
                    if let Some(o) = p.as_object_mut() {
                        o.remove("models");
                    }
                }
                v
            };
            v["canDelegate"] = json!(allowed);
            v["client"] = json!(client);
            v["clientModel"] = json!(model);
            v["version"] = json!(VERSION);
            if req["op"] == "doctor" {
                v["installation"] = connection()
            }
            Ok(v)
        }
        "models" => {
            let id = args["worker"]
                .as_str()
                .filter(|id| IDS[1..].contains(id))
                .ok_or("请选择 grok、doubao、workbuddy 或 antigravity")?;
            let h = hub.lock().unwrap();
            let v = h.info(id);
            Ok(
                json!({"worker":id,"online":v["online"],"snapshot":false,"transport":v["transport"],"defaultVerified":v["verified"],"default":h.config.models[id],"models":v["models"]}),
            )
        }
        "jobs" => {
            let h = hub.lock().unwrap();
            let mut stmt=h.db.prepare("SELECT j.id,j.time,j.kind,j.worker,j.state,r.model,q.request_id FROM jobs j JOIN runs r ON r.job=j.id LEFT JOIN requests q ON q.job=j.id WHERE j.origin=? ORDER BY j.id DESC LIMIT 20")?;
            let rows=stmt.query_map([origin],|r|Ok(json!({"id":r.get::<_,i64>(0)?,"at":r.get::<_,i64>(1)?,"kind":r.get::<_,String>(2)?,"worker":r.get::<_,String>(3)?,"state":r.get::<_,String>(4)?,"model":r.get::<_,String>(5)?,"request_id":r.get::<_,Option<String>>(6)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(json!({"client":client,"jobs":rows}))
        }
        "review" => hub.lock().unwrap().review(&args, Some(&origin)),
        "result" => {
            let id = args["id"].as_i64().ok_or("需要任务编号")?;
            hub.lock()
                .unwrap()
                .result(id, Some(&origin))
                .map_err(|_| "当前客户端没有该任务".into())
        }
        "preview" | "dispatch" | "batch" | "batch-preview" => {
            let preview = matches!(req["op"].as_str(), Some("preview" | "batch-preview"));
            let batch = matches!(req["op"].as_str(), Some("batch" | "batch-preview"));
            let tasks = if batch {
                args["tasks"].as_array().ok_or("需要 tasks 数组")?.clone()
            } else {
                vec![args]
            };
            let mut items = vec![];
            for mut args in tasks {
                let obj = args.as_object_mut().ok_or("请传入任务对象")?;
                let key = obj.remove("request_id");
                let request = if preview {
                    None
                } else {
                    Some(
                        key.as_ref()
                            .and_then(Value::as_str)
                            .filter(|s| valid_name(s))
                            .ok_or("派单需要唯一 request_id")?
                            .to_owned(),
                    )
                };
                if obj.contains_key("confirm") {
                    return Err("Agent 不能代替用户确认".into());
                }
                obj.entry("worker").or_insert(json!("auto"));
                if preview {
                    obj.entry("source").or_insert(json!("preview"));
                }
                let job: Job = serde_json::from_value(args)?;
                items.push((job, request));
            }
            let mut result = submit(hub, items, &origin, model, preview)?;
            if batch {
                Ok(json!({"tasks":result}))
            } else {
                Ok(result.remove(0))
            }
        }
        _ => Err("未知 Agent 操作".into()),
    }
}

fn http(path: &str, args: Value) -> Result<Value> {
    let mut r = providers::client()
        .post(format!("http://{ADDR}/api/{path}"))
        .header("X-AI-Hub", "local")
        .config()
        .http_status_as_error(false)
        .build()
        .send_json(args)?;
    let data: Value = r.body_mut().read_json()?;
    if let Some(msg) = data["error"].as_str() {
        return Err(msg.into());
    }
    Ok(data)
}
fn launch_service() -> Result<()> {
    // Inheriting a PowerShell or MCP pipe can keep the caller waiting for EOF
    // until the long-lived service exits, even with redirected standard IO.
    let exe: Vec<u16> = env::current_exe()?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let mut cmd: Vec<u16> = "AI-Hub.exe serve\0".encode_utf16().collect();
    let start = STARTUPINFOW {
        cb: std::mem::size_of::<STARTUPINFOW>() as u32,
        ..Default::default()
    };
    let mut child = PROCESS_INFORMATION::default();
    // SAFETY: both strings are NUL-terminated, the command buffer is writable,
    // and we own both handles returned on success.
    unsafe {
        if CreateProcessW(
            exe.as_ptr(),
            cmd.as_mut_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            0,
            CREATE_NO_WINDOW,
            std::ptr::null(),
            std::ptr::null(),
            &start,
            &mut child,
        ) == 0
        {
            return Err(io::Error::last_os_error().into());
        }
        CloseHandle(child.hThread);
        CloseHandle(child.hProcess);
    }
    Ok(())
}
fn ensure() -> Result<()> {
    let addr: SocketAddr = ADDR.parse()?;
    if TcpStream::connect_timeout(&addr, Duration::from_millis(180)).is_err() {
        launch_service()?;
    }
    for _ in 0..40 {
        if TcpStream::connect_timeout(&addr, Duration::from_millis(100)).is_ok() {
            let v = http("identity", json!({})).map_err(|_| "19427 已被占用，请先停止原服务")?;
            let local = identity();
            if v["application"] != local["application"]
                || v["version"] != local["version"]
                || !v["exe"]
                    .as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(local["exe"].as_str().unwrap_or("")))
            {
                return Err("当前服务来自其他路径或版本，请先停止原 AI Hub".into());
            }
            return Ok(());
        }
        thread::sleep(Duration::from_millis(120));
    }
    Err("本地服务未启动，请检查 policy.json 或手动运行 AI-Hub.exe serve".into())
}
pub fn invoke(client: &str, model: &str, op: &str, args: Value) -> Result<Value> {
    invoke_via(client, model, op, args, false)
}
pub fn invoke_via(client: &str, model: &str, op: &str, args: Value, mcp: bool) -> Result<Value> {
    ensure()?;
    let call = |op: &str, a: Value| {
        http(
            "agent",
            json!({"client":client,"clientModel":model,"op":op,"args":a,"mcpVersion":mcp.then_some(VERSION)}),
        )
    };
    if matches!(
        op,
        "dispatch" | "preview" | "models" | "batch" | "batch-preview"
    ) {
        for _ in 0..24 {
            let s = call("status", json!({"compact":true}))?;
            if s["syncing"] != true {
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
    }
    let wait = args["wait"].as_u64().unwrap_or(0).min(25);
    let mut v = call(op, args.clone())?;
    if op == "result" {
        for _ in 0..wait {
            if v["state"] != "running" {
                break;
            }
            thread::sleep(Duration::from_secs(1));
            v = call(op, args.clone())?;
        }
    }
    Ok(v)
}
fn usage() {
    println!(
        "Active controller: codex, or doubao/workbuddy with --client NAME --controller-model ID before COMMAND.\n  reflect (UTF-8 JSON on stdin) | feedback (latest human ratings)"
    );
    println!("Batch: batch-preview | batch   Read up to three tasks as UTF-8 JSON on stdin");
    println!("Dispatch: optional instruction (controller brief) + source (data only), 6000 characters combined.");
    println!(
        "Local decision: stay-local KIND authorization|budget|quality|verification|unavailable"
    );
    println!("Review: AI-Hub.exe [--client NAME] review ID accepted|edited|rejected|unrated");
    println!("AI Hub {VERSION} (Windows x64)\nAI-Hub.exe [--client NAME] COMMAND\n  doctor | status [--compact] | models WORKER | jobs | result ID [WAIT_SECONDS]\n  preview | dispatch        Read one UTF-8 JSON task on stdin\n  batch-preview | batch     Read UTF-8 JSON with tasks array on stdin\n  review ID VERDICT\n  mcp                       Start stdio MCP\n  mcp-config                Print MCP configuration for this location\n  export-policy             Print portable policy without manual balances\n  serve                     Run the dashboard on http://{ADDR}");
}
fn action(client: &str, model: &str, op: &str, rest: &[String]) -> Result<Value> {
    if !valid_name(client) {
        return Err("无效客户端名称".into());
    }
    let args = match op {
        "mcp-config" => {
            let mut args = vec!["--client", client];
            if !model.is_empty() {
                args.extend(["--controller-model", model]);
            }
            args.push("mcp");
            return Ok(
                json!({"mcpServers":{"ai-hub":{"command":env::current_exe()?,"args":args}}}),
            );
        }
        "export-policy" => {
            let mut policy: Config = serde_json::from_value(
                invoke(client, model, "status", json!({}))?["config"].clone(),
            )?;
            policy.portable();
            return Ok(json!(policy));
        }
        "status" if rest == ["--compact"] => json!({"compact": true}),
        "doctor" | "status" | "jobs" | "feedback" => json!({}),
        "stay-local" if rest.len() == 2 => json!({"kind":rest[0],"reason":rest[1]}),
        "models" => json!({"worker":rest.first()}),
        "review" => {
            json!({"id":rest.first().ok_or("需要任务编号")?.parse::<i64>()?,"verdict":rest.get(1)})
        }
        "result" => {
            json!({"id":rest.first().ok_or("需要任务编号")?.parse::<i64>()?,"wait":rest.get(1).map(|s|s.parse::<u64>()).transpose()?.unwrap_or(0)})
        }
        "preview" | "dispatch" | "batch" | "batch-preview" | "reflect" => {
            let mut text = String::new();
            io::stdin().take(128001).read_to_string(&mut text)?;
            if text.len() > 128000 {
                return Err("请求过长".into());
            }
            serde_json::from_str(text.trim_start_matches('\u{feff}'))?
        }
        _ => return Err("未知命令，使用 --help 查看".into()),
    };
    invoke(client, model, op, args)
}
pub fn cli() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let (client, cmd) = if args.first().is_some_and(|s| s == "--client") {
        (args.get(1).ok_or("需要客户端名称")?.as_str(), &args[2..])
    } else {
        ("codex", &args[..])
    };
    let (model, cmd) = if cmd.first().is_some_and(|s| s == "--controller-model") {
        (
            cmd.get(1)
                .filter(|s| providers::allowed_id(s))
                .ok_or("需要有效的主控模型 ID")?
                .as_str(),
            &cmd[2..],
        )
    } else {
        ("", cmd)
    };
    let op = cmd.first().map(String::as_str).unwrap_or("help");
    match op {
        "mcp" if valid_name(client) => mcp::serve(client, model),
        "--help" | "help" | "-h" => {
            usage();
            Ok(())
        }
        _ => match action(client, model, op, &cmd[1..]) {
            Ok(v) => {
                println!("{v}");
                Ok(())
            }
            Err(e) => {
                println!("{}", json!({"error":e.to_string()}));
                std::process::exit(1)
            }
        },
    }
}
