//! 百炼把文生图与图生图放在同一个原生同步接口上，本模块把它翻译成标准 OpenAI images 形状。
//!
//! 上游：`POST {origin}/api/v1/services/aigc/multimodal-generation/generation`
//! ```json
//! {"model":"qwen-image-3.0-pro",
//!  "input":{"messages":[{"role":"user","content":[{"text":"…"},{"image":"data:image/png;base64,…"}]}]},
//!  "parameters":{"size":"1024*1024","n":1,"watermark":false}}
//! ```
//! 回包：`output.choices[].message.content[].image` 是**仅 24 小时有效**的公网地址，
//! 官方要求立刻下载；本模块随即经宿主无凭据下载成当前调用的资源，再把
//! `{"resource": id}` 交给宿主 `materialize` 落成 `b64_json`，绝不回传裸 URL。

use agent2api_wasm_sdk::{self as sdk, images::Resource, json, Error, Result, Value};

use super::{account, client, errors};

/// 已确认走原生同步生图接口的型号：(id, 展示名, 支持文生图, 支持图生图)。
pub const CATALOG: &[(&str, &str, bool, bool)] = &[
    ("qwen-image-3.0-pro", "千问图像 3.0 Pro（旗舰）", true, true),
    ("qwen-image-3.0", "千问图像 3.0", true, true),
    ("qwen-image-2.1-pro", "千问图像 2.1 Pro（均衡）", true, true),
    ("qwen-image-2.1-turbo", "千问图像 2.1 Turbo（高性价比）", true, true),
    ("qwen-image-2.0-pro", "千问图像 2.0 Pro", true, true),
    ("qwen-image-2.0-pro-2026-06-22", "千问图像 2.0 Pro（2026-06-22）", true, true),
    ("qwen-image-2.0-pro-2026-04-22", "千问图像 2.0 Pro（2026-04-22）", true, true),
    ("qwen-image-2.0-pro-2026-03-03", "千问图像 2.0 Pro（2026-03-03）", true, true),
    ("qwen-image-2.0", "千问图像 2.0", true, true),
    ("qwen-image-2.0-2026-03-03", "千问图像 2.0（2026-03-03）", true, true),
    ("wan2.7-image-pro", "万相 2.7 图像 Pro", true, true),
    ("wan2.7-image", "万相 2.7 图像", true, true),
    ("wan2.6-image", "万相 2.6 图像生成与编辑", true, true),
    ("wan2.6-t2i", "万相 2.6 文生图", true, false),
    ("wan2.5-t2i-preview", "万相 2.5 文生图（预览）", true, false),
    ("wan2.5-i2i-preview", "万相 2.5 图生图（预览）", false, true),
    ("wan2.2-t2i-plus", "万相 2.2 文生图 Plus", true, false),
    ("wan2.2-t2i-flash", "万相 2.2 文生图 Flash", true, false),
    ("wan2.1-t2i-plus", "万相 2.1 文生图 Plus", true, false),
    ("wan2.1-t2i-turbo", "万相 2.1 文生图 Turbo", true, false),
    ("wanx2.1-imageedit", "万相 2.1 图像编辑", false, true),
];

pub fn entry(id: &str) -> Option<&'static (&'static str, &'static str, bool, bool)> {
    CATALOG.iter().find(|entry| entry.0.eq_ignore_ascii_case(id))
}

pub fn capabilities(id: &str) -> Option<(bool, bool)> {
    entry(id).map(|entry| (entry.2, entry.3))
}

pub fn decorate(id: &str, row: &mut Value) {
    if let Some(entry) = entry(id) {
        row["name"] = json!(entry.1);
        row["kind"] = json!("image");
        row["output_modalities"] = json!(["image"]);
        row["supports_image_generation"] = json!(entry.2);
        row["supports_image_editing"] = json!(entry.3);
        row["supportsToolCall"] = json!(false);
        row["supportsImages"] = json!(entry.3);
        row["supportsReasoning"] = json!(false);
    }
}

fn maximum_n(id: &str) -> u64 {
    let lower = id.to_ascii_lowercase();
    if lower.starts_with("qwen-image") { 6 } else { 4 }
}

fn maximum_images(id: &str) -> usize {
    let lower = id.to_ascii_lowercase();
    if lower.starts_with("qwen-image-3.0") {
        3
    } else if lower.starts_with("qwen-image") {
        10
    } else {
        10
    }
}

fn size_to_native(size: Option<&Value>) -> Result<Option<String>> {
    let Some(value) = size.filter(|value| !value.is_null()) else { return Ok(None) };
    let raw = value
        .as_str()
        .ok_or_else(|| Error::http(400, "百炼图片 size 必须是字符串"))?
        .trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    let upper = raw.to_ascii_uppercase();
    if matches!(upper.as_str(), "1K" | "2K" | "4K") {
        return Ok(Some(upper));
    }
    // OpenAI 用 WIDTHxHEIGHT，百炼原生用 WIDTH*HEIGHT。
    let Some((width, height)) = raw.split_once(['x', 'X', '*']) else {
        return Err(Error::http(400, "百炼图片 size 需要 WIDTHxHEIGHT（64 至 4096）或 1K/2K/4K"));
    };
    let (width, height) = (width.trim(), height.trim());
    let (width, height) = (width.parse::<u32>(), height.parse::<u32>());
    match (width, height) {
        (Ok(width), Ok(height)) if (64..=4096).contains(&width) && (64..=4096).contains(&height) => {
            Ok(Some(format!("{width}*{height}")))
        }
        _ => Err(Error::http(400, "百炼图片 size 需要 WIDTHxHEIGHT（64 至 4096）或 1K/2K/4K")),
    }
}

