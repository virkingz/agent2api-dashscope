//! 网络一律交宿主；API Key 只经 `Authorization: Bearer` 头带出，不写进 URL 或日志。

use agent2api_wasm_sdk::{http, json, Error, Result, Value};

use super::{account::Snapshot, endpoint::Endpoint, errors};

pub struct Client {
    endpoint: Endpoint,
    key: String,
    source: Option<Snapshot>,
}

impl Client {
    pub fn new(endpoint: Endpoint, key: String) -> Result<Self> {
        if key.trim().is_empty() {
            return Err(Error::http(401, "百炼账号缺少 API Key，无法调用"));
        }
        Ok(Self { endpoint, key, source: None })
    }

    pub fn for_account() -> Result<Self> {
        let source = Snapshot::read()?;
        let mut client = Self::new(source.endpoint, source.key.clone())?;
        client.source = Some(source);
        Ok(client)
    }

    pub fn check(&self) -> Result<()> {
        self.source.as_ref().map_or(Ok(()), Snapshot::check)
    }

    pub fn endpoint(&self) -> Endpoint { self.endpoint }

    pub fn bearer(&self) -> Value {
        json!({
            "Authorization": format!("Bearer {}", self.key),
            "Content-Type": "application/json",
            "Accept": "application/json"
        })
    }

    pub fn redact(&self, message: &str) -> String { message.replace(&self.key, "[凭据已隐藏]") }

    /// `GET {compatible-mode}/models`：既是模型目录，也是「地址 + Key 是否配套」的在线校验。
    pub fn models_json(&self) -> Result<Value> {
        let url = self.endpoint.models_url();
        self.get(&url, "模型目录查询", true)
    }

    pub fn get(&self, url: &str, operation: &str, array_ok: bool) -> Result<Value> {
        self.check()?;
        let response = http::open("GET", url, self.bearer(), None).map_err(|mut error| {
            error.message = format!("{operation}失败：{}", self.redact(&error.message));
            error
        })?;
        self.check()?;
        let status = response.status;
        let bytes = response.bytes(8 * 1024 * 1024)?;
        self.check()?;
        let payload: Value = serde_json::from_slice(&bytes).map_err(|_| {
            Error::http(
                if status >= 400 { status } else { 502 },
                format!("{operation}未返回有效 JSON"),
            )
        })?;
        if !(200..300).contains(&status) {
            let mut error = errors::http_error(status, &payload);
            error.message = self.redact(&format!("{operation}失败：{}", error.message));
            return Err(error);
        }
        if !payload.is_object() && !(array_ok && payload.is_array()) {
            return Err(Error::http(502, format!("{operation}返回无法识别的响应")));
        }
        Ok(payload)
    }

}

/// 成功响应没有 `code`；OpenAI 兼容的错误帧带 `error`，原生错误帧带字符串 `code`。
pub fn succeeded(payload: &Value) -> bool {
    if payload.get("error").is_some_and(|error| !error.is_null() && error != &Value::Bool(false)) {
        return false;
    }
    !payload.get("code").is_some_and(Value::is_string)
}
