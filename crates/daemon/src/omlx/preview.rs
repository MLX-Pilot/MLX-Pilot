//! Local Engine Builder capability. No endpoint, file path, credential or PID
//! is accepted. Only a private lab worker may turn the choices into a load.
use anyhow::Result;
use mlx_engine_builder::{
    omlx_memory::{Decision, Preview},
    omlx_probe,
};
use serde_json::{json, Value};

pub(crate) async fn memory(options: Preview) -> Result<Value> {
    let request = options.request()?;
    let plan = omlx_probe::live(request).await?;
    response(options, plan)
}

fn response(options: Preview, plan: Decision) -> Result<Value> {
    let request = options.request()?;
    Ok(json!({
        "source": "qwen4-text-2026-12-20",
        "options": options,
        "plan": plan,
        "reference": request.reference()?,
        "experimental": true,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engines::Request;
    use mlx_engine_builder::omlx_memory::{plan, Machine, Sample};

    fn parse(options: Value) -> serde_json::Result<Preview> {
        let request = json!({"action":"omlx_plan","options":options});
        let Request::OmlxPlan { options } = serde_json::from_value(request)? else {
            panic!()
        };
        Ok(options)
    }

    #[test]
    fn preview_rejects_injected_paths_telemetry_and_invalid_overrides() {
        for extra in [
            json!({"path":"/tmp"}),
            json!({"samples":[]}),
            json!({"budget_bytes":123}),
            json!({"endpoint":"http://localhost"}),
            json!({"expert_bytes":1}),
        ] {
            let mut v = json!({"bits":3,"context":4096});
            v.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            assert!(parse(v).is_err());
        }
        for invalid in [
            json!({"bits":3,"context":4096,"chunk_mib":65}),
            json!({"bits":4,"context":4096,"resident_slots":7}),
            json!({"bits":3,"context":32769}),
            json!({"bits":3,"context":4096,"kv_bits":4,"allow_kv8":true}),
        ] {
            assert!(parse(invalid).unwrap().request().is_err());
        }
    }

    #[test]
    fn preview_matches_archived_inventories_and_preserves_intent_on_deferral() {
        let archive: Value = serde_json::from_str(include_str!(
            "../../../../docs/benchmarks/muse-qwen-m4/2026-12-20-qwen4/residencia.json"
        ))
        .unwrap();
        let mac = Machine {
            physical_bytes: 24 << 30,
            working_set_bytes: 19_069_665_280,
        };
        for row in archive.as_array().unwrap() {
            let options=parse(json!({"bits":row["bits"],"context":4096,"resident_slots":192,"chunk_mib":64,"kv_bits":8})).unwrap();
            let request = options.request().unwrap();
            assert_eq!(request.expert_bytes, row["bytes"]["experts"]);
            assert_eq!(request.other_bytes, row["bytes"]["other"]);
            for pressure in [1, 2, 4] {
                let s = Sample {
                    pressure,
                    page_size_bytes: 16384,
                    elapsed_ms: 0,
                    free_pages: 1_200_000,
                    inactive_pages: 0,
                    compressor_pages: 1,
                    swapouts: 10,
                    gpu_used_bytes: None,
                };
                let decision = plan(
                    mac,
                    &[
                        s,
                        Sample {
                            elapsed_ms: 250,
                            ..s
                        },
                    ],
                    request,
                )
                .unwrap();
                let data = response(options, decision).unwrap();
                assert_eq!(
                    data["plan"]["action"],
                    if pressure == 1 { "load" } else { "defer" }
                );
                assert_eq!(data["reference"]["resident_slots"], 192);
                assert_eq!(data["reference"]["kv_bits"], 8);
                if pressure == 1 {
                    assert_eq!(
                        data["plan"]["estimated_peak_bytes"],
                        data["reference"]["estimated_peak_bytes"]
                    );
                    assert_eq!(data["plan"]["chunk_bytes"], 64 << 20);
                }
            }
        }
    }
}
