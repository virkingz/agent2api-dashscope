//! 阿里云百炼（DashScope / Model Studio）提供商。
//!
//! 登录只要「API 地址 + API Key」；模型目录走 OpenAI 兼容的
//! `/compatible-mode/v1/models`；生图与图生图把百炼原生的
//! `multimodal-generation/generation` 同步接口翻译成标准 OpenAI images 形状。

#[path = "provider/account.rs"]
mod account;
#[path = "provider/chat.rs"]
mod chat;
#[path = "provider/client.rs"]
mod client;
#[path = "provider/endpoint.rs"]
mod endpoint;
#[path = "provider/errors.rs"]
mod errors;
#[path = "provider/images.rs"]
mod images;
#[path = "provider/login.rs"]
mod login;
#[path = "provider/models.rs"]
mod models;

use agent2api_wasm_sdk::{json, Error, Result, Value};

pub const ID: &str = "dashscope";

fn metadata() -> Value {
    json!({
        "id": ID,
        "label": "阿里云百炼（DashScope）",
        "order": 20,
        "capabilities": {
            "chat": true, "stateful": false, "refresh": false, "model_refresh": true,
            "usage": false, "checkin": false, "claims": false, "web_login": false,
            "sse_model_rewrite": false, "sse_strip_newline_chunks": false,
            "anonymous_default_session": false, "system_proxy_when_unset": false,
            "refresh_uses_account": true, "supports_default_model": false, "env_credentials": false
        },
        "login_methods": [{
            "kind": "token", "label": "API 地址 + API Key",
            "placeholder": "先填 API 地址，再粘贴 sk- 开头的 API Key",
            "extra_fields": [{
                "key": "baseUrl", "label": "API 地址（可选）",
                "placeholder": "https://dashscope.aliyuncs.com；Token Plan / Coding Plan 国内站、国际站专属地址见登录提示",
                "optional": true, "multiline": false
            }]
        }],
        "account_features": {
            "usage": false, "credit_detail": false, "identifier": ["baseUrl", "keyTail"],
            "long_lived": true
        },
        "refusal_finishes": ["content_filter", "safety"], "refusal_markers": [],
        "default_models": []
    })
}