fn content_of(model: &str, prompt: &str, references: Option<&[String]>) -> Value {
    let Some(references) = references else {
        return json!([{ "text": prompt }]);
    };
    // 按厂商示例的 content 顺序：万相 2.6 把文本放在参考图之前，其余型号图在前。
    let text_first = model.to_ascii_lowercase().starts_with("wan2.6");
    let mut items: Vec<Value> = if text_first { vec![json!({ "text": prompt })] } else { Vec::new() };
    items.extend(references.iter().map(|reference| json!({ "image": reference })));
    if !text_first {
        items.push(json!({ "text": prompt }));
    }
    json!(items)
}

fn request_body(params: &Value, editing: bool) -> Result<Value> {
    let input = &params["body"];
    if !input.is_object() {
        return Err(Error::http(400, "百炼图片请求体必须是 JSON 对象"));
    }
    let model = input["model"]
        .as_str()
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .ok_or_else(|| Error::http(400, "百炼图片请求缺少模型名称"))?;
    if let Some((generation, edit)) = capabilities(model) {
        if editing && !edit {
            return Err(Error::http(
                400,
                "该百炼型号不支持图生图/图像编辑，请选择支持编辑的型号（如 qwen-image-3.0-pro、wan2.7-image-pro）",
            ));
        }
        if !editing && !generation {
            return Err(Error::http(400, "该百炼型号不支持文生图，请选择支持生成的型号"));
        }
    }
    let prompt = input["prompt"]
        .as_str()
        .map(str::trim)
        .filter(|prompt| !prompt.is_empty() && prompt.chars().count() <= 32_000)
        .ok_or_else(|| Error::http(400, "百炼图片 prompt 必须是非空文本，最多 32000 个字符"))?;
    let n = match input.get("n").filter(|value| !value.is_null()) {
        None => 1u64,
        Some(value) => value
            .as_u64()
            .filter(|n| (1..=maximum_n(model)).contains(n))
            .ok_or_else(|| {
                Error::http(400, format!("百炼 {model} 单次只支持 1 至 {} 张图片", maximum_n(model)))
            })?,
    };
    // 上游没有的字段一律显式拒绝，不静默丢弃。
    for field in ["mask", "style", "input_fidelity", "partial_images"] {
        if input.get(field).is_some_and(|value| !value.is_null()) {
            return Err(Error::http(400, format!("百炼原生图像接口暂不支持 {field}")));
        }
    }
    if input
        .get("output_format")
        .filter(|value| !value.is_null())
        .is_some_and(|value| {
            !value.as_str().is_some_and(|format| matches!(format, "png" | "jpeg" | "webp"))
        })
    {
        return Err(Error::http(400, "百炼图片输出格式只支持 png、jpeg 或 webp"));
    }
    if input
        .get("output_compression")
        .filter(|value| !value.is_null())
        .is_some_and(|value| {
            value.as_u64().is_none_or(|compression| compression > 100)
                || input["output_format"] != "jpeg"
        })
    {
        return Err(Error::http(400, "百炼 output_compression 仅支持 JPEG 的 0 至 100"));
    }
    for (field, allowed) in [
        ("quality", &["auto", "standard"][..]),
        ("background", &["auto", "opaque"][..]),
    ] {
        if let Some(value) = input.get(field).filter(|value| !value.is_null()) {
            if !value.as_str().is_some_and(|value| allowed.contains(&value)) {
                return Err(Error::http(400, format!("百炼不支持 {field}={value}")));
            }
        }
    }

    let references = if editing {
        let maximum = maximum_images(model);
        let images = input["images"]
            .as_array()
            .filter(|items| !items.is_empty() && items.len() <= maximum)
            .ok_or_else(|| {
                Error::http(400, format!("百炼参考图编辑需要 1 至 {maximum} 张图片"))
            })?;
        let mut urls = Vec::with_capacity(images.len());
        for image in images {
            let url = image["image_url"]
                .as_str()
                .map(str::trim)
                .filter(|url| !url.is_empty())
                .ok_or_else(|| Error::http(400, "百炼参考图缺少 image_url"))?;
            if !(url.starts_with("data:") || url.starts_with("https://") || url.starts_with("http://"))
            {
                return Err(Error::http(
                    400,
                    "百炼参考图必须是 data:{MIME};base64,… 或公网 URL",
                ));
            }
            urls.push(url.to_string());
        }
        Some(urls)
    } else {
        None
    };

    let mut parameters = json!({
        "n": n,
        "watermark": input["watermark"].as_bool().unwrap_or(false)
    });
    if let Some(size) = size_to_native(input.get("size"))? {
        parameters["size"] = json!(size);
    }
    if let Some(seed) = input["seed"].as_u64() {
        // 原生 seed 是 [0, 2147483647] 的整数。
        parameters["seed"] = json!(seed.min(2_147_483_647));
    }
    // 万相 2.7 明确不支持 prompt_extend，只在支持的型号上透传调用方意愿。
    if !model.to_ascii_lowercase().starts_with("wan2.7") {
        if let Some(extend) = input["prompt_extend"].as_bool() {
            parameters["prompt_extend"] = json!(extend);
        }
    }

    Ok(json!({
        "model": model,
        "input": { "messages": [{ "role": "user", "content": content_of(model, prompt, references.as_deref()) }] },
        "parameters": parameters
    }))
}

