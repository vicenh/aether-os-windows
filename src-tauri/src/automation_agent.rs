use crate::ai_engine::{chat_with_tools, config_dir, AiProviderConfig};
use crate::dwm_theme::set_dwm_unified;
use crate::system_bridge::{
    create_desktop_folder, launch_app, list_desktop_files, read_clipboard_text,
    resolve_known_app_path, scan_installed_apps, system_power_action, winget_install,
    TelemetryState,
};
use crate::takeover_guard::TakeoverState;
use crate::window_manager::{focus_native_window, list_native_windows, tile_native_windows};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolPlan {
    pub tool: String,
    pub target: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStepTrace {
    pub step: usize,
    pub tool: String,
    pub status: String, // "running" | "done" | "paused_approval" | "cancelled" | "error"
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentActionResult {
    pub reply: String,
    pub action_type: String,
    pub requires_approval: bool,
    pub approval_payload: Option<String>,
    pub steps: Vec<AgentStepTrace>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MovedFileRecord {
    from: String,
    to: String,
}

/// Complete 13-tool OpenAI Function Calling schema covering the entire Aether OS system:
/// - Perception (5): get_system_status, list_native_windows, scan_installed_apps, list_desktop_files, read_clipboard
/// - Safe Action (5): launch_app, focus_window, tile_windows, create_desktop_folder, set_visual_theme
/// - High-Risk Gated (3): winget_install, organize_downloads, system_power
fn build_os_tool_schemas() -> Vec<Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": "get_system_status",
                "description": "获取本机实时 CPU、内存占用、低配模式状态与开机时长。",
                "parameters": { "type": "object", "properties": {}, "required": [] }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_native_windows",
                "description": "列出当前 Windows 桌面上所有可见的原生应用窗口及其句柄(hwnd)与标题。",
                "parameters": { "type": "object", "properties": {}, "required": [] }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "scan_installed_apps",
                "description": "扫描开始菜单与系统目录，返回已安装软件列表及启动路径。",
                "parameters": { "type": "object", "properties": {}, "required": [] }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "list_desktop_files",
                "description": "读取用户桌面(Desktop)目录文件列表及其语义分组。",
                "parameters": { "type": "object", "properties": {}, "required": [] }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "read_clipboard",
                "description": "读取当前 Windows 系统剪贴板中的文本内容。",
                "parameters": { "type": "object", "properties": {}, "required": [] }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "launch_app",
                "description": "直接启动本地已安装的 Windows 应用（如 workbuddy、antigravity、chrome、explorer.exe 或具体 exe 路径）。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "target": { "type": "string", "description": "应用名或可执行文件路径" }
                    },
                    "required": ["target"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "focus_window",
                "description": "将指定句柄(hwnd)的原生 Windows 窗口置顶并恢复显示。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "hwnd": { "type": "integer", "description": "由 list_native_windows 返回的窗口句柄" }
                    },
                    "required": ["hwnd"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "tile_windows",
                "description": "将当前最活跃的两个原生 Windows 窗口自动左右平铺分屏（自动避让顶栏与 Dock）。",
                "parameters": { "type": "object", "properties": {}, "required": [] }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "create_desktop_folder",
                "description": "在用户桌面安全创建一个新的文件夹。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "folder_name": { "type": "string", "description": "新建文件夹名称（不含路径分隔符）" }
                    },
                    "required": ["folder_name"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "set_visual_theme",
                "description": "开启或暂停 Windows 全局 DWM 暗色玻璃视觉统一。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "enabled": { "type": "boolean", "description": "true 开启，false 暂停" }
                    },
                    "required": ["enabled"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "winget_install",
                "description": "[高危需人类审批] 通过 Windows winget 后台静默安装软件包。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "package_id": { "type": "string", "description": "标准 winget 包 ID，例如 Microsoft.VisualStudioCode、Obsidian.Obsidian、Gyan.FFmpeg" },
                        "reason": { "type": "string", "description": "简短中文安装原因" }
                    },
                    "required": ["package_id"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "organize_downloads",
                "description": "[高危需人类审批] 按文件类型自动归档整理用户 Downloads 下载目录（支持一键撤销）。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "reason": { "type": "string", "description": "简短中文整理说明" }
                    },
                    "required": []
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": "system_power",
                "description": "[高危需人类审批] 执行系统电源控制（restart 重启 / shutdown 关机 / emergency_explorer 拉起应急原生资源管理器）。",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "action": { "type": "string", "enum": ["restart", "shutdown", "emergency_explorer"] }
                    },
                    "required": ["action"]
                }
            }
        }),
    ]
}

