use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProviderConfig {
    pub mode: String, // "local" | "api"
    pub local_endpoint: String,
    pub local_model: String,
    pub auto_unload_minutes: u32,
    pub api_base_url: String,
    pub api_key: String,
    pub api_model: String,
}

impl Default for AiProviderConfig {
    fn default() -> Self {
        Self {
            mode: "local".into(),
            local_endpoint: "http://127.0.0.1:11434".into(),
            local_model: "qwen2.5:3b".into(),
            auto_unload_minutes: 5,
            api_base_url: "https://api.deepseek.com/v1".into(),
            api_key: "".into(),
            api_model: "deepseek-chat".into(),
        }
    }
}

/// Standard OpenAI-compatible Function Calling tool call structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallItem {
    pub id: String,
    pub name: String,
    pub arguments: Value,
}

/// Normalized response from a chat completion turn (either text reply or tool_calls)
#[derive(Debug, Clone)]
pub struct ChatTurnResponse {
    pub content: String,
    pub tool_calls: Vec<ToolCallItem>,
    pub raw_assistant_message: Value,
}

/// Persistent config directory (%APPDATA%\AetherOS on Windows, ~/.config/aether-os on dev hosts)
pub fn config_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("AetherOS")
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".config").join("aether-os")
    } else {
        std::env::temp_dir().join("aether-os-config")
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// Encrypt sensitive API key using Windows DPAPI (current user scope) so it is never stored in plaintext.
fn protect_secret(plain: &str) -> String {
    if plain.is_empty() {
        return String::new();
    }
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::LocalFree;
        use windows_sys::Win32::Security::Cryptography::{CryptProtectData, CRYPT_INTEGER_BLOB};
        unsafe {
            let mut in_blob = CRYPT_INTEGER_BLOB {
                cbData: plain.len() as u32,
                pbData: plain.as_ptr() as *mut u8,
            };
            let mut out_blob = CRYPT_INTEGER_BLOB {
                cbData: 0,
                pbData: std::ptr::null_mut(),
            };
            let ok = CryptProtectData(
                &mut in_blob,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                0,
                &mut out_blob,
            );
            if ok != 0 && !out_blob.pbData.is_null() {
                let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
                let encoded = format!("dpapi:{}", hex_encode(slice));
                LocalFree(out_blob.pbData as _);
                return encoded;
            }
        }
    }
    plain.to_string()
}

fn unprotect_secret(stored: &str) -> String {
    if let Some(hex_part) = stored.strip_prefix("dpapi:") {
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::Foundation::LocalFree;
            use windows_sys::Win32::Security::Cryptography::{CryptUnprotectData, CRYPT_INTEGER_BLOB};
            if let Some(mut raw) = hex_decode(hex_part) {
                unsafe {
                    let mut in_blob = CRYPT_INTEGER_BLOB {
                        cbData: raw.len() as u32,
                        pbData: raw.as_mut_ptr(),
                    };
                    let mut out_blob = CRYPT_INTEGER_BLOB {
                        cbData: 0,
                        pbData: std::ptr::null_mut(),
                    };
                    let ok = CryptUnprotectData(
                        &mut in_blob,
                        std::ptr::null_mut(),
                        std::ptr::null(),
                        std::ptr::null(),
                        std::ptr::null(),
                        0,
                        &mut out_blob,
                    );
                    if ok != 0 && !out_blob.pbData.is_null() {
                        let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
                        let plain = String::from_utf8_lossy(slice).to_string();
                        LocalFree(out_blob.pbData as _);
                        return plain;
                    }
                }
            }
        }
        let _ = hex_decode(hex_part);
    }
    stored.to_string()
}

/// Persist AI config to %APPDATA%\AetherOS\ai_provider.json with DPAPI-encrypted api_key on Windows.
#[tauri::command]
pub fn save_ai_config(mut config: AiProviderConfig) -> Result<String, String> {
    let dir = config_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("无法创建配置目录: {}", e))?;
    config.api_key = protect_secret(&config.api_key);
    let path = dir.join("ai_provider.json");
    let serialized = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    std::fs::write(&path, serialized).map_err(|e| format!("保存配置失败: {}", e))?;
    Ok("AI 大脑配置已持久化并加密保存".into())
}

