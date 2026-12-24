//! 声明式「API 地址 + API Key」表单；没有浏览器登录，也不读本机文件。

use agent2api_wasm_sdk::{json, Value};

pub fn methods(locale: &str) -> Value {
    let (address, address_hint, key, key_placeholder, instructions, import, import_label, import_hint) = match locale {
        "en" => (
            "API address", "Default: https://dashscope.aliyuncs.com. Also: https://dashscope-intl.aliyuncs.com, https://dashscope-us.aliyuncs.com, https://cn-hongkong.dashscope.aliyuncs.com. Token Plan: China https://token-plan.cn-beijing.maas.aliyuncs.com, intl https://token-plan.ap-southeast-1.maas.aliyuncs.com. Coding Plan: China https://coding.dashscope.aliyuncs.com, intl https://coding-intl.dashscope.aliyuncs.com",
            "API Key", "Paste an API Key starting with sk-",
            "Fill in the Bailian (DashScope) API address and API Key. Keys are region-scoped: the address and the key must belong to the same region. For Token Plan / Coding Plan, use the plan's own address and API Key.",
            "Import credentials text", "Credentials JSON or API Key",
            "Select or paste a Bailian credential file or API Key to import the account.",
        ),
        "zh-Hant" => (
            "API 位址", "預設 https://dashscope.aliyuncs.com；可用：https://dashscope-intl.aliyuncs.com、https://dashscope-us.aliyuncs.com、https://cn-hongkong.dashscope.aliyuncs.com；Token Plan：中國站 https://token-plan.cn-beijing.maas.aliyuncs.com、國際站 https://token-plan.ap-southeast-1.maas.aliyuncs.com；Coding Plan：中國站 https://coding.dashscope.aliyuncs.com、國際站 https://coding-intl.dashscope.aliyuncs.com",
            "API Key", "貼上 sk- 開頭的 API Key",
            "填寫百煉（DashScope）API 位址與 API Key。各地域的 Key 不能跨地域使用，位址與 Key 必須同屬一個地域；Token Plan / Coding Plan 請使用套餐專屬位址與 API Key。",
            "匯入憑據文字", "憑據 JSON 或 API Key",
            "選擇或貼上百煉憑據檔案或 API Key 即可匯入帳號。",
        ),
        "ja" => (
            "API アドレス", "既定 https://dashscope.aliyuncs.com；対応：https://dashscope-intl.aliyuncs.com、https://dashscope-us.aliyuncs.com、https://cn-hongkong.dashscope.aliyuncs.com；Token Plan：中国 https://token-plan.cn-beijing.maas.aliyuncs.com、国際 https://token-plan.ap-southeast-1.maas.aliyuncs.com；Coding Plan：中国 https://coding.dashscope.aliyuncs.com、国際 https://coding-intl.dashscope.aliyuncs.com",
            "API Key", "sk- で始まる API Key を貼り付け",
            "百煉（DashScope）の API アドレスと API Key を入力します。リージョンごとに Key は独立しており、アドレスと Key は同じリージョンである必要があります。Token Plan / Coding Plan はプラン専用のアドレスと API Key を使用してください。",
            "認証テキストを取り込む", "認証 JSON または API Key",
            "百煉の認証ファイルまたは API Key を選択・貼り付けてアカウントを取り込めます。",
        ),
        "ko" => (
            "API 주소", "기본값 https://dashscope.aliyuncs.com；지원: https://dashscope-intl.aliyuncs.com, https://dashscope-us.aliyuncs.com, https://cn-hongkong.dashscope.aliyuncs.com；Token Plan: 중국 https://token-plan.cn-beijing.maas.aliyuncs.com, 국제 https://token-plan.ap-southeast-1.maas.aliyuncs.com；Coding Plan: 중국 https://coding.dashscope.aliyuncs.com, 국제 https://coding-intl.dashscope.aliyuncs.com",
            "API Key", "sk-로 시작하는 API Key 붙여넣기",
            "바이롄(DashScope) API 주소와 API Key를 입력합니다. 리전별 Key는 서로 호환되지 않으며 주소와 Key가 같은 리전이어야 합니다. Token Plan / Coding Plan은 플랜 전용 주소와 API Key를 사용하세요.",
            "인증 텍스트 가져오기", "인증 JSON 또는 API Key",
            "바이롄 인증 파일 또는 API Key를 선택하거나 붙여넣어 계정을 가져올 수 있습니다.",
        ),
        "pt-BR" => (
            "Endereço da API", "Padrão https://dashscope.aliyuncs.com; também: https://dashscope-intl.aliyuncs.com, https://dashscope-us.aliyuncs.com, https://cn-hongkong.dashscope.aliyuncs.com; Token Plan: China https://token-plan.cn-beijing.maas.aliyuncs.com, internacional https://token-plan.ap-southeast-1.maas.aliyuncs.com; Coding Plan: China https://coding.dashscope.aliyuncs.com, internacional https://coding-intl.dashscope.aliyuncs.com",
            "API Key", "Cole uma API Key que comece com sk-",
            "Informe o endereço da API Bailian (DashScope) e a API Key. As chaves são por região: o endereço e a chave precisam ser da mesma região. Para o Token Plan / Coding Plan, use o endereço e a API Key exclusivos do plano.",
            "Importar texto de credenciais", "JSON de credenciais ou API Key",
            "Selecione ou cole um arquivo de credenciais ou API Key do Bailian para importar a conta.",
        ),
        _ => (
            "API 地址", "默认 https://dashscope.aliyuncs.com；可选：https://dashscope-intl.aliyuncs.com、https://dashscope-us.aliyuncs.com、https://cn-hongkong.dashscope.aliyuncs.com；Token Plan 国内站 https://token-plan.cn-beijing.maas.aliyuncs.com、国际站 https://token-plan.ap-southeast-1.maas.aliyuncs.com；Coding Plan 国内站 https://coding.dashscope.aliyuncs.com、国际站 https://coding-intl.dashscope.aliyuncs.com",
            "API Key", "粘贴 sk- 开头的 API Key",
            "填写百炼（DashScope）API 地址与 API Key。各地域的 API Key 相互独立、不能跨地域使用，地址与 Key 必须属于同一地域；Token Plan / Coding Plan 请使用套餐专属地址与 API Key。",
            "导入凭证文本", "凭证 JSON 或 API Key",
            "选择或粘贴百炼凭据文件或 API Key 即可导入账号。",
        ),
    };
    json!({ "methods": [
        { "methodIndex": 0, "type": "api", "label": key, "prompts": [
            { "key": "baseUrl", "type": "text", "label": address, "secret": false, "optional": true,
              "placeholder": address_hint },
            { "key": "apiKey", "type": "text", "label": key, "secret": true, "placeholder": key_placeholder }
          ], "instructions": instructions },
        { "methodIndex": 1, "type": "api", "label": import, "prompts": [
            { "key": "credentialText", "type": "text", "label": import_label, "secret": true }
          ], "instructions": import_hint }
    ] })
}