fn emit_step(app: &AppHandle, trace: &AgentStepTrace) {
    let _ = app.emit("ai-agent-step", trace);
}

fn is_high_risk_tool(name: &str) -> bool {
    matches!(name, "winget_install" | "organize_downloads" | "system_power")
}

/// Generate a collision-free destination path (appends _1, _2, ... if file already exists).
fn unique_dest_path(dest_dir: &Path, file_name: &std::ffi::OsStr) -> PathBuf {
    let initial = dest_dir.join(file_name);
    if !initial.exists() {
        return initial;
    }
    let stem = Path::new(file_name).file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = Path::new(file_name).extension().and_then(|s| s.to_str());
    for idx in 1..=999 {
        let candidate_name = match ext {
            Some(e) => format!("{}_{}.{}", stem, idx, e),
            None => format!("{}_{}", stem, idx),
        };
        let candidate = dest_dir.join(candidate_name);
        if !candidate.exists() {
            return candidate;
        }
    }
    initial
}

/// Real local file organizer for Windows Downloads folder (collision-safe + one-click undo manifest)
fn organize_downloads_folder() -> Result<String, String> {
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).map_err(|e| e.to_string())?;
    let downloads = PathBuf::from(home).join("Downloads");
    if !downloads.exists() {
        return Ok("下载目录为空，无需整理".into());
    }
    let mut records: Vec<MovedFileRecord> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&downloads) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
            let bucket = match ext.as_str() {
                "png" | "jpg" | "jpeg" | "webp" | "svg" => "Images",
                "pdf" | "docx" | "xlsx" | "pptx" | "md" | "txt" => "Documents",
                "zip" | "7z" | "rar" | "tar" | "gz" => "Archives",
                "exe" | "msi" | "msix" => "Installers",
                _ => continue,
            };
            let dest_dir = downloads.join(bucket);
            let _ = std::fs::create_dir_all(&dest_dir);
            if let Some(fname) = path.file_name() {
                let dest = unique_dest_path(&dest_dir, fname);
                if std::fs::rename(&path, &dest).is_ok() {
                    records.push(MovedFileRecord {
                        from: path.to_string_lossy().to_string(),
                        to: dest.to_string_lossy().to_string(),
                    });
                }
            }
        }
    }

    if !records.is_empty() {
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(json) = serde_json::to_string_pretty(&records) {
            let _ = std::fs::write(dir.join("last_organize_undo.json"), json);
        }
    }

    Ok(format!("✓ 已安全归档整理下载目录，共移动 {} 个文件（支持一键撤销）", records.len()))
}

#[tauri::command]
pub fn undo_last_organize() -> Result<String, String> {
    let undo_path = config_dir().join("last_organize_undo.json");
    let raw = std::fs::read_to_string(&undo_path).map_err(|_| "没有可撤销的归档记录".to_string())?;
    let records: Vec<MovedFileRecord> = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let mut restored = 0usize;
    for rec in records.into_iter().rev() {
        if Path::new(&rec.to).exists() && std::fs::rename(&rec.to, &rec.from).is_ok() {
            restored += 1;
        }
    }
    let _ = std::fs::remove_file(&undo_path);
    Ok(format!("↩ 已撤销上次归档，恢复 {} 个文件到原路径", restored))
}

/// Immediately cancel an in-flight multi-step AI agent loop (triggered by Esc or Abort button)
#[tauri::command]
pub fn cancel_ai_agent_task(takeover: State<'_, Arc<TakeoverState>>) -> String {
    takeover.request_cancel();
    "已中止 AI 多步自动化任务".into()
}

