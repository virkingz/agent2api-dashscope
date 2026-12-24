//! 百炼错误信封有两套：原生 `{"code","message","request_id"}` 与 OpenAI 兼容
//! `{"error":{"message","type","code"}}`。内容安全拦截先于裸 4xx/429 判定。

use agent2api_wasm_sdk::{json, Error, Value};

pub fn status(params: &Value) -> u16 {
    ["status", "status_code", "code"]
        .iter()
        .find_map(|key| number(&params[*key]))
        .filter(|status| (100..600).contains(status))
        .map(|status| status as u16)
        .unwrap_or(502)
}

fn number(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| value.as_str()?.trim().parse().ok())
}

pub fn message(body: &Value) -> String {
    for value in [body.get("error"), Some(body)].into_iter().flatten() {
        if let Some(raw) = value.as_str().map(str::trim).filter(|raw| !raw.is_empty()) {
            return raw.chars().take(3000).collect();
        }
        for key in ["message", "Message", "msg"] {
            if let Some(raw) = value[key].as_str().map(str::trim).filter(|raw| !raw.is_empty()) {
                return raw.chars().take(3000).collect();
            }
        }
    }
    "百炼上游错误".to_string()
}

fn upstream_code(body: &Value) -> Option<i64> {
    [body.get("error"), Some(body)]
        .into_iter()
        .flatten()
        .find_map(|value| value.get("code").or_else(|| value.get("Code")).and_then(number))
}

pub fn classify(status: u16, body: &Value) -> Value {
    let raw = message(body);
    let lower = raw.to_ascii_lowercase();
    let code = upstream_code(body);
    let message = format!("上游返回 {status}: {raw}");
    let (kind, message) = if [
        "datainspectionfailed",
        "data inspection failed",
        "content_filter",
        "content policy",
        "内容审核",
        "内容安全",
    ]
    .iter()
    .any(|marker| lower.contains(marker))
    {
        (
            "content_blocked",
            format!("{message}；内容被百炼内容安全审核拦截，这不是账号问题；请调整提示词后重试"),
        )
    } else if status == 429 || lower.contains("throttling") {
        (
            "quota_limited",
            format!("{message}；百炼已触发限流（Throttling），稍后重试或切换其他账号"),
        )
    } else if ["arrearage", "insufficient balance", "insufficient_quota", "quota exceeded", "欠费"]
        .iter()
        .any(|marker| lower.contains(marker))
    {
        ("quota_limited", format!("{message}；百炼账号余额或额度不足，请充值后重试"))
    } else if matches!(status, 401 | 403) {
        ("token_expired", message)
    } else {
        ("fatal", message)
    };
    json!({ "kind": kind, "status": status, "message": message,
        "upstream_code": code, "reset_at": Value::Null })
}

pub fn http_error(status: u16, body: &Value) -> Error {
    let status = if (400..600).contains(&status) { status } else { 502 };
    let class = classify(status, body);
    let mut error = Error::http(status, class["message"].as_str().unwrap_or("百炼上游错误"))
        .with_code("dashscope_upstream");
    error.upstream_code = class["upstream_code"].as_i64();
    error
}

pub fn from_bytes(status: u16, bytes: &[u8]) -> Error {
    let body = serde_json::from_slice(bytes)
        .unwrap_or_else(|_| json!({ "message": String::from_utf8_lossy(bytes) }));
    http_error(status, &body)
}

pub fn event(error: &Error) -> Value {
    json!({ "error": { "message": error.message, "status": error.status.unwrap_or(502),
        "type": "upstream_error", "code": error.code, "upstream_code": error.upstream_code,
        "reset_at": error.reset_at, "credential_scope": error.credential_scope } })
}
