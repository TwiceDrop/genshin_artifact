use super::*;

#[test]
fn synthetic_batch_is_pinned_to_its_own_pulonia_request() {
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
    let batch = Batch::prepare(&root, json!({"characters":[{"id":"Amber"}]})).unwrap();
    let read_json =
        |file: &Path| serde_json::from_slice::<Value>(&fs::read(file).unwrap()).unwrap();
    let task = read_json(&batch.task);
    let node = &task["root_task"]["children"][0];
    assert_eq!(task["schema_version"], 4);
    assert_eq!(node["path"], "KuutarArtifactLoadout");
    assert_eq!(
        node["parameters"]["settings"]["batchId"],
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
