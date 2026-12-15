//! Desktop dispatch accepts the same operation and input fields as Rust CPU.
//! A device is selected explicitly and unsupported operations stay errors.
use crate::{Gpu, Request};
use kuutar_core::{Failure, Result, SearchControl, SearchProgress};
use serde_json::{json, Value};

fn flag(request: &mut Value, key: &str) -> Result<bool> {
    match request.as_object_mut().and_then(|r| r.remove(key)) {
        Some(Value::Bool(value)) => Ok(value),
        None => Ok(false),
        Some(_) => Err(Failure::new("decode", key, "expected a boolean")),
    }
}

impl Gpu {
    pub fn execute_with_control(
        &mut self,
        mut request: Value,
        control: &SearchControl<'_>,
    ) -> Result<Value> {
        let operation = request
            .as_object_mut()
            .and_then(|r| r.remove("operation"))
            .ok_or_else(|| Failure::new("decode", "operation", "missing calculation operation"))?;
        let mut output = match operation.as_str() {
            Some("joint") => kuutar_core::numeric::joint(request, control, self)?,
            Some("joint_batch") => self.batch_request(request, control)?,
            _ => return Err(Failure::unsupported("gpu.operation", operation)),
        };
        output["backend"] = json!("rust_cpu_events_d3d11_f64");
        output["adapter"] = json!(self.adapter());
        Ok(output)
    }

    fn batch_request(&mut self, mut request: Value, control: &SearchControl<'_>) -> Result<Value> {
        let detail = flag(&mut request, "detail")?;
        let verify = flag(&mut request, "verify")?;
        let reference = (detail || verify).then(|| request.clone());
        let input: Request = serde_json::from_value(request)
            .map_err(|e| Failure::new("decode", "request", e.to_string()))?;
        let batch = self.score_with_control(&input, detail, control)?;
        let n = batch.rows.len();
        let mut output = json!(SearchProgress {
            candidates: batch.candidates,
            covered: n,
            evaluated: n,
            matched: n,
            cancelled: batch.cancelled,
            complete: batch.complete,
            ..Default::default()
        });
        output["prepare_us"] = json!(batch.stats.elapsed_us - batch.stats.gpu_and_transfer_us);
        output["evaluate_us"] = json!(batch.stats.gpu_and_transfer_us);
        output["stats"] = json!(batch.stats);
        output["verified"] = json!(if verify { n } else { 0 });
        let mut rows = json!(batch.rows);
        // The full event trace carries more than the numerical terms,
        // e.g. health and cooldown history. Rebuild only returned rows,
        // retaining the GPU summary and checking it against CPU replay.
        if let Some(mut raw) = reference {
            raw["operation"] = json!("joint_batch");
            raw["detail"] = json!(detail);
            raw["verify"] = json!(verify);
            raw["candidates"]
                .as_array_mut()
                .expect("decoded candidates")
                .truncate(n);
            let mut replay = kuutar_core::execute_json(&raw.to_string())?;
            for i in 0..n {
                let proof = &mut replay["rows"][i];
                for key in [
                    "ids",
                    "damage",
                    "dps",
                    "duration",
                    "contributions",
                    "critical",
                    "non_critical",
                    "branches",
                    "probability_mass",
                ] {
                    if proof[key] != rows[i][key] {
                        return Err(Failure::new(
                            "compare",
                            format!("rows[{i}].{key}"),
                            format!("GPU {} differs from CPU {}", rows[i][key], proof[key]),
                        ));
                    }
                }
                if detail {
                    for (j, path) in batch.rows[i]
                        .paths
                        .as_ref()
                        .expect("requested detail")
                        .iter()
                        .enumerate()
                    {
                        let reference = &proof["paths"][j];
                        let hits = &reference["report"]["hits"];
                        if reference["weight"] != path.weight
                            || reference["report"]["duration"] != path.duration
                            || hits.as_array().map(Vec::len) != Some(path.hits.len())
                        {
                            return Err(Failure::new(
                                "compare",
                                format!("rows[{i}].paths[{j}]"),
                                "path differs from CPU",
                            ));
                        }
                        for (k, hit) in path.hits.iter().enumerate() {
                            if hits[k]["at"] != json!(hit.at)
                                || hits[k]["role"] != hit.role
                                || hits[k]["target"] != hit.target
                                || hits[k]["damage"] != json!(hit.damage)
                            {
                                return Err(Failure::new(
                                    "compare",
                                    format!("rows[{i}].paths[{j}].hits[{k}]"),
                                    "hit differs from CPU",
                                ));
                            }
                        }
                    }
                    rows[i]["paths"] = proof["paths"].take();
                }
            }
        }
        output["rows"] = rows;
        Ok(output)
    }
}
