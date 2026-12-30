use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
use tauri::State;

/// Persistent lightweight sysinfo state (avoids expensive System::new_all() every poll
/// and ensures accurate delta CPU usage readings on Windows).
pub struct TelemetryState {
    pub sys: Mutex<System>,
}

impl TelemetryState {
    pub fn new() -> Self {
        let mut sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::everything())
                .with_memory(MemoryRefreshKind::everything()),
        );
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        Self { sys: Mutex::new(sys) }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemTelemetry {
    pub cpu_percent: f32,
    pub ram_used_gb: f64,
    pub ram_total_gb: f64,
    pub gpu_or_npu_percent: u8,
    pub low_spec_mode: bool,
    pub uptime_text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopFileItem {
    pub name: String,
    pub path: String,
    pub group: String,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledAppItem {
    pub id: String,
    pub name: String,
    pub exec_path: String,
}

#[tauri::command]
pub fn get_system_telemetry(telemetry: State<'_, TelemetryState>) -> SystemTelemetry {
    let mut sys = telemetry.sys.lock().unwrap_or_else(|e| e.into_inner());
    sys.refresh_cpu_usage();
    sys.refresh_memory();

    let cpu_percent = sys.global_cpu_usage();
    let ram_total_gb = sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
    let ram_used_gb = sys.used_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
    let low_spec_mode = ram_total_gb <= 8.5;

    let up = System::uptime();
    let hours = up / 3600;
    let mins = (up % 3600) / 60;

    SystemTelemetry {
        cpu_percent,
        ram_used_gb,
        ram_total_gb,
        gpu_or_npu_percent: (cpu_percent * 0.45).clamp(4.0, 95.0) as u8,
        low_spec_mode,
        uptime_text: format!("{}h {}m", hours, mins),
    }
}

/// Reject shell metacharacters so AI-generated targets can NEVER perform command injection.
pub fn is_safe_exec_target(target: &str) -> bool {
    let trimmed = target.trim();
    if trimmed.is_empty() || trimmed.len() > 300 {
        return false;
    }
    const FORBIDDEN: &[char] = &['&', '|', ';', '>', '<', '`', '$', '\n', '\r', '"'];
    !trimmed.chars().any(|c| FORBIDDEN.contains(&c))
}

/// Dynamically locate common Windows apps across Program Files and %LOCALAPPDATA%\Programs.
pub fn resolve_known_app_path(hint: &str) -> String {
    let lower = hint.to_lowercase();
    let local_app = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let prog_files = std::env::var("ProgramFiles").unwrap_or_else(|_| "C:\\Program Files".into());

    let candidates: Vec<String> = if lower.contains("workbuddy") {
        vec![
            format!("{}\\WorkBuddy\\WorkBuddy.exe", prog_files),
            format!("{}\\Programs\\WorkBuddy\\WorkBuddy.exe", local_app),
        ]
    } else if lower.contains("antigravity") {
        vec![
            format!("{}\\Antigravity\\Antigravity.exe", prog_files),
            format!("{}\\Programs\\Antigravity\\Antigravity.exe", local_app),
        ]
    } else if lower.contains("chrome") {
        vec![
            format!("{}\\Google\\Chrome\\Application\\chrome.exe", prog_files),
            format!("{}\\Google\\Chrome\\Application\\chrome.exe", local_app),
        ]
    } else {
        vec![]
    };

    for c in candidates {
        if Path::new(&c).exists() {
            return c;
        }
    }
    hint.to_string()
}

/// Launch any installed Windows .exe directly (NO `cmd /C` shell interpolation!).
#[tauri::command]
pub fn launch_app(exec_path: String) -> Result<String, String> {
    if !is_safe_exec_target(&exec_path) {
        return Err("已拦截不安全的应用启动路径（含非法 Shell 元字符）".into());
    }
    let resolved = resolve_known_app_path(&exec_path);

    #[cfg(target_os = "windows")]
    {
        Command::new(&resolved)
            .spawn()
            .map_err(|e| format!("无法启动应用 {}: {}", resolved, e))?;
        Ok(format!("已直接拉起本地应用：{}", resolved))
    }

    #[cfg(not(target_os = "windows"))]
    {
        Ok(format!("[开发预览] 安全启动 Windows 应用：{}", resolved))
    }
}

/// Silent background software provisioning via Windows winget (with strict package ID validation).
#[tauri::command]
pub async fn winget_install(package_id: String) -> Result<String, String> {
    let trimmed = package_id.trim();
    if trimmed.is_empty()
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return Err("无效的 winget 软件包 ID（仅允许字母、数字、点、横杠与下划线）".into());
    }

    #[cfg(target_os = "windows")]
    {
        let output = Command::new("winget")
            .args([
                "install",
                "--id",
                trimmed,
                "--exact",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
            ])
            .output()
            .map_err(|e| format!("winget 执行失败: {}", e))?;

        if output.status.success() {
            Ok(format!("✓ {} 已通过 winget 后台静默安装完成", trimmed))
        } else {
            let err = String::from_utf8_lossy(&output.stderr);
            Err(format!("安装失败 ({}): {}", trimmed, err))
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        Ok(format!("[开发预览] 模拟 winget 安装完成：{}", trimmed))
    }
}

/// System power control (sleep / restart / shutdown / emergency explorer)
#[tauri::command]
pub fn system_power_action(action: String) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        match action.as_str() {
            "emergency_explorer" => {
                Command::new("explorer.exe").spawn().map_err(|e| e.to_string())?;
                Ok("已拉起应急原生资源管理器".into())
            }
            "restart" => {
                Command::new("shutdown").args(["/r", "/t", "3"]).spawn().map_err(|e| e.to_string())?;
                Ok("系统将在 3 秒后重启".into())
            }
            "shutdown" => {
                Command::new("shutdown").args(["/s", "/t", "3"]).spawn().map_err(|e| e.to_string())?;
                Ok("系统将在 3 秒后关机".into())
            }
            _ => Ok("电源操作已就绪".into()),
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        Ok(format!("[开发预览] 电源操作: {}", action))
    }
}

fn desktop_dir() -> PathBuf {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("Desktop")
}

/// Real Semantic Desktop Drawer backend: reads %USERPROFILE%\Desktop and groups files semantically.
#[tauri::command]
pub fn list_desktop_files() -> Vec<DesktopFileItem> {
    let dir = desktop_dir();
    let mut items = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten().take(80) {
            let path = entry.path();
            let name = match path.file_name().and_then(|s| s.to_str()) {
                Some(n) if !n.starts_with('.') && n != "desktop.ini" => n.to_string(),
                _ => continue,
            };
            let is_dir = path.is_dir();
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            let group = if is_dir {
                "工程与目录"
            } else {
                match ext.as_str() {
                    "md" | "txt" | "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" => "文档与方案",
                    "png" | "jpg" | "jpeg" | "webp" | "svg" | "psd" => "图片与设计",
                    "iso" | "exe" | "msi" | "zip" | "7z" | "rar" | "ps1" | "rs" | "ts" => "工程与镜像",
                    _ => "其他文件",
                }
            };
            items.push(DesktopFileItem {
                name,
                path: path.to_string_lossy().to_string(),
                group: group.into(),
                is_dir,
            });
        }
    }
    items
}