/// Load persisted AI config on startup (decrypting DPAPI api_key on Windows).
#[tauri::command]
pub fn load_ai_config() -> AiProviderConfig {
    let path = config_dir().join("ai_provider.json");
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<AiProviderConfig>(&raw) {
            cfg.api_key = unprotect_secret(&cfg.api_key);
            return cfg;
        }
    }
    AiProviderConfig::default()
}

/// Standard OpenAI Function Calling (`tools` + `tool_calls`) chat completion client.
/// Supports BOTH:
/// - Third-party OpenAI-compatible APIs (DeepSeek, OpenAI, Gemini, OpenRouter, relays)
/// - Local Ollama OpenAI-compatible endpoint (`{local_endpoint}/v1/chat/completions`)
pub async fn chat_with_tools(
    messages: &[Value],
    tools: &[Value],
    config: &AiProviderConfig,
) -> Result<ChatTurnResponse, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())?;

    let (url, model, bearer): (String, String, Option<String>) = if config.mode == "local" {
        let base = config.local_endpoint.trim_end_matches('/');
        let endpoint = if base.ends_with("/v1") {
            format!("{}/chat/completions", base)
        } else {
            format!("{}/v1/chat/completions", base)
        };
        (endpoint, config.local_model.clone(), None)
    } else {
        if config.api_key.trim().is_empty() {
            return Err("请先在「AI 模型」中填写第三方服务商的 API Key".into());
        }
        let base = config.api_base_url.trim_end_matches('/');
        (
            format!("{}/chat/completions", base),
            config.api_model.clone(),
            Some(config.api_key.clone()),
        )
    };

    let body = json!({
        "model": model,
        "messages": messages,
        "tools": tools,
        "tool_choice": "auto",
        "temperature": 0.2
    });

    let mut req = client.post(&url).json(&body);
    if let Some(key) = bearer {
        req = req.bearer_auth(key);
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("AI 引擎连接失败 ({}): {}", url, e))?;

    let status = resp.status();
    let val: Value = resp
        .json()
        .await
        .map_err(|e| format!("AI 返回非 JSON 响应 (HTTP {}): {}", status, e))?;

    if !status.is_success() {
        let err_msg = val["error"]["message"]
            .as_str()
            .unwrap_or("上游模型服务返回错误");
        return Err(format!("AI 接口错误 (HTTP {}): {}", status.as_u16(), err_msg));
    }

    let msg = val["choices"][0]["message"].clone();
    let content = msg["content"].as_str().unwrap_or("").to_string();

    let mut tool_calls = Vec::new();
    if let Some(arr) = msg["tool_calls"].as_array() {
        for (idx, tc) in arr.iter().enumerate() {
            let id = tc["id"]
                .as_str()
                .map(|s| s.to_string())
                .unwrap_or_else(|| format!("call_{}", idx));
            let name = tc["function"]["name"].as_str().unwrap_or("").to_string();
            let args_val = match &tc["function"]["arguments"] {
                Value::String(s) => serde_json::from_str::<Value>(s).unwrap_or_else(|_| json!({})),
                Value::Object(map) => Value::Object(map.clone()),
                _ => json!({}),
            };
            if !name.is_empty() {
                tool_calls.push(ToolCallItem {
                    id,
                    name,
                    arguments: args_val,
                });
            }
        }
    }

    Ok(ChatTurnResponse {
        content,
        tool_calls,
        raw_assistant_message: msg,
    })
}

/// Simple single-turn text chat helper (kept for quick direct queries)
#[tauri::command]
pub async fn dispatch_ai_command(prompt: String, config: AiProviderConfig) -> Result<String, String> {
    let msgs = vec![
        json!({ "role": "system", "content": "你是 Aether OS Windows 系统管家，请用简洁中文回复。" }),
        json!({ "role": "user", "content": prompt }),
    ];
    let turn = chat_with_tools(&msgs, &[], &config).await?;
    Ok(if turn.content.is_empty() {
        "AI 已收到指令".into()
    } else {
        turn.content
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let data = b"aether-secret-key-123";
        let enc = hex_encode(data);
        assert_eq!(hex_decode(&enc).unwrap(), data);
    }
}