pub fn handle(method: &str, params: Value) -> Result<Value> {
    match method {
        "init" => Ok(json!([metadata()])),
        "ping" => Ok(json!(true)),
        "provider.info" => Ok(metadata()),
        "admin.action" if params["action"] == "auth.methods" => {
            Ok(login::methods(params["payload"]["locale"].as_str().unwrap_or("zh-CN")))
        }
        "account.normalize" => account::normalize(&params),
        "account.view" => Ok(account::view(&params["secret"])),
        "account.identity" => Ok(json!(account::identity(&params["secret"]))),
        "token.ensure" | "token.refresh" => Ok(json!(account::ensure()?)),
        "token.expiring" => Ok(json!(false)),
        "models.list" => models::list(&params),
        "models.refresh" => models::refresh(&params),
        "conversation" => {
            chat::forward(params)?;
            Ok(Value::Null)
        }
        "images.capabilities" => Ok(json!({ "generation": true, "editing": true })),
        "images.generate" => images::generate(&params, false),
        "images.edit" => images::generate(&params, true),
        "classify" => Ok(errors::classify(errors::status(&params), &params["body"])),
        "is_error_response" => Ok(json!(
            errors::status(&params) >= 400 || !client::succeeded(&params["body"])
        )),
        "error.policy" => Ok(Value::Null),
        "retry.decision" => Ok(json!({ "action": "default" })),
        "retry_advice" => Ok(Value::Null),
        "refusal_markers" => Ok(json!({ "finishes": ["content_filter", "safety"], "markers": [] })),
        "cooldown_models" => Ok(json!({ "models": [] })),
        "reasoning_patch" => Ok(json!({
            "action": "skip",
            "reason": "百炼目录不提供思考能力位，按原始请求透传，不按模型名猜测"
        })),
        _ => Err(Error::unsupported()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 网关起 Wasm 时会把 init 的返回值按 `Vec<ProviderInfo>` 反序列化；
    /// 字段写错（例如 `extra_fields` 必须是对象数组）会直接导致安装失败。
    #[test]
    fn handshake_metadata_matches_host_protocol() {
        let providers: Vec<agent2api_provider_protocol::ProviderInfo> =
            serde_json::from_value(json!([metadata()]))
                .expect("init 返回的提供商信息必须能被网关协议解析");
        assert_eq!(providers.len(), 1);
        assert_eq!(providers[0].id.as_str(), ID);
        assert_eq!(providers[0].login_methods.len(), 1);
    }

    /// 用户粘贴 Token Plan 的完整 base URL（含 `/compatible-mode/v1`）也要归一成功，
    /// 并且每个可选地址都必须写进 wasm.json 的精确 origins，否则宿主会拦请求。
    #[test]
    fn token_plan_address_resolves_and_every_endpoint_is_declared() {
        let plan = endpoint::resolve(
            "https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1",
        )
        .expect("Token Plan 国际站地址必须可识别");
        assert!(plan.token_plan);
        assert_eq!(plan.origin, "https://token-plan.ap-southeast-1.maas.aliyuncs.com");
        assert_eq!(plan.models_url(), "https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1/models");
        assert_eq!(plan.chat_url(), "https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1/chat/completions");
        assert!(!endpoint::default_endpoint().token_plan);
        assert!(endpoint::resolve("https://workspace.cn-beijing.maas.aliyuncs.com").is_none());

        // 国内站 Token Plan：同一个套餐标记 + 独立域名，不与按量北京共享域名混淆。
        let china = endpoint::resolve(
            "https://token-plan.cn-beijing.maas.aliyuncs.com/compatible-mode/v1",
        )
        .expect("Token Plan 国内站地址必须可识别");
        assert!(china.token_plan);
        assert_eq!(china.origin, "https://token-plan.cn-beijing.maas.aliyuncs.com");
        assert_eq!(china.models_url(), "https://token-plan.cn-beijing.maas.aliyuncs.com/compatible-mode/v1/models");
        assert_eq!(china.chat_url(), "https://token-plan.cn-beijing.maas.aliyuncs.com/compatible-mode/v1/chat/completions");
        assert_ne!(china, endpoint::default_endpoint());
        assert_ne!(china, plan);

        let manifest: Value = serde_json::from_str(include_str!("../wasm.json")).unwrap();
        // 图片请求走 http::open_timeout，缺少 http.timeout.v1 会被宿主在发请求前拒绝。
        let requires = manifest["requires"].as_array().unwrap();
        for capability in [
            "http.v1",
            "http.timeout.v1",
            "clock.v1",
            "catalog.v1",
            "chat.stream.v1",
            "images.v1",
            "resources.v1",
            "resources.fetch-public.v1",
        ] {
            assert!(
                requires.iter().any(|item| item.as_str() == Some(capability)),
                "wasm.json requires 缺少 {capability}"
            );
        }
        let origins = manifest["origins"].as_array().unwrap();
        for entry in endpoint::ENDPOINTS {
            assert!(
                origins.iter().any(|origin| origin.as_str() == Some(entry.origin)),
                "wasm.json origins 缺少 {}",
                entry.origin
            );
        }
    }

    /// Coding Plan 的国内站与国际站地址也必须被识别，且 OpenAI 兼容前缀是 `/v1`。
    #[test]
    fn coding_plan_addresses_resolve_and_use_v1_paths() {
        for (origin, label) in [
            ("https://coding.dashscope.aliyuncs.com", "Coding Plan（国内站）"),
            ("https://coding-intl.dashscope.aliyuncs.com", "Coding Plan（国际站）"),
        ] {
            for input in [
                format!("{origin}/v1"),
                format!("{origin}/v1/chat/completions"),
                format!("{origin}/apps/anthropic"),
            ] {
                let endpoint = endpoint::resolve(&input).expect("Coding Plan 地址必须可识别");
                assert!(endpoint.coding_plan);
                assert!(!endpoint.token_plan);
                assert_eq!(endpoint.origin, origin);
                assert_eq!(endpoint.label, label);
                assert_eq!(endpoint.models_url(), format!("{origin}/v1/models"));
                assert_eq!(endpoint.chat_url(), format!("{origin}/v1/chat/completions"));
            }
        }
        // 不能把 Coding Plan 误当成按量付费地址，也不能把其他 maas 业务空间域名放进来。
        assert_ne!(
            endpoint::resolve("https://coding.dashscope.aliyuncs.com").unwrap(),
            endpoint::default_endpoint()
        );
        assert!(endpoint::resolve("https://coding-intl.dashscope.aliyuncs.com.evil.example").is_none());
        assert!(endpoint::resolve("http://coding.dashscope.aliyuncs.com").is_none());

        // 8 个地址的 prefix 必须互不相同，否则账号 identity 会冲突。
        let mut prefixes: Vec<&str> = endpoint::ENDPOINTS.iter().map(|entry| entry.prefix).collect();
        prefixes.sort_unstable();
        prefixes.dedup();
        assert_eq!(prefixes.len(), endpoint::ENDPOINTS.len());
        assert_eq!(endpoint::ENDPOINTS.len(), 8);
    }
}
