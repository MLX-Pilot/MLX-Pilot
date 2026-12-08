use extism_pdk::*;
use serde_json::{json, Value};

const CATALOG: &str = include_str!("../../catalog.json");

#[plugin_fn]
pub fn list_templates(Json(_input): Json<Value>) -> FnResult<Json<Value>> {
    let templates: Vec<Value> = serde_json::from_str(CATALOG)?;
    Ok(Json(json!({ "templates": templates })))
}
