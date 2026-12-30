use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, State};

pub struct TakeoverState {
    pub ai_active: AtomicBool,
    pub cancel_requested: AtomicBool,
    pub last_ai_inject_ms: AtomicU64,
}

impl TakeoverState {
    pub fn new() -> Self {
        Self {
            ai_active: AtomicBool::new(false),
            cancel_requested: AtomicBool::new(false),
            last_ai_inject_ms: AtomicU64::new(0),
        }
    }

    pub fn reset_cancel(&self) {
        self.cancel_requested.store(false, Ordering::SeqCst);
    }

    pub fn request_cancel(&self) {
        self.cancel_requested.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel_requested.load(Ordering::SeqCst)
    }

    /// Record timestamp of an AI-injected SendInput event so our watchdog distinguishes
    /// AI simulated input from physical human mouse/keyboard override.
    pub fn mark_ai_injected(&self) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        self.last_ai_inject_ms.store(now, Ordering::SeqCst);
    }

    pub fn is_within_ai_inject_grace(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let last = self.last_ai_inject_ms.load(Ordering::SeqCst);
        now.saturating_sub(last) < 150
    }
}

#[tauri::command]
pub fn set_ai_takeover(enabled: bool, state: State<'_, Arc<TakeoverState>>) -> bool {
    state.ai_active.store(enabled, Ordering::SeqCst);
    if !enabled {
        state.request_cancel();
    }
    enabled
}

#[tauri::command]
pub fn get_ai_takeover(state: State<'_, Arc<TakeoverState>>) -> bool {
    state.ai_active.load(Ordering::SeqCst)
}

/// 50ms physical human-override watchdog:
/// - Uses Option<u32> baseline (safe even at dwTime == 0)
/// - Ignores AI's own injected SendInput grace window
/// - Yields control in < 0.1s, cancels active multi-step agent loop, and emits `ai-takeover-revoked`
pub fn spawn_human_override_watcher(state: Arc<TakeoverState>, app: AppHandle) {
    std::thread::spawn(move || {
        #[cfg(target_os = "windows")]
        {
            use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
            let mut baseline_tick: Option<u32> = None;

            loop {
                std::thread::sleep(std::time::Duration::from_millis(50));
                if state.ai_active.load(Ordering::SeqCst) {
                    let mut info = LASTINPUTINFO {
                        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
                        dwTime: 0,
                    };
                    unsafe {
                        if GetLastInputInfo(&mut info) != 0 {
                            match baseline_tick {
                                None => baseline_tick = Some(info.dwTime),
                                Some(prev) if info.dwTime != prev => {
                                    if state.is_within_ai_inject_grace() {
                                        baseline_tick = Some(info.dwTime);
                                    } else {
                                        state.ai_active.store(false, Ordering::SeqCst);
                                        state.request_cancel();
                                        baseline_tick = None;
                                        let _ = app.emit(
                                            "ai-takeover-revoked",
                                            "检测到物理键鼠输入，AI 已在 0.1s 内交还控制权并中止后续动作",
                                        );
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                } else {
                    baseline_tick = None;
                }
            }
        }

        #[cfg(not(target_os = "windows"))]
        {
            let _ = (state, app);
        }
    });
}