/// Execute a single non-high-risk OS tool and return its JSON/text observation for the ReAct loop
fn execute_safe_tool(
    name: &str,
    args: &Value,
    telemetry: &TelemetryState,
) -> Result<String, String> {
    match name {
        "get_system_status" => {
            let mut sys = telemetry.sys.lock().unwrap_or_else(|e| e.into_inner());
            sys.refresh_cpu_usage();
            sys.refresh_memory();
            let cpu = sys.global_cpu_usage();
            let total_gb = sys.total_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
            let used_gb = sys.used_memory() as f64 / (1024.0 * 1024.0 * 1024.0);
            Ok(json!({
                "cpuPercent": (cpu * 10.0).round() / 10.0,
                "ramUsedGb": (used_gb * 10.0).round() / 10.0,
                "ramTotalGb": (total_gb * 10.0).round() / 10.0,
                "lowSpecMode": total_gb <= 8.5
            })
            .to_string())
        }
        "list_native_windows" => {
            let wins = list_native_windows();
            serde_json::to_string(&wins).map_err(|e| e.to_string())
        }
        "scan_installed_apps" => {
            let apps = scan_installed_apps();
            serde_json::to_string(&apps).map_err(|e| e.to_string())
        }
        "list_desktop_files" => {
            let files = list_desktop_files();
            serde_json::to_string(&files).map_err(|e| e.to_string())
        }
        "read_clipboard" => read_clipboard_text(),
        "launch_app" => {
            let target = args["target"].as_str().unwrap_or("");
            launch_app(target.to_string())
        }
        "focus_window" => {
            let hwnd = args["hwnd"].as_i64().unwrap_or(0) as isize;
            focus_native_window(hwnd)
        }
        "tile_windows" => tile_native_windows(),
        "create_desktop_folder" => {
            let folder_name = args["folder_name"].as_str().unwrap_or("Aether_新目录");
            create_desktop_folder(folder_name.to_string())
        }
        "set_visual_theme" => {
            let enabled = args["enabled"].as_bool().unwrap_or(true);
            set_dwm_unified(enabled)
        }
        _ => Err(format!("未知工具: {}", name)),
    }
}

/// Deterministic offline fallback when neither local Ollama nor cloud API is reachable
fn offline_fallback_plan(prompt: &str) -> ToolPlan {
    let lower = prompt.to_lowercase();
    if lower.contains("分屏") || lower.contains("平铺") {
        ToolPlan { tool: "tile_windows".into(), target: "".into(), reason: "将当前活跃原生窗口左右平铺".into() }
    } else if lower.contains("整理") && (lower.contains("下载") || lower.contains("文件")) {
        ToolPlan { tool: "organize_downloads".into(), target: "Downloads".into(), reason: "按文件类型归档整理下载目录".into() }
    } else if lower.contains("装") || lower.contains("install") {
        let pkg = prompt.replace("帮我", "").replace("安装", "").replace("装一个", "").replace("装", "").trim().to_string();
        ToolPlan {
            tool: "winget_install".into(),
            target: if pkg.is_empty() { "Microsoft.VisualStudioCode".into() } else { pkg },
            reason: "通过 winget 后台静默安装软件".into(),
        }
    } else if lower.contains("workbuddy") {
        ToolPlan { tool: "launch_app".into(), target: resolve_known_app_path("workbuddy"), reason: "启动预装 WorkBuddy".into() }
    } else if lower.contains("antigravity") {
        ToolPlan { tool: "launch_app".into(), target: resolve_known_app_path("antigravity"), reason: "启动 Antigravity".into() }
    } else {
        ToolPlan { tool: "reply".into(), target: prompt.to_string(), reason: "当前 AI 服务未连接，请在「AI 模型」配置本地 Ollama 或第三方 API Key".into() }
    }
}

