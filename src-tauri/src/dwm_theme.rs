/// Windows 11 DWM visual unification controller
/// Applies dark-mode titlebars, rounded corners, and Acrylic/Mica backdrop styling
/// across standard Win32/UWP windows, and coordinates theme injection for supported apps.
#[tauri::command]
pub fn set_dwm_unified(enabled: bool) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use std::process::Command;
        let flag = if enabled { "1" } else { "0" };
        let _ = Command::new("powershell")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                "C:\\AetherOS\\scripts\\Apply-DwmVisualSync.ps1",
                "-Enabled",
                flag,
            ])
            .spawn();
        Ok(if enabled {
            "已启用全局 DWM 空间玻璃与暗色主题统一".into()
        } else {
            "已暂停全局 DWM 样式注入".into()
        })
    }

    #[cfg(not(target_os = "windows"))]
    {
        Ok(format!("[开发预览] DWM 视觉统一状态: {}", enabled))
    }
}