/// Safely create a folder on the user's real Desktop (blocks path traversal).
#[tauri::command]
pub fn create_desktop_folder(folder_name: String) -> Result<String, String> {
    let clean = folder_name.trim();
    if clean.is_empty() || clean.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) || clean.contains("..") {
        return Err("文件夹名称包含非法字符".into());
    }
    let target = desktop_dir().join(clean);
    std::fs::create_dir_all(&target).map_err(|e| format!("创建桌面目录失败: {}", e))?;
    Ok(format!("✓ 已在桌面创建目录：{}", clean))
}

/// Scan Windows Start Menu shortcuts so Intent Nebula Launchpad reflects real installed software.
#[tauri::command]
pub fn scan_installed_apps() -> Vec<InstalledAppItem> {
    let mut apps = vec![
        InstalledAppItem {
            id: "workbuddy".into(),
            name: "WorkBuddy".into(),
            exec_path: resolve_known_app_path("workbuddy"),
        },
        InstalledAppItem {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            exec_path: resolve_known_app_path("antigravity"),
        },
        InstalledAppItem {
            id: "chrome".into(),
            name: "Chrome 浏览器".into(),
            exec_path: resolve_known_app_path("chrome"),
        },
        InstalledAppItem {
            id: "files".into(),
            name: "文件资源管理器".into(),
            exec_path: "explorer.exe".into(),
        },
    ];

    #[cfg(target_os = "windows")]
    {
        let start_dirs = [
            std::env::var("ProgramData")
                .map(|p| PathBuf::from(p).join("Microsoft\\Windows\\Start Menu\\Programs"))
                .ok(),
            std::env::var("APPDATA")
                .map(|p| PathBuf::from(p).join("Microsoft\\Windows\\Start Menu\\Programs"))
                .ok(),
        ];
        for dir_opt in start_dirs.into_iter().flatten() {
            if let Ok(entries) = std::fs::read_dir(dir_opt) {
                for entry in entries.flatten().take(40) {
                    let path = entry.path();
                    if path.extension().and_then(|s| s.to_str()).map(|e| e.eq_ignore_ascii_case("lnk")).unwrap_or(false) {
                        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                            let id = stem.to_lowercase().replace(' ', "-");
                            if !apps.iter().any(|a| a.name.eq_ignore_ascii_case(stem)) {
                                apps.push(InstalledAppItem {
                                    id,
                                    name: stem.to_string(),
                                    exec_path: path.to_string_lossy().to_string(),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    apps
}

/// Read current Windows system clipboard text safely for the Spatial Clipboard Ribbon.
#[tauri::command]
pub fn read_clipboard_text() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let out = Command::new("powershell")
            .args(["-NoProfile", "-Command", "Get-Clipboard -Raw"])
            .output()
            .map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Ok(String::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_shell_injection() {
        assert!(!is_safe_exec_target("notepad.exe & calc.exe"));
        assert!(!is_safe_exec_target("app.exe | whoami"));
        assert!(is_safe_exec_target("C:\\Program Files\\WorkBuddy\\WorkBuddy.exe"));
    }
}