/// Standard Multi-Step ReAct OS Automation Engine (up to 6 turns):
/// 1. Injects live OS snapshot (open windows + desktop file count)
/// 2. Calls OpenAI-compatible Function Calling (`tools` + `tool_calls`)
/// 3. Executes perception & safe actions autonomously across multiple steps
/// 4. Pauses immediately on high-risk actions (`winget_install`, `organize_downloads`, `system_power`) for human approval
/// 5. Checks `takeover.is_cancelled()` before EVERY step and emits live `ai-agent-step` events to frontend
#[tauri::command]
pub async fn run_ai_agent_task(
    prompt: String,
    config: AiProviderConfig,
    app: AppHandle,
    takeover: State<'_, Arc<TakeoverState>>,
    telemetry: State<'_, TelemetryState>,
) -> Result<AgentActionResult, String> {
    takeover.reset_cancel();

    let tools = build_os_tool_schemas();
    let wins = list_native_windows();
    let desktop_count = list_desktop_files().len();
    let win_summary = if wins.is_empty() {
        "无外部窗口".to_string()
    } else {
        wins.iter()
            .take(6)
            .map(|w| format!("{} (hwnd={})", w.title, w.hwnd))
            .collect::<Vec<_>>()
            .join(" | ")
    };

    let system_prompt = format!(
        "你是 Aether OS Windows 11 底层全系统 AI 自动化内核。\
        你可以连续调用多个工具（先感知再操作）来完成用户的复合指令。\
        当前系统快照：活跃原生窗口=[{}]，桌面文件数={}。\
        原则：1) 优先用工具完成真实系统操作，不要空口答应；2) 高危操作(winget_install/organize_downloads/system_power)只需发起调用，系统会自动弹窗交由人类审批；3) 所有步骤完成后用简洁中文汇报结果。",
        win_summary, desktop_count
    );

    let mut messages = vec![
        json!({ "role": "system", "content": system_prompt }),
        json!({ "role": "user", "content": prompt }),
    ];

    let mut steps: Vec<AgentStepTrace> = Vec::new();
    const MAX_TURNS: usize = 6;

    for turn_idx in 1..=MAX_TURNS {
        if takeover.is_cancelled() {
            let cancel_trace = AgentStepTrace {
                step: turn_idx,
                tool: "human_override".into(),
                status: "cancelled".into(),
                summary: "人类已接管或按下中止，停止后续自动化步骤".into(),
            };
            emit_step(&app, &cancel_trace);
            steps.push(cancel_trace);
            return Ok(AgentActionResult {
                reply: "已按你的指令中止后续自动化步骤。".into(),
                action_type: "cancelled".into(),
                requires_approval: false,
                approval_payload: None,
                steps,
            });
        }

        let turn = match chat_with_tools(&messages, &tools, &config).await {
            Ok(t) => t,
            Err(api_err) => {
                // Graceful deterministic fallback if offline or local model unreachable
                let plan = offline_fallback_plan(&prompt);
                let step = AgentStepTrace {
                    step: 1,
                    tool: plan.tool.clone(),
                    status: "done".into(),
                    summary: format!("离线快速通道：{}", plan.reason),
                };
                emit_step(&app, &step);
                steps.push(step);

                return match plan.tool.as_str() {
                    "launch_app" => Ok(AgentActionResult {
                        reply: launch_app(plan.target)?,
                        action_type: "launch_app".into(),
                        requires_approval: false,
                        approval_payload: None,
                        steps,
                    }),
                    "tile_windows" => Ok(AgentActionResult {
                        reply: tile_native_windows()?,
                        action_type: "tile_windows".into(),
                        requires_approval: false,
                        approval_payload: None,
                        steps,
                    }),
                    "winget_install" | "organize_downloads" => {
                        let payload = serde_json::to_string(&plan).map_err(|e| e.to_string())?;
                        Ok(AgentActionResult {
                            reply: format!("AI 计划执行高危系统动作「{}」（目标：{}）。是否批准放行？", plan.reason, plan.target),
                            action_type: plan.tool,
                            requires_approval: true,
                            approval_payload: Some(payload),
                            steps,
                        })
                    }
                    _ => Ok(AgentActionResult {
                        reply: format!("{}（详情：{}）", plan.reason, api_err),
                        action_type: "reply".into(),
                        requires_approval: false,
                        approval_payload: None,
                        steps,
                    }),
                };
            }
        };

        // No more tool calls -> final answer from LLM!
        if turn.tool_calls.is_empty() {
            return Ok(AgentActionResult {
                reply: if turn.content.is_empty() {
                    format!("✓ 已完成 {} 步系统自动化操作", steps.len())
                } else {
                    turn.content
                },
                action_type: if steps.is_empty() { "reply".into() } else { "multi_step_done".into() },
                requires_approval: false,
                approval_payload: None,
                steps,
            });
        }

        // Push assistant message containing tool_calls into ReAct history
        messages.push(turn.raw_assistant_message);

        for tc in turn.tool_calls {
            if takeover.is_cancelled() {
                return Ok(AgentActionResult {
                    reply: "人类已接管，已中止剩余工具调用。".into(),
                    action_type: "cancelled".into(),
                    requires_approval: false,
                    approval_payload: None,
                    steps,
                });
            }

            let step_num = steps.len() + 1;

            // High-risk gate: pause loop immediately and request explicit human approval!
            if is_high_risk_tool(&tc.name) {
                let (target, reason) = match tc.name.as_str() {
                    "winget_install" => (
                        tc.arguments["package_id"].as_str().unwrap_or("").to_string(),
                        tc.arguments["reason"].as_str().unwrap_or("后台静默安装软件").to_string(),
                    ),
                    "organize_downloads" => (
                        "Downloads".to_string(),
                        tc.arguments["reason"].as_str().unwrap_or("按类型整理下载目录（可撤销）").to_string(),
                    ),
                    "system_power" => (
                        tc.arguments["action"].as_str().unwrap_or("emergency_explorer").to_string(),
                        "执行系统电源/应急恢复操作".to_string(),
                    ),
                    _ => ("".into(), "高危系统操作".into()),
                };
                let plan = ToolPlan {
                    tool: tc.name.clone(),
                    target: target.clone(),
                    reason: reason.clone(),
                };
                let trace = AgentStepTrace {
                    step: step_num,
                    tool: tc.name.clone(),
                    status: "paused_approval".into(),
                    summary: format!("等待人类审批：{} ({})", reason, target),
                };
                emit_step(&app, &trace);
                steps.push(trace);

                let payload = serde_json::to_string(&plan).map_err(|e| e.to_string())?;
                return Ok(AgentActionResult {
                    reply: format!("AI 计划执行高危动作「{}」（目标：{}）。是否批准放行？", reason, target),
                    action_type: tc.name,
                    requires_approval: true,
                    approval_payload: Some(payload),
                    steps,
                });
            }

            // Emit running step
            emit_step(
                &app,
                &AgentStepTrace {
                    step: step_num,
                    tool: tc.name.clone(),
                    status: "running".into(),
                    summary: format!("步骤 {} · 正在调用 {}", step_num, tc.name),
                },
            );

            let (status, obs) = match execute_safe_tool(&tc.name, &tc.arguments, &telemetry) {
                Ok(out) => ("done".to_string(), out),
                Err(err) => ("error".to_string(), format!("ERROR: {}", err)),
            };

            let short_obs: String = obs.chars().take(120).collect();
            let done_trace = AgentStepTrace {
                step: step_num,
                tool: tc.name.clone(),
                status,
                summary: format!("{} → {}", tc.name, short_obs),
            };
            emit_step(&app, &done_trace);
            steps.push(done_trace);

            // Feed real OS observation back to LLM for the next ReAct turn
            messages.push(json!({
                "role": "tool",
                "tool_call_id": tc.id,
                "content": obs
            }));
        }
    }

    Ok(AgentActionResult {
        reply: format!("✓ 已完成 {} 步自动化执行（已达单次最大步数保护上限）", steps.len()),
        action_type: "multi_step_done".into(),
        requires_approval: false,
        approval_payload: None,
        steps,
    })
}

