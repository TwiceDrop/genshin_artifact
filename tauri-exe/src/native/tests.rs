use super::*;
use tauri::{
    ipc::{CallbackFn, InvokeBody, InvokeResponseBody},
    test::{get_ipc_response, mock_builder, MockRuntime, INVOKE_KEY},
    webview::InvokeRequest,
    Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

const ORIGIN: &str = "http://127.0.0.1:47504/";
const LUNAR: &str =
    include_str!("../../../docs/specs/native-rust-kernel/baseline/team-lunar-input.json");
const SINGLE: &str = include_str!("../../../docs/specs/native-rust-kernel/baseline/single.json");
const REPLAY: &str = include_str!("../../../kuutar_core/examples/rotation.json");
type View = WebviewWindow<MockRuntime>;

fn invoke(view: &View, origin: &str, cmd: &str, body: Value) -> std::result::Result<Value, Value> {
    let response = get_ipc_response(
        view,
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(2),
            error: CallbackFn(3),
            url: origin.parse().unwrap(),
            body: InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.into(),
        },
    )?;
    Ok(response.deserialize().unwrap())
}

fn setup() -> (tauri::App<MockRuntime>, View, Arc<Mutex<Vec<Value>>>) {
    let progress = Arc::new(Mutex::new(Vec::new()));
    let observed = progress.clone();
    let app = register(mock_builder())
        .channel_interceptor(move |view, _, _, payload| {
            let InvokeResponseBody::Json(text) = payload else {
                panic!("progress must be JSON")
            };
            let item: Value = serde_json::from_str(text).unwrap();
            if item["id"] == "stop" && item["progress"]["evaluated"] == 1 {
                let reply = kuutar_cancel("stop".into(), view.state::<Native>()).unwrap();
                assert_eq!(reply["found"], true);
            }
            observed.lock().unwrap().push(item);
            true
        })
        .build(tauri::generate_context!())
        .unwrap();
    let view =
        WebviewWindowBuilder::new(&app, "main", WebviewUrl::External(ORIGIN.parse().unwrap()))
            .build()
            .unwrap();
    (app, view, progress)
}

fn calculate(
    view: &View,
    id: &str,
    request: &Value,
    device: Option<u32>,
) -> std::result::Result<Value, Value> {
    invoke(
        view,
        ORIGIN,
        "kuutar_calculate",
        json!({
            "id":id,"request":request,"backend":if device.is_some(){"gpu"}else{"cpu"},
            "adapter":device,"progress":"__CHANNEL__:1",
        }),
    )
}

fn joint() -> Value {
    let fixture: Value = serde_json::from_str(LUNAR).unwrap();
    let team = &fixture["team"];
    let inventory: Vec<_> = team["profiles"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["artifacts"].as_array().unwrap())
        .collect();
    let mut req = json!({"operation":"joint","team":team,"inventory":inventory,"limit":2,
        "roles":[{"locked_ids":[1,2,4,5]},{"locked_ids":[101,102,104,105]},
                 {"lock_current":true},{"lock_current":true}]});
    let mut spare = req["inventory"][2].clone();
    spare["id"] = json!(403);
    spare["main_stat"] = json!(["DEFPercentage", 0.583]);
    req["inventory"].as_array_mut().unwrap().push(spare);
    req
}

#[test]
fn commands_only_accept_the_original_loopback_page_of_the_main_window() {
    let (app, view, _) = setup();
    let command = "kuutar_cancel";
    let body = json!({"id":"unknown"});
    assert_eq!(
        invoke(&view, ORIGIN, command, body.clone()).unwrap()["found"],
        false
    );
    for other in [
        "https://example.org/",
        "http://127.0.0.1:47505/",
        "http://localhost:47504/",
        "http://tauri.localhost/",
    ] {
        assert!(
            invoke(&view, other, command, body.clone()).is_err(),
            "{other}"
        );
    }
    let other = WebviewWindowBuilder::new(
        &app,
        "secondary",
        WebviewUrl::External(ORIGIN.parse().unwrap()),
    )
    .build()
    .unwrap();
    assert!(invoke(&other, ORIGIN, command, body).is_err());
}

