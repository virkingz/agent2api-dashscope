//! 目录 = 上游 OpenAI 兼容 `/compatible-mode/v1/models` ∪ 已确认的图像型号静态表。
//! 上游目录只列举文本型号，图像型号不会出现，必须静态补齐才能在网关里被选中。

use agent2api_wasm_sdk::{self as sdk, json, Result, Value};

use super::{client::Client, images};

const TTL_MS: i64 = 10 * 60 * 1000;
const MAX_MODELS: usize = 4096;

fn empty() -> Value {
    json!({ "models": [], "meta": { "remote": false, "refreshed_at": 0 } })
}

pub fn list(params: &Value) -> Result<Value> {
    // 全局目录由宿主合并本家账号快照。没有账号时不能访问、也不能借用别人的目录。
    if params["account"].as_str().unwrap_or("").is_empty() {
        return Ok(empty());
    }
    cached()
}

fn cached() -> Result<Value> {
    let value = sdk::catalog::cached()?;
    Ok(if value["models"].is_array() && value["meta"].is_object() { value } else { empty() })
}

fn outcome(mut list: Value, refreshed: bool, message: Option<String>) -> Value {
    list["refreshed"] = json!(refreshed);
    list["count"] = json!(list["models"].as_array().map(Vec::len).unwrap_or(0));
    if let Some(message) = message {
        list["message"] = json!(message);
    }
    list
}

fn push_model(models: &mut Vec<Value>, id: &str) {
    if models.iter().any(|model| model["id"].as_str() == Some(id)) {
        return;
    }
    let mut model = json!({ "id": id, "name": id, "supportsToolCall": true });
    images::decorate(id, &mut model);
    models.push(model);
}

fn remote_ids(payload: &Value) -> Option<Vec<String>> {
    let rows = payload
        .get("data")
        .and_then(Value::as_array)
        .or_else(|| payload.get("models").and_then(Value::as_array))
        .or_else(|| payload.as_array())?;
    if rows.len() > MAX_MODELS {
        return None;
    }
    let mut ids = Vec::new();
    for row in rows {
        let id = row["id"]
            .as_str()
            .or_else(|| row["name"].as_str())
            .or_else(|| row.as_str())
            .map(str::trim)
            .filter(|id| !id.is_empty() && id.len() <= 512 && !id.chars().any(char::is_control));
        let Some(id) = id else { continue };
        if !ids.iter().any(|existing| existing == id) {
            ids.push(id.to_string());
        }
    }
    Some(ids)
}

pub fn refresh(params: &Value) -> Result<Value> {
    if params["account"].as_str().unwrap_or("").is_empty() {
        // 主程序会为每个账号单独调度；尚未加号不是上游失败。
        return Ok(outcome(empty(), false, None));
    }
    let previous = cached()?;
    let api = Client::for_account()?;
    if params["force"].as_bool() != Some(true) {
        let age = sdk::now().saturating_sub(previous["meta"]["refreshed_at"].as_i64().unwrap_or(0));
        if previous["meta"]["remote"] == true && (0..TTL_MS).contains(&age) {
            api.check()?;
            return Ok(outcome(previous, false, None));
        }
    }
    let (remote, message) = match api.models_json() {
        Ok(payload) => match remote_ids(&payload) {
            Some(ids) => (Some(ids), None),
            None => (
                None,
                Some("百炼模型目录格式无法识别（已只保留内置图像型号目录）".to_string()),
            ),
        },
        Err(error) if matches!(error.code.as_deref(), Some("account_changed")) => return Err(error),
        Err(error) => (
            None,
            Some(format!("{}；已只保留内置图像型号目录", error.message)),
        ),
    };
    let mut models = Vec::new();
    for id in remote.unwrap_or_default() {
        push_model(&mut models, &id);
    }
    // 内置图像型号只属于按量计费的百炼服务。Token Plan / Coding Plan 套餐地址的可用模型以
    // 上游目录为准，不能把按量型号混进套餐账号的清单里诱导用户选中。
    if !api.endpoint().token_plan && !api.endpoint().coding_plan {
        for entry in images::CATALOG {
            push_model(&mut models, entry.0);
        }
    }
    if models.is_empty() {
        return Ok(outcome(previous, false, message.or_else(|| Some("百炼模型目录为空".to_string()))));
    }
    let refreshed = sdk::catalog::refreshed(models);
    if refreshed.to_string().len() > 256 * 1024 {
        return Ok(outcome(
            previous,
            false,
            Some("百炼模型目录超过宿主限额（保留现有清单）".to_string()),
        ));
    }
    api.check()?;
    Ok(outcome(refreshed, true, message))
}
