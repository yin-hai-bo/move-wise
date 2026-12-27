use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
use tauri::Manager;

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    base_url: String,
    model: String,
    api_key: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicConfig {
    base_url: String,
    model: String,
    has_key: bool,
}

fn path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .local_data_dir()
        .map_err(|e| e.to_string())?
        .join("yinhaibo/move-wise/ai-config.dat"))
}

#[cfg(windows)]
fn protect(bytes: &[u8], encrypt: bool) -> Result<Vec<u8>, String> {
    use windows::{
        Win32::{
            Foundation::{HLOCAL, LocalFree},
            Security::Cryptography::*,
        },
        core::PCWSTR,
    };
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into().map_err(|_| "配置过长")?,
        pbData: bytes.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let result = if encrypt {
            CryptProtectData(&input, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        } else {
            CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output)
        };
        result.map_err(|_| "无法使用 Windows 用户凭据保护 AI 配置。")?;
        let data = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(output.pbData.cast())));
        Ok(data)
    }
}

#[cfg(not(windows))]
fn protect(_: &[u8], _: bool) -> Result<Vec<u8>, String> {
    Err("当前平台尚未支持安全保存 AI 配置。".into())
}

fn read(app: &tauri::AppHandle) -> Result<Config, String> {
    match fs::read(path(app)?) {
        Ok(data) => serde_json::from_slice(&protect(&data, false)?).map_err(|_| "AI 配置无法读取。".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(_) => Err("AI 配置无法读取。".into()),
    }
}

fn endpoint(base: &str) -> Result<url::Url, String> {
    let mut url = url::Url::parse(base.trim()).map_err(|_| "请输入有效的 API Base URL。")?;
    let local = matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"));
    if !(url.scheme() == "https" || url.scheme() == "http" && local)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err("API 地址须使用 HTTPS，本机模型可使用 HTTP。".into());
    }
    let path = format!("{}/chat/completions", url.path().trim_end_matches('/'));
    url.set_path(&path);
    Ok(url)
}

fn public(config: Config) -> PublicConfig {
    PublicConfig {
        base_url: config.base_url,
        model: config.model,
        has_key: !config.api_key.is_empty(),
    }
}

#[tauri::command]
pub fn ai_config(app: tauri::AppHandle) -> Result<PublicConfig, String> {
    Ok(public(read(&app)?))
}

fn validate_lengths(base_url: &str, model: &str, api_key: &str) -> Result<(), String> {
    for (label, value, limit) in [("API Base URL", base_url, 1024), ("Model", model, 256), ("API Key", api_key, 256)] {
        if value.encode_utf16().count() > limit {
            return Err(format!("{label} 最大长度为 {limit}。"));
        }
    }
    Ok(())
}

fn draft_config(old: Config, base_url: String, model: String, api_key: Option<String>) -> Result<Config, String> {
    validate_lengths(&base_url, &model, api_key.as_deref().unwrap_or_default())?;
    if !base_url.trim().is_empty() {
        endpoint(&base_url)?;
    }
    let key = api_key.unwrap_or_else(|| {
        if old.base_url == base_url.trim() {
            old.api_key
        } else {
            String::new()
        }
    });
    Ok(Config {
        base_url: base_url.trim().into(),
        model: model.trim().into(),
        api_key: key.trim().into(),
    })
}

#[tauri::command]
pub fn ai_save_config(app: tauri::AppHandle, base_url: String, model: String, api_key: Option<String>) -> Result<PublicConfig, String> {
    let config = draft_config(read(&app)?, base_url, model, api_key)?;
    let bytes = serde_json::to_vec(&config).map_err(|_| "无法保存 AI 配置。")?;
    crate::saves::replace(&path(&app)?, &protect(&bytes, true)?)?;
    Ok(public(config))
}

const SYSTEM: &str = "你是中国象棋教练。以提供的皮卡鱼评分、FEN、合法着法及参考变化为证据，用简洁中文解释这一着的实际影响、具体威胁和推荐走法的理由。评分均为玩家视角。区分实际走法、引擎参考变化和你的推测。只引用输入中的着法，不虚构强制变化、棋子位置或评分。证据不足就明确指出。避免复述棋子移动等无教学价值的描述。使用简单 Markdown 标题、列表和加粗组织内容，最多四个短段落。";