#[test]
fn synthetic_requests_cross_ipc_without_starting_a_server_or_loading_a_web_engine() {
    let (_app, view, reports) = setup();
    let single: Value = serde_json::from_str(SINGLE).unwrap();
    let case = &single["cases"]["citlali"];
    let mut input = case["input"].clone();
    input["artifacts"] = json!([]);
    let source = &case["state_source"];
    let team: Value = serde_json::from_str(LUNAR).unwrap();
    let replay: Value = serde_json::from_str(REPLAY).unwrap();
    let events = kuutar_core::execute_json(REPLAY).unwrap();
    let hits: Vec<_> = events["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|ev| !ev["before"].as_array().unwrap().is_empty())
        .map(|ev| {
            json!({"event_id":ev["id"],"target":0,"before_resistance":1000,
            "resistance":0.1,"mastery":0,"bonus":0})
        })
        .collect();
    for request in [
        json!({"operation":"panel","input":input}),
        json!({"operation":"hit","input":input,"skill":case["skill"]}),
        json!({"operation":"transformative","input":input}),
        json!({"operation":"dsl","input":input,"source":source}),
        json!({"operation":"gain","input":input,"source":source,"stat":"ElementalMastery","step":23.,"count":2}),
        json!({"operation":"search","input":input,"source":source,"inventory":single["inventory"],"limit":2,"verify":true}),
        json!({"operation":"reaction_options","axis":replay["axis"],"action":"mq","part":"bubble"}),
        json!({"operation":"score_batch","axis":replay["axis"],"candidates":[{"gates":[],"hits":hits}]}),
        replay,
        json!({"operation":"rotation","rotation":team["team"]["rotation"]}),
        json!({"operation":"team_expectation","team":team["team"]}),
        team,
    ] {
        let mut expected = kuutar_core::execute_json(&request.to_string()).unwrap();
        let mut actual = calculate(&view, "repeat", &request, None).unwrap();
        if request["operation"] == "search" {
            for key in ["prepare_us", "evaluate_us", "return_us", "elapsed_us"] {
                expected.as_object_mut().unwrap().remove(key);
                actual.as_object_mut().unwrap().remove(key);
            }
        }
        assert_eq!(actual, expected, "{}", request["operation"]);
    }
    let error = calculate(&view, "repeat", &json!({"operation":"missing"}), None).unwrap_err();
    assert_eq!(error["stage"], "decode");
    let stopped = calculate(&view, "stop", &joint(), None).unwrap();
    assert_eq!(stopped["cancelled"], true);
    assert_eq!(stopped["rechecked"], 1);
    assert_eq!(stopped["global_optimum"], false);
    let done = calculate(&view, "stop-again", &joint(), None).unwrap();
    assert_eq!(done["evaluated"], 6);
    assert_eq!(done["complete"], true);
    let events = reports.lock().unwrap();
    assert!(events
        .iter()
        .any(|p| p["id"] == "stop" && p["progress"]["cancelled"] == true));
    assert_eq!(events.last().unwrap()["progress"]["complete"], true);
}

#[test]
#[ignore = "requires KUUTAR_GPU_ADAPTER"]
fn device_bound_search_matches_cpu_and_rejects_unavailable_devices() {
    let (_app, view, _) = setup();
    let devices = invoke(&view, ORIGIN, "kuutar_devices", json!({})).unwrap();
    assert_eq!(devices["cpu"], true);
    let index = std::env::var("KUUTAR_GPU_ADAPTER")
        .unwrap()
        .parse::<u32>()
        .unwrap();
    let mut req = joint();
    req["detail"] = json!(true);
    let cpu = calculate(&view, "cpu", &req, None).unwrap();
    let gpu = calculate(&view, "gpu", &req, Some(index)).unwrap();
    assert_eq!(gpu["adapter"]["index"], index);
    assert_eq!(gpu["results"], cpu["results"]);
    assert_eq!(gpu["complete"], true);
    assert_eq!(gpu["rechecked"], 2);
    let batch = json!({"operation":"joint_batch","inventory":req["inventory"],"team":req["team"],
        "candidates":[gpu["results"][0]["ids"],gpu["results"][1]["ids"]],"detail":true,"verify":true});
    let result = calculate(&view, "batch", &batch, Some(index)).unwrap();
    assert_eq!(result["verified"], 2);
    assert_eq!(result["rows"][0]["paths"], cpu["results"][0]["paths"]);
    let unavailable = calculate(&view, "missing", &req, Some(u32::MAX)).unwrap_err();
    assert_eq!(unavailable["stage"], "gpu");
    req.as_object_mut().unwrap().remove("roles");
    req["max_evaluations"] = json!(128);
    let prefix = calculate(&view, "prefix", &req, None).unwrap();
    req["max_evaluations"] = json!(512);
    let stopped = calculate(&view, "stop", &req, Some(index)).unwrap();
    assert_eq!(stopped["evaluated"], 128);
    assert_eq!(stopped["cancelled"], true);
    assert_eq!(stopped["global_optimum"], false);
    assert_eq!(stopped["results"], prefix["results"]);
}
