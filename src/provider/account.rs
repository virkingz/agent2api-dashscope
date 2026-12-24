//! 账号秘密固定为 `{ baseUrl, apiKey, keyTail, region, name }`。
//! 添加账号是显式登录：用 OpenAI 兼容的模型目录接口在线确认「地址 + Key」配套，
//! 与余额、对话、生图这些有日常副作用的入口分开。

use agent2api_wasm_sdk::{self as sdk, json, Error, Result, Value};

use super::{client::Client, endpoint::{self, Endpoint}};

pub fn text(value: &Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|key| {
            value
                .get(*key)
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|text| !text.is_empty())
        })
        .unwrap_or("")
        .to_string()
}

fn key_from_payload(payload: &Value) -> String {
    let mut key = text(
        payload,
        &["apiKey", "api_key", "apikey", "accessToken", "access_token", "token", "key", "secret"],
    );
    while key.get(..7).is_some_and(|prefix| prefix.eq_ignore_ascii_case("bearer ")) {
        key = key[7..].trim().to_string();
    }
    key
}

fn base_from_payload(payload: &Value) -> String {
    text(
        payload,
        &["baseUrl", "base_url", "baseURL", "endpoint", "origin", "url", "address", "host", "apiBase"],
    )
}

pub fn api_key(secret: &Value) -> Result<String> {
    let key = key_from_payload(secret);
    if key.is_empty() {
        Err(Error::http(401, "百炼账号缺少 API Key，请重新粘贴"))
    } else if key.len() > 512
        || !key.is_ascii()
        || key.bytes().any(|byte| {
            byte.is_ascii_whitespace() || byte.is_ascii_control() || matches!(byte, b';' | b',')
        })
    {
        Err(Error::http(
            400,
            "百炼 API Key 格式无效，请只粘贴 sk- 开头的 Key 本身，不要带引号或整段配置",
        ))
    } else {
        Ok(key)
    }
}

fn unsupported_address(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.contains("maas.aliyuncs.com") {
        format!(
            "无法识别的百炼专属域名「{}」。目前只支持 Token Plan 国内站与国际站专属地址；其他业务空间专属域名未声明，插件无法直连。请改用 {}",
            raw.trim(),
            endpoint::supported()
        )
    } else {
        format!("无法识别的百炼 API 地址「{}」。请填写 {}", raw.trim(), endpoint::supported())
    }
}

pub fn endpoint_of(secret: &Value) -> Result<Endpoint> {
    let raw = base_from_payload(secret);
    endpoint::resolve(&raw).ok_or_else(|| Error::http(400, unsupported_address(&raw)))
}

pub fn key_tail(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    chars[chars.len().saturating_sub(4)..].iter().collect()
}

pub fn identity(secret: &Value) -> String {
    let prefix = secret["region"]
        .as_str()
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| endpoint_of(secret).ok().map(|endpoint| endpoint.prefix.to_string()))
        .unwrap_or_else(|| endpoint::default_endpoint().prefix.to_string());
    let tail = secret["keyTail"]
        .as_str()
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| key_tail(&key_from_payload(secret)));
    format!("{prefix}{tail}")
}

pub fn view(secret: &Value) -> Value {
    let key = key_from_payload(secret);
    let tail = if key.is_empty() { text(secret, &["keyTail"]) } else { key_tail(&key) };
    let name = text(secret, &["name"]);
    let label = secret["region"].as_str().map(endpoint::label_of);
    json!({
        "name": if name.is_empty() || (!key.is_empty() && name.contains(key.as_str())) {
            format!("百炼 {} ·{}", label.unwrap_or("共享域名"), tail)
        } else { name },
        "uid": "", "userId": "", "tokenTail": tail,
        "edition": label.unwrap_or("共享域名"),
        "baseUrl": secret["baseUrl"].as_str().unwrap_or(""),
        "hasAccessToken": !key.is_empty(), "hasSession": !key.is_empty(), "canRefresh": false
    })
}

/// 只保留当前宿主行用于原值核对，不把请求里的 account / identity 当作许可。
#[derive(Clone)]
pub struct Snapshot {
    pub record: Value,
    pub endpoint: Endpoint,
    pub key: String,
}