async fn complete(config: Config, system: &str, prompt: &str) -> Result<String, String> {
    if config.model.is_empty() {
        return Err("请先在设置中填写模型名称。".into());
    }
    let url = endpoint(&config.base_url)?;
    let body = serde_json::to_vec(&json!({"model": config.model, "messages": [
        {"role": "system", "content": system}, {"role": "user", "content": prompt}
    ]}))
    .map_err(|_| "无法准备 AI 请求。")?;
    tauri::async_runtime::spawn_blocking(move || {
        let response = post(&url, &config.api_key, &body)?;
        let data: Value = serde_json::from_slice(&response).map_err(|_| "AI 服务返回了无效数据。")?;
        answer(&data)
    })
    .await
    .map_err(|_| "AI 请求失败。")?
}

#[cfg(windows)]
fn post(url: &url::Url, key: &str, body: &[u8]) -> Result<Vec<u8>, String> {
    use std::{ffi::c_void, ptr::null_mut};
    use windows::{
        Win32::Networking::WinHttp::*,
        core::{HSTRING, PCWSTR, w},
    };
    struct Handle(*mut c_void);
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
    fn handle(raw: *mut c_void) -> Result<Handle, String> {
        if raw.is_null() {
            Err("无法连接 AI 服务，请检查网络。".into())
        } else {
            Ok(Handle(raw))
        }
    }
    let io = |_| "AI 网络请求失败或超时，请检查网络后重试。".to_string();
    if key.contains(['\r', '\n']) {
        return Err("API Key 格式无效。".into());
    }
    let mut headers = String::from("Content-Type: application/json\r\n");
    if !key.is_empty() {
        headers.push_str(&format!("Authorization: Bearer {key}\r\n"));
    }
    let headers: Vec<u16> = headers.encode_utf16().collect();
    let host = HSTRING::from(url.host_str().ok_or("API 地址无效。")?.trim_matches(['[', ']']));
    let path = HSTRING::from(url.path());
    let length = u32::try_from(body.len()).map_err(|_| "AI 请求过长。")?;
    unsafe {
        let proxy = if url.scheme() == "http" {
            WINHTTP_ACCESS_TYPE_NO_PROXY
        } else {
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
        };
        let session = handle(WinHttpOpen(w!("MoveWise"), proxy, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 10000, 10000, 15000, 75000).map_err(io)?;
        let connection = handle(WinHttpConnect(
            session.0,
            &host,
            url.port_or_known_default().ok_or("API 端口无效。")?,
            0,
        ))?;
        let flags = if url.scheme() == "https" {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let request = handle(WinHttpOpenRequest(
            connection.0,
            w!("POST"),
            &path,
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ))?;
        WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes()),
        )
        .map_err(io)?;
        WinHttpSendRequest(request.0, Some(&headers), Some(body.as_ptr().cast()), length, length, 0).map_err(io)?;
        WinHttpReceiveResponse(request.0, null_mut()).map_err(io)?;
        let mut status = 0u32;
        let mut size = 4u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut size,
            null_mut(),
        )
        .map_err(io)?;
        if !(200..300).contains(&status) {
            return Err(format!("AI 服务返回 HTTP {status}，请检查配置或额度。"));
        }
        let mut response = Vec::new();
        let mut buffer = [0u8; 8192];
        loop {
            let mut read = 0;
            WinHttpReadData(request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut read).map_err(io)?;
            if read == 0 {
                break;
            }
            response.extend_from_slice(&buffer[..read as usize]);
            if response.len() > 2 * 1024 * 1024 {
                return Err("AI 响应超过大小限制。".into());
            }
        }
        Ok(response)
    }
}

#[cfg(not(windows))]
fn post(_: &url::Url, _: &str, _: &[u8]) -> Result<Vec<u8>, String> {
    Err("当前平台尚未支持 AI 网络请求。".into())
}