fn uncertain(message: impl std::fmt::Display) -> Error {
    Error::http(
        502,
        format!("百炼图片任务结果尚未确认：{message}；未重新提交，以免重复消耗额度"),
    )
    .with_code("image_output_uncertain")
}

fn collect_images(payload: &Value) -> Vec<String> {
    let mut urls = Vec::new();
    if let Some(choices) = payload["output"]["choices"].as_array() {
        for choice in choices {
            if let Some(content) = choice["message"]["content"].as_array() {
                for part in content {
                    if let Some(url) = part["image"]
                        .as_str()
                        .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
                    {
                        if !urls.iter().any(|existing| existing == url) {
                            urls.push(url.to_string());
                        }
                    }
                }
            }
        }
    }
    if urls.is_empty() {
        if let Some(results) = payload["output"]["results"].as_array() {
            for row in results {
                if let Some(url) = row["url"]
                    .as_str()
                    .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
                {
                    if !urls.iter().any(|existing| existing == url) {
                        urls.push(url.to_string());
                    }
                }
            }
        }
    }
    urls
}

pub fn generate(params: &Value, editing: bool) -> Result<Value> {
    let body = request_body(params, editing)?;
    let source = account::Snapshot::read()?;
    let endpoint = source.endpoint;
    let token = source.key.clone();
    if endpoint.coding_plan {
        return Err(Error::http(
            400,
            "Coding Plan 仅支持对话，不提供文生图 / 图生图接口；请改用按量付费或 Token Plan 的百炼地址",
        )
        .with_code("image_not_supported"));
    }
    let url = endpoint.image_url();
    source.check()?;
    let payload = client_post(&url, &token, &body, &source)?;
    let urls = collect_images(&payload);
    if urls.is_empty() {
        return Err(uncertain("百炼未返回任何图片地址"));
    }
    let mut data = Vec::with_capacity(urls.len());
    for url in urls {
        // 该地址仅 24 小时有效，必须立刻下载；宿主会校验来源、MIME、字节签名与大小并封存。
        let resource = Resource::fetch_public(&url).map_err(|error| uncertain(error.message))?;
        source.check()?;
        data.push(resource.image_result().map_err(|error| uncertain(error.message))?);
    }
    let usage = payload.get("usage").cloned().unwrap_or(Value::Null);
    source.check()?;
    Ok(sdk::images::response(data, usage))
}

fn client_post(url: &str, token: &str, body: &Value, source: &account::Snapshot) -> Result<Value> {
    use agent2api_wasm_sdk::http;
    let response = http::open_timeout(
        "POST",
        url,
        json!({
            "Authorization": format!("Bearer {token}"),
            "Content-Type": "application/json",
            "Accept": "application/json"
        }),
        Some(body),
        300_000,
    )
    .map_err(|error| {
        // open_timeout 会带上 timeout_ms，宿主因此要求同时声明 http.timeout.v1。
        // 权限检查发生在请求发出之前：这里失败了，就没有向上游提交任务，也不应误称「结果尚未确认」。
        if error.code.as_deref() == Some("forbidden") && error.message.contains("未获此能力授权") {
            Error::http(
                500,
                format!(
                    "百炼图片请求未发出（宿主拒绝：{}）；本次未消耗额度，请将插件升级到最新版后重试",
                    error.message
                ),
            )
            .with_code("image_request_not_sent")
        } else {
            uncertain(error.message.replace(token, "[凭据已隐藏]"))
        }
    })?;
    source.check()?;
    let status = response.status;
    let bytes = response
        .bytes(8 * 1024 * 1024)
        .map_err(|error| uncertain(error.message.replace(token, "[凭据已隐藏]")))?;
    source.check()?;
    let payload: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        json!({ "message": String::from_utf8_lossy(&bytes).to_string() })
    });
    if !(200..300).contains(&status) {
        let mut error = errors::http_error(status, &payload);
        error.message = error.message.replace(token, "[凭据已隐藏]");
        return Err(error);
    }
    if !client::succeeded(&payload) {
        return Err(uncertain(errors::message(&payload).replace(token, "[凭据已隐藏]")));
    }
    Ok(payload)
}