impl Snapshot {
    pub fn read() -> Result<Self> {
        let record = sdk::account()?;
        if record["id"].as_str().is_none_or(str::is_empty)
            || record["provider"].as_str() != Some(super::ID)
        {
            return Err(Error::http(409, "百炼当前账号不属于本插件"));
        }
        let endpoint = endpoint_of(&record["secret"])?;
        let key = api_key(&record["secret"])?;
        Ok(Self { record, endpoint, key })
    }

    pub fn check(&self) -> Result<()> {
        let current = sdk::account()?;
        if ["id", "provider", "identity", "secret", "desktop"]
            .iter()
            .any(|key| current[*key] != self.record[*key])
        {
            return Err(
                Error::http(409, "百炼账号或凭据已变化，未继续旧账号操作")
                    .with_code("account_changed"),
            );
        }
        Ok(())
    }
}

pub fn ensure() -> Result<String> { api_key(&sdk::account()?["secret"]) }

pub fn normalize(params: &Value) -> Result<Value> {
    let source = &params["source"];
    let (payload, file) = match source["kind"].as_str() {
        Some("manual") => {
            let payload = &source["payload"];
            if let Some(index) = payload.get("methodIndex") {
                if !index.as_u64().is_some_and(|index| index <= 1) {
                    return Err(Error::http(400, "百炼登录方式已变化，请重新选择"));
                }
            }
            let payload = payload
                .get("inputs")
                .filter(|value| value.is_object())
                .unwrap_or(payload);
            (payload.clone(), false)
        }
        Some("file_text") => {
            let raw = source["content"].as_str().unwrap_or("").trim();
            let payload = serde_json::from_str(raw).unwrap_or_else(|_| json!({ "apiKey": raw }));
            (payload, true)
        }
        Some("file_base64") => {
            return Err(Error::http(
                400,
                "百炼不支持二进制文件导入，请粘贴 API Key",
            ))
        }
        Some("desktop") => {
            return Err(Error::http(
                400,
                "百炼不支持导入本机登录态，请填写 API 地址与 API Key 添加账号",
            ))
        }
        _ => return Err(Error::http(400, "百炼请填写 API 地址与 API Key，或导入文本凭证")),
    };
    let mut payload = match payload
        .get("credentialText")
        .or_else(|| payload.get("credentialJson"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        Some(raw) => serde_json::from_str(raw).unwrap_or_else(|_| json!({ "apiKey": raw })),
        None => payload,
    };
    for _ in 0..3 {
        let nested = ["secret", "pluginSecret", "auth"]
            .iter()
            .find_map(|key| payload.get(*key).filter(|value| value.is_object()).cloned());
        if key_from_payload(&payload).is_empty() {
            if let Some(nested) = nested {
                payload = nested;
                continue;
            }
        }
        break;
    }
    let secret = if let Some(raw) = payload.as_str() {
        json!({ "apiKey": raw.trim() })
    } else {
        payload.clone()
    };
    let endpoint = endpoint_of(&secret)?;
    let key = api_key(&secret)?;
    let client = Client::new(endpoint, key.clone())?;
    // 在线校验：按量付费与 Token Plan 的模型目录只有有效 Key 才返回 200；
    // Coding Plan 的 `/v1/models` 是公开目录，不会校验 Key（错误 Key 会在首次对话时返回 401）。
    let models = client.models_json().map_err(|mut error| {
        error.message = format!(
            "{}；各地域、Token Plan、Coding Plan 的 API Key 相互独立，请确认 API 地址与 Key 配套（Token Plan 国内站：https://token-plan.cn-beijing.maas.aliyuncs.com；国际站：https://token-plan.ap-southeast-1.maas.aliyuncs.com；Coding Plan 国内站：https://coding.dashscope.aliyuncs.com；国际站：https://coding-intl.dashscope.aliyuncs.com）",
            client.redact(&error.message)
        );
        error
    })?;
    let tail = key_tail(&key);
    let mut name = text(params, &["name"]);
    if name.is_empty() && !file {
        name = text(&payload, &["name"]);
    }
    if name.contains(key.as_str()) {
        name.clear();
    }
    if name.is_empty() {
        name = format!("百炼 {} ·{}", endpoint.label, tail);
    }
    let secret = json!({
        "apiKey": key, "baseUrl": endpoint.origin, "keyTail": tail,
        "region": endpoint.prefix, "name": name,
        "modelCount": models["data"].as_array().map(Vec::len).unwrap_or(0)
    });
    Ok(json!({
        "identity": identity(&secret), "public": view(&secret),
        "secret": secret, "desktop": false
    }))
}