fn answer(value: &Value) -> Result<String, String> {
    value["choices"][0]["message"]["content"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "AI 服务未返回讲解内容。".into())
}

#[tauri::command]
pub async fn ai_test(app: tauri::AppHandle, base_url: String, model: String, api_key: Option<String>) -> Result<(), String> {
    let config = draft_config(read(&app)?, base_url, model, api_key)?;
    complete(config, "请简短回复。", "回复 OK").await.map(|_| ())
}

#[tauri::command]
pub async fn ai_explain(app: tauri::AppHandle, evidence: Value) -> Result<String, String> {
    complete(read(&app)?, SYSTEM, &evidence.to_string()).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_draft_uses_input_and_only_reuses_key_for_same_address() {
        let saved = || Config {
            base_url: "https://example.com/v1".into(),
            model: "old".into(),
            api_key: "old-key".into(),
        };
        let draft = draft_config(saved(), "https://example.com/v1".into(), "new".into(), None).unwrap();
        assert_eq!(draft.model, "new");
        assert_eq!(draft.api_key, "old-key");
        let draft = draft_config(saved(), "https://other.example/v1".into(), "new".into(), None).unwrap();
        assert!(draft.api_key.is_empty());
        let draft = draft_config(saved(), "https://other.example/v1".into(), "new".into(), Some("new-key".into())).unwrap();
        assert_eq!(draft.api_key, "new-key");
        assert_eq!(draft.base_url, "https://other.example/v1");
    }
    #[test]
    fn configuration_input_length_limits() {
        assert!(validate_lengths(&"a".repeat(1024), &"a".repeat(256), &"a".repeat(256)).is_ok());
        assert!(validate_lengths(&"a".repeat(1025), "", "").is_err());
        assert!(validate_lengths("", &"a".repeat(257), "").is_err());
        assert!(validate_lengths("", "", &"a".repeat(257)).is_err());
        assert!(validate_lengths("", &"😀".repeat(129), "").is_err());
    }
    #[test]
    fn endpoint_checks() {
        assert_eq!(
            endpoint("https://example.com/v1/").unwrap().as_str(),
            "https://example.com/v1/chat/completions"
        );
        assert!(endpoint("http://localhost:11434/v1").is_ok());
        assert!(endpoint("http://example.com/v1").is_err());
        assert!(endpoint("https://user@example.com/v1").is_err());
    }
    #[test]
    fn response_content_required() {
        assert_eq!(answer(&json!({"choices":[{"message":{"content":"  OK  "}}]})).unwrap(), "OK");
        assert!(answer(&json!({"choices":[]})).is_err());
    }
    #[cfg(windows)]
    #[test]
    fn sends_chat_request_to_local_compatible_server() {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::time::Duration;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut first = String::new();
            reader.read_line(&mut first).unwrap();
            assert!(first.starts_with("POST /v1/chat/completions "));
            let mut length = 0;
            let mut authenticated = false;
            loop {
                let mut header = String::new();
                reader.read_line(&mut header).unwrap();
                if header.trim().is_empty() {
                    break;
                }
                let lower = header.to_ascii_lowercase();
                if let Some(n) = lower.strip_prefix("content-length:") {
                    length = n.trim().parse().unwrap();
                }
                if lower.trim() == "authorization: bearer test-key" {
                    authenticated = true;
                }
            }
            assert!(authenticated);
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let body: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(body["model"], "test-model");
            assert_eq!(body["messages"][1]["content"], "test-evidence");
            let response = r#"{"choices":[{"message":{"content":"test-answer"}}]}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                response.len(),
                response
            )
            .unwrap();
        });
        let config = Config {
            base_url: format!("http://{address}/v1"),
            model: "test-model".into(),
            api_key: "test-key".into(),
        };
        assert_eq!(
            tauri::async_runtime::block_on(complete(config, SYSTEM, "test-evidence")).unwrap(),
            "test-answer"
        );
        server.join().unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn encrypted_configuration_roundtrip() {
        let data = b"example-key";
        let encrypted = protect(data, true).unwrap();
        assert_ne!(encrypted, data);
        assert_eq!(protect(&encrypted, false).unwrap(), data);
    }
}