/// Execute a previously paused high-risk action after explicit human approval
#[tauri::command]
pub async fn execute_approved_action(payload_json: String) -> Result<String, String> {
    let plan: ToolPlan = serde_json::from_str(&payload_json).map_err(|e| format!("无效审批负载: {}", e))?;
    match plan.tool.as_str() {
        "winget_install" => winget_install(plan.target).await,
        "organize_downloads" => organize_downloads_folder(),
        "system_power" => system_power_action(plan.target),
        _ => Ok("动作已完成".into()),
    }
}

/// Win32 SendInput safe key/mouse action helper — always checks human override before firing!
#[allow(dead_code)]
pub fn safe_send_win_combo(takeover: &TakeoverState) -> Result<(), String> {
    if !takeover.ai_active.load(Ordering::SeqCst) {
        return Err("人类已接管控制权，已中止 AI 键鼠动作".into());
    }
    takeover.mark_ai_injected();

    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VK_LWIN, VK_TAB,
        };
        unsafe {
            let mk = |vk: u16, flags: u32| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 },
                },
            };
            let seq = [mk(VK_LWIN, 0), mk(VK_TAB, 0), mk(VK_TAB, KEYEVENTF_KEYUP), mk(VK_LWIN, KEYEVENTF_KEYUP)];
            SendInput(seq.len() as u32, seq.as_ptr(), std::mem::size_of::<INPUT>() as i32);
        }
    }
    Ok(())
}
