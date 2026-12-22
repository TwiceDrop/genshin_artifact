use super::*;

#[test]
fn a_running_bettergi_requires_consent_then_elevation_before_writing_a_group() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(".cache/test/bgi-loadout/consent")
        .join(std::process::id().to_string());
    let confirmed = std::cell::Cell::new(false);
    let cancelled = Batch::begin(
        &root,
        json!({}),
        Some(42),
        || false,
        |_| panic!("unexpected elevation"),
    )
    .unwrap();
    assert!(cancelled.is_none());
    assert!(!root.exists());
    for allow in [false, true] {
        let job = Batch::begin(
            &root,
            json!({}),
            Some(42),
            || {
                confirmed.set(true);
                true
            },
            |pid| {
                assert!(confirmed.replace(false));
                assert_eq!(pid, 42);
                assert!(!root.exists());
                Ok(allow)
            },
        )
        .unwrap();
        if !allow {
            assert!(job.is_none());
            assert!(!root.exists());
        } else {
            job.unwrap().finish().unwrap();
        }
    }
    let cold = Batch::begin(
        &root,
        json!({}),
        None,
        || panic!("unexpected prompt"),
        |_| panic!("unexpected elevation"),
    )
    .unwrap();
    cold.unwrap().finish().unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn startup_and_running_timeouts_track_only_complete_updates_for_this_batch() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(".cache/test/bgi-loadout/timeout")
        .join(std::process::id().to_string());
    let mut batch = Batch::prepare(&root, json!({"characters":[]})).unwrap();
    let updates = batch.directory.join("progress.log");
    fs::write(&updates, "{\"batchId\":\"old\",\"status\":\"running\"}\n").unwrap();
    batch.last_progress_at = std::time::Instant::now() - std::time::Duration::from_secs(59);
    assert_eq!(batch.progress().unwrap()["status"], "queued");
    batch.last_progress_at -= std::time::Duration::from_secs(1);
    let failure = batch.progress().unwrap();
    assert_eq!(failure["status"], "failed");
    assert_eq!(failure["batchId"], batch.id);
    assert_eq!(
        failure["error"],
        "BetterGI 未在 60 秒内启动换装，已取消本次任务。请检查 BetterGI 的调度器和日志。"
    );
    batch.finish().unwrap();
    assert_eq!(
        fs::read_to_string(batch.directory.join("active.txt")).unwrap(),
        "stopped"
    );
    assert!(!batch.task.exists());

    let mut next = Batch::prepare(&root, json!({"characters":[]})).unwrap();
    let running = json!({"batchId":next.id,"status":"running"});
    fs::write(&updates, format!("{running}\n")).unwrap();
    next.last_progress_at -= std::time::Duration::from_secs(80);
    assert_eq!(next.progress().unwrap(), running);
    next.last_progress_at -= Duration::from_secs(61);
    fs::write(&updates, format!("{running}\n{running}\n")).unwrap();
    assert_eq!(next.progress().unwrap(), running);
    next.last_progress_at -= Duration::from_secs(60);
    let other = json!({"batchId":"old","status":"running"});
    fs::write(&updates, format!("{running}\n{running}\n{other}\n{{")).unwrap();
    let stale = next.progress().unwrap();
    assert_eq!(stale["status"], "failed");
    assert_eq!(stale["error"], "BetterGI 已连续 60 秒未更新换装进度，本次任务已停止。请检查 BetterGI 日志。");
    let done = json!({"batchId":next.id,"status":"success"});
    fs::write(&updates, format!("{running}\n{running}\n{done}\n")).unwrap();
    assert_eq!(next.progress().unwrap(), done);
    next.finish().unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn synthetic_batch_is_pinned_to_its_own_scheduler_group() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(".cache/test/bgi-loadout/fixture")
        .join(std::process::id().to_string());
    fs::create_dir_all(&root).unwrap();
    let foreign = root.join("user-script");
    fs::create_dir(&foreign).unwrap();
    fs::write(foreign.join("main.js"), "original").unwrap();
    assert!(deploy(&foreign).is_err());
    assert_eq!(
        fs::read_to_string(foreign.join("main.js")).unwrap(),
        "original"
    );
    let mut batch = Batch::prepare(&root, json!({"characters":[{"id":"Amber"}]})).unwrap();
    let read_json =
        |file: &Path| serde_json::from_slice::<Value>(&fs::read(file).unwrap()).unwrap();
    let task = read_json(&batch.task);
    assert_eq!(
        batch.task,
        root.join("User/ScriptGroup")
            .join(format!("{}.json", batch.id))
    );
    assert_eq!(task["Name"], batch.id);
    assert_eq!(
        batch.arguments(),
        format!("--startGroups {}", task["Name"].as_str().unwrap())
    );
    assert_eq!(task["Projects"].as_array().unwrap().len(), 1);
    let node = &task["Projects"][0];
    assert_eq!(node["Type"], "Javascript");
    assert_eq!(node["Status"], "Enabled");
    assert_eq!(node["Schedule"], "Daily");
    assert_eq!(node["RunNum"], 1);
    assert_eq!(node["FolderName"], "KuutarArtifactLoadout");
    assert_eq!(
        node["JsScriptSettingsObject"]["batchId"],
        read_json(&batch.directory.join("plan.json"))["batchId"]
    );
    let updates = batch.directory.join("progress.log");
    fs::write(&updates, "{\"batchId\":\"old\",\"status\":\"success\"}\n{").unwrap();
    assert_eq!(batch.progress().unwrap()["status"], "queued");
    let result = json!({"batchId":batch.id,"status":"success"});
    fs::write(&updates, format!("{result}\n")).unwrap();
    assert_eq!(batch.progress().unwrap(), result);
    batch.finish().unwrap();
    assert!(!batch.task.exists());
    let script = batch.directory.join("game.js");
    fs::write(&script, "player edits").unwrap();
    assert!(Batch::prepare(&root, json!({})).is_err());
    assert_eq!(fs::read_to_string(&script).unwrap(), "player edits");
    fs::remove_dir_all(root).unwrap();
}
