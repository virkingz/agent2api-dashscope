//! 只使用可被打包授权、且已经确认存在的 DashScope 固定域名。
//!
//! 四个共享域名承载按量付费的百炼模型服务；Token Plan 套餐走它自己的专属域名：
//! 国内站 `token-plan.cn-beijing.maas.aliyuncs.com`、国际站
//! `token-plan.ap-southeast-1.maas.aliyuncs.com`（与按量计费的 Key 不通用，两站 Key 也不通用）。
//! 这些专属域名都必须逐条精确声明（`https://*.aliyuncs.com` 之类的通配会被宿主拒绝）。
//! 其他百炼业务空间专属域名未在插件里声明，因此仍然无法直连。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub origin: &'static str,
    pub prefix: &'static str,
    pub label: &'static str,
    /// Token Plan 套餐地址：其模型目录由套餐提供，不应混入按量计费的内置图像型号。
    pub token_plan: bool,
}

pub const ENDPOINTS: &[Endpoint] = &[
    Endpoint { origin: "https://dashscope.aliyuncs.com", prefix: "dashscope-cn-", label: "华北2（北京）", token_plan: false },
    Endpoint { origin: "https://dashscope-intl.aliyuncs.com", prefix: "dashscope-intl-", label: "新加坡", token_plan: false },
    Endpoint { origin: "https://dashscope-us.aliyuncs.com", prefix: "dashscope-us-", label: "美国（弗吉尼亚）", token_plan: false },
    Endpoint { origin: "https://cn-hongkong.dashscope.aliyuncs.com", prefix: "dashscope-hk-", label: "中国香港", token_plan: false },
    Endpoint { origin: "https://token-plan.ap-southeast-1.maas.aliyuncs.com", prefix: "dashscope-tokenplan-", label: "Token Plan（国际站）", token_plan: true },
    Endpoint { origin: "https://token-plan.cn-beijing.maas.aliyuncs.com", prefix: "dashscope-tokenplan-cn-", label: "Token Plan（国内站）", token_plan: true },
];

pub const DEFAULT_INDEX: usize = 0;

impl Endpoint {
    /// OpenAI 兼容前缀：对话与模型目录走这里。
    pub fn compat(self) -> String { format!("{}/compatible-mode/v1", self.origin) }
    /// DashScope 原生前缀：生图与图生图走这里。
    pub fn native(self) -> String { format!("{}/api/v1", self.origin) }
    pub fn models_url(self) -> String { format!("{}/models", self.compat()) }
    pub fn chat_url(self) -> String { format!("{}/chat/completions", self.compat()) }
    pub fn image_url(self) -> String {
        format!("{}/services/aigc/multimodal-generation/generation", self.native())
    }
}

pub fn default_endpoint() -> Endpoint { ENDPOINTS[DEFAULT_INDEX] }

pub fn label_of(prefix: &str) -> &'static str {
    ENDPOINTS.iter().find(|endpoint| endpoint.prefix == prefix).map(|endpoint| endpoint.label).unwrap_or("共享域名")
}

/// 把用户填写的「API 地址」归一到受支持的共享域名；空值取默认（北京）。
/// 只认 https，允许带 `/api/v1`、`/compatible-mode/v1` 等路径后缀。
pub fn resolve(input: &str) -> Option<Endpoint> {
    let trimmed = input.trim();
    if trimmed.is_empty() { return Some(default_endpoint()); }
    let lower = trimmed.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = authority.rsplit('@').next().unwrap_or(authority);
    let host = host.split(':').next().unwrap_or(host).trim_end_matches('.');
    if host.is_empty() { return None; }
    ENDPOINTS.iter().copied().find(|endpoint| endpoint.origin.strip_prefix("https://") == Some(host))
}

pub fn supported() -> String {
    ENDPOINTS.iter()
        .map(|endpoint| format!("{}（{}）", endpoint.origin, endpoint.label))
        .collect::<Vec<_>>()
        .join("、")
}
