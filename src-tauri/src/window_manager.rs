use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeWindowInfo {
    pub hwnd: isize,
    pub title: String,
    pub process_name: String,
}

/// Reserve top (38px menu bar) and bottom (88px spatial dock) workarea margins on Windows
/// so maximized native apps (WorkBuddy / Antigravity / Chrome) NEVER cover Aether OS chrome!
pub fn reserve_desktop_workarea() {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SystemParametersInfoW, SM_CXSCREEN, SM_CYSCREEN, SPIF_SENDCHANGE,
            SPI_SETWORKAREA,
        };
        unsafe {
            let screen_w = GetSystemMetrics(SM_CXSCREEN);
            let screen_h = GetSystemMetrics(SM_CYSCREEN);
            let mut work = RECT {
                left: 0,
                top: 40,
                right: screen_w,
                bottom: (screen_h - 90).max(400),
            };
            SystemParametersInfoW(
                SPI_SETWORKAREA,
                0,
                (&mut work as *mut RECT) as *mut core::ffi::c_void,
                SPIF_SENDCHANGE,
            );
        }
    }
}

/// Keep the Aether OS desktop backdrop window pinned below normal native application windows.
pub fn pin_backdrop_to_bottom(hwnd_raw: isize) {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, HWND_BOTTOM, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        };
        unsafe {
            SetWindowPos(
                hwnd_raw as HWND,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = hwnd_raw;
    }
}

/// Enumerate visible top-level native Windows application windows (excluding Aether OS itself)
#[tauri::command]
pub fn list_native_windows() -> Vec<NativeWindowInfo> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible,
        };

        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return 1;
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if copied > 0 {
                let title = String::from_utf16_lossy(&buf[..copied as usize]);
                if !title.contains("Aether OS") && title != "Program Manager" {
                    let list = &mut *(lparam as *mut Vec<NativeWindowInfo>);
                    list.push(NativeWindowInfo {
                        hwnd: hwnd as isize,
                        title,
                        process_name: "win32".into(),
                    });
                }
            }
            1
        }

        let mut windows: Vec<NativeWindowInfo> = Vec::new();
        unsafe {
            EnumWindows(Some(enum_cb), (&mut windows as *mut Vec<NativeWindowInfo>) as LPARAM);
        }
        windows
    }

    #[cfg(not(target_os = "windows"))]
    {
        vec![
            NativeWindowInfo { hwnd: 1001, title: "WorkBuddy — 办公协作".into(), process_name: "WorkBuddy.exe".into() },
            NativeWindowInfo { hwnd: 1002, title: "Antigravity — 空间开发".into(), process_name: "Antigravity.exe".into() },
        ]
    }
}

/// Bring any native Windows .exe window to foreground
#[tauri::command]
pub fn focus_native_window(hwnd: isize) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{SetForegroundWindow, ShowWindow, SW_RESTORE};
        unsafe {
            ShowWindow(hwnd as HWND, SW_RESTORE);
            SetForegroundWindow(hwnd as HWND);
        }
        Ok("已置顶目标原生窗口".into())
    }

    #[cfg(not(target_os = "windows"))]
    {
        Ok(format!("[开发预览] 已置顶窗口 HWND={}", hwnd))
    }
}

/// One-click Hyprland/Windows-style side-by-side split tiling for the top 2 visible native windows,
/// respecting the 40px top Aether Menu Bar and 90px bottom Spatial Dock.
#[tauri::command]
pub fn tile_native_windows() -> Result<String, String> {
    let wins = list_native_windows();
    if wins.is_empty() {
        return Ok("当前没有可分屏的外部原生窗口".into());
    }

    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, MoveWindow, ShowWindow, SM_CXSCREEN, SM_CYSCREEN, SW_RESTORE,
        };
        unsafe {
            let screen_w = GetSystemMetrics(SM_CXSCREEN);
            let screen_h = GetSystemMetrics(SM_CYSCREEN);
            let top_margin = 44;
            let bottom_margin = 94;
            let gap = 12;
            let work_h = (screen_h - top_margin - bottom_margin).max(300);
            let half_w = (screen_w - gap * 3) / 2;

            ShowWindow(wins[0].hwnd as HWND, SW_RESTORE);
            MoveWindow(wins[0].hwnd as HWND, gap, top_margin, half_w, work_h, 1);

            if wins.len() >= 2 {
                ShowWindow(wins[1].hwnd as HWND, SW_RESTORE);
                MoveWindow(wins[1].hwnd as HWND, gap * 2 + half_w, top_margin, half_w, work_h, 1);
                return Ok(format!("已左右平铺：{} | {}", wins[0].title, wins[1].title));
            }
            return Ok(format!("已左贴靠分屏：{}", wins[0].title));
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        Ok(format!("[开发预览] 已平铺分屏：{} 个窗口", wins.len().min(2)))
    }
}
