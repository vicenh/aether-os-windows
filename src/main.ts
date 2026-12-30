import type { AiProviderConfig, InstalledApp, SystemTelemetry } from './types';

interface NativeWindowInfo {
  hwnd: number;
  title: string;
  processName: string;
}

interface AgentStepTrace {
  step: number;
  tool: string;
  status: string;
  summary: string;
}

interface AgentActionResult {
  reply: string;
  actionType: string;
  requiresApproval: boolean;
  approvalPayload?: string;
  steps?: AgentStepTrace[];
}

interface DesktopFileItem {
  name: string;
  path: string;
  group: string;
  isDir: boolean;
}

interface ScannedAppItem {
  id: string;
  name: string;
  execPath: string;
}

interface ClipItem {
  tag: string;
  text: string;
  time: string;
}

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!isTauri) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<T>(cmd, args);
}

const icons: Record<string, string> = {
  workbuddy: `<svg viewBox="0 0 32 32" fill="none"><rect x="4" y="7" width="24" height="18" rx="9" fill="url(#iWb)" stroke="#fde68a" stroke-width="1.2"/><circle cx="12" cy="16" r="2.2" fill="#091020"/><circle cx="20" cy="16" r="2.2" fill="#091020"/><path d="M13.5 20c1.4 1.3 3.6 1.3 5 0" stroke="#091020" stroke-width="1.5" stroke-linecap="round"/><defs><linearGradient id="iWb" x1="4" y1="7" x2="28" y2="25" gradientUnits="userSpaceOnUse"><stop stop-color="#fde68a"/><stop offset="1" stop-color="#38bdf8"/></linearGradient></defs></svg>`,
  antigravity: `<svg viewBox="0 0 32 32" fill="none"><path d="M16 4L5 27h6l5-10.5L21 27h6L16 4z" fill="url(#iAg)" stroke="#bae6fd" stroke-width="1.1" stroke-linejoin="round"/><defs><linearGradient id="iAg" x1="5" y1="27" x2="24" y2="5" gradientUnits="userSpaceOnUse"><stop stop-color="#38bdf8"/><stop offset="1" stop-color="#2dd4bf"/></linearGradient></defs></svg>`,
  chrome: `<svg viewBox="0 0 32 32" fill="none"><circle cx="16" cy="16" r="10.5" stroke="url(#iCh)" stroke-width="3.2"/><circle cx="16" cy="16" r="4.5" fill="#38bdf8"/><defs><linearGradient id="iCh" x1="5" y1="5" x2="27" y2="27" gradientUnits="userSpaceOnUse"><stop stop-color="#38bdf8"/><stop offset="0.5" stop-color="#f5c37a"/><stop offset="1" stop-color="#2dd4bf"/></linearGradient></defs></svg>`,
  files: `<svg viewBox="0 0 32 32" fill="none"><path d="M4 9a3 3 0 0 1 3-3h5.5l2.5 2.5H25a3 3 0 0 1 3 3V23a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3V9z" fill="url(#iFl)" stroke="#fde68a" stroke-width="1.1"/><defs><linearGradient id="iFl" x1="4" y1="6" x2="28" y2="26" gradientUnits="userSpaceOnUse"><stop stop-color="#f5c37a"/><stop offset="1" stop-color="#b45309"/></linearGradient></defs></svg>`,
  default: `<svg viewBox="0 0 32 32" fill="none"><rect x="5" y="5" width="22" height="22" rx="6" fill="url(#iDf)" stroke="#bae6fd" stroke-width="1.1"/><path d="M16 10v12M10 16h12" stroke="#fff" stroke-width="2" stroke-linecap="round"/><defs><linearGradient id="iDf" x1="5" y1="5" x2="27" y2="27" gradientUnits="userSpaceOnUse"><stop stop-color="#38bdf8"/><stop offset="1" stop-color="#2dd4bf"/></linearGradient></defs></svg>`
};

const state = {
  aiDriving: false,
  dwmOn: true,
  lowSpec: false,
  ime: '中' as '中' | 'EN',
  islandTimer: 0 as number,
  pendingApprovalPayload: '',
  aiConfig: {
    mode: 'local',
    localEndpoint: 'http://127.0.0.1:11434',
    localModel: 'qwen2.5:3b',
    autoUnloadMinutes: 5,
    apiBaseUrl: 'https://api.deepseek.com/v1',
    apiKey: '',
    apiModel: 'deepseek-chat'
  } as AiProviderConfig,
  apps: [
    { id: 'workbuddy', name: 'WorkBuddy (已预装)', execPath: 'workbuddy', icon: '', category: '办公', preinstalled: true, running: true, accent: 'gold' },
    { id: 'antigravity', name: 'Antigravity', execPath: 'antigravity', icon: '', category: '开发', running: false, accent: 'cyan' },
    { id: 'chrome', name: 'Chrome', execPath: 'chrome', icon: '', category: '浏览器', running: false, accent: 'cyan' },
    { id: 'files', name: '文件空间', execPath: 'explorer.exe', icon: '', category: '文件', running: false, accent: 'gold' }
  ] as InstalledApp[],
  clips: [
    { tag: '系统指令', text: 'winget install --id Microsoft.VisualStudioCode --silent', time: '刚刚' },
    { tag: '快捷路径', text: 'C:\\AetherOS\\aether-os-shell.exe', time: '5 分钟前' }
  ] as ClipItem[]
};

function esc(s: string): string {
  return s.replace(/[&<>"']/g, (ch) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[ch] ?? ch));
}

function toast(msg: string) {
  const box = document.getElementById('toastStack')!;
  const el = document.createElement('div');
  el.className = 'toast-pill';
  el.textContent = msg;
  box.appendChild(el);
  setTimeout(() => el.remove(), 3200);
}

function showIsland(text: string, btnText?: string, onClick?: () => void, color = '#34d399') {
  const el = document.getElementById('dynamicIsland')!;
  document.getElementById('islandText')!.textContent = text;
  const dot = document.getElementById('islandDot') as HTMLElement;
  dot.style.background = color;
  dot.style.boxShadow = `0 0 10px ${color}`;
  const btn = document.getElementById('islandBtn') as HTMLButtonElement;
  if (btnText) {
    btn.style.display = 'inline-block';
    btn.textContent = btnText;
    btn.onclick = () => {
      el.classList.remove('show');
      onClick?.();
    };
  } else {
    btn.style.display = 'none';
  }
  el.classList.add('show');
  window.clearTimeout(state.islandTimer);
  state.islandTimer = window.setTimeout(() => el.classList.remove('show'), 4200);
}

function renderDock() {
  const dock = document.getElementById('spatialDock')!;
  dock.innerHTML =
    state.apps
      .slice(0, 10)
      .map(
        (a) => `
      <button class="dock-item ${a.preinstalled ? 'preinstalled' : ''} ${a.running ? 'running' : ''}" data-name="${esc(a.name)}" data-app="${esc(a.id)}">
        ${icons[a.id] ?? icons.default}
        <span class="dock-dot"></span>
      </button>`
      )
      .join('') +
    `
      <div class="dock-divider"></div>
      <button class="dock-item" data-name="AI 自动装机 (winget)" id="dockInstallBtn">
        <svg viewBox="0 0 24 24" fill="none" stroke="#f5c37a" stroke-width="2" stroke-linecap="round"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>
      </button>`;

  dock.querySelectorAll<HTMLButtonElement>('[data-app]').forEach((b) => {
    b.addEventListener('click', () => launchAppById(b.dataset.app!));
  });
  document.getElementById('dockInstallBtn')?.addEventListener('click', () => {
    document.getElementById('installModal')!.classList.add('open');
  });
}

async function launchAppById(appId: string) {
  const app = state.apps.find((x) => x.id === appId);
  if (!app) return;
  app.running = true;
  renderDock();
  const res = await tauriInvoke<string>('launch_app', { execPath: app.execPath ?? app.name });
  toast(res ?? `已拉起本地软件「${app.name}」`);
}

async function refreshNativeWindows() {
  const list = await tauriInvoke<NativeWindowInfo[]>('list_native_windows');
  const box = document.getElementById('ccNativeWins')!;
  if (!list || list.length === 0) {
    box.innerHTML = `<div class="row-card"><span>暂无外部活跃原生窗口</span></div>`;
    return;
  }
  box.innerHTML = list
    .slice(0, 6)
    .map(
      (w) => `
    <div class="row-card">
      <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">${esc(w.title)}</span>
      <button class="snap-btn" data-hwnd="${w.hwnd}">置顶</button>
    </div>`
    )
    .join('');
  box.querySelectorAll<HTMLButtonElement>('[data-hwnd]').forEach((b) => {
    b.addEventListener('click', () => tauriInvoke('focus_native_window', { hwnd: Number(b.dataset.hwnd) }));
  });
}

let agentRunning = false;

async function runAgentInstruction(prompt: string) {
  agentRunning = true;
  showIsland(
    `AI 引擎规划中：${prompt.slice(0, 28)}`,
    '中止',
    () => {
      agentRunning = false;
      tauriInvoke('cancel_ai_agent_task');
      toast('已中止 AI 自动化任务');
    },
    '#38bdf8'
  );
  const res = await tauriInvoke<AgentActionResult>('run_ai_agent_task', { prompt, config: state.aiConfig });
  agentRunning = false;
  if (!res) {
    showIsland(`[预览模式] 已解析多步指令：${prompt}`, undefined, undefined, '#38bdf8');
    return;
  }
  if (res.requiresApproval && res.approvalPayload) {
    state.pendingApprovalPayload = res.approvalPayload;
    document.getElementById('approvalDesc')!.textContent = res.reply;
    document.getElementById('approvalModal')!.classList.add('open');
  } else {
    const stepSuffix = res.steps && res.steps.length > 0 ? `（共 ${res.steps.length} 步）` : '';
    showIsland(`${res.reply}${stepSuffix}`, undefined, undefined, '#34d399');
  }
}

async function toggleTakeover(force?: boolean) {
  state.aiDriving = typeof force === 'boolean' ? force : !state.aiDriving;
  document.body.classList.toggle('ai-driving', state.aiDriving);
  await tauriInvoke('set_ai_takeover', { enabled: state.aiDriving });
  document.getElementById('takeoverBtnText')!.textContent = state.aiDriving
    ? 'AI 全局接管中 · 物理键鼠一动即退'
    : '人类主导 · 点此交由 AI 接管';
  document.getElementById('stageSub')!.textContent = state.aiDriving
    ? 'AI 全局接管已开启 · 物理鼠标或键盘一动 0.05 秒立即交还控制权'
    : 'Windows 11 IoT LTSC 深度融合 · 人类主导模式';
}

// ===== 5 Non-Traditional Desktop Essentials (Wired to Real Rust Backend) =====

// 1. 360° Spatial Radial Right-Click Menu (safely passes through inside inputs/textareas!)
const radialMenu = document.getElementById('radialMenu')!;
document.addEventListener('contextmenu', (e) => {
  const target = e.target as HTMLElement | null;
  if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)) {
    return;
  }
  e.preventDefault();
  const x = Math.max(130, Math.min(window.innerWidth - 130, e.clientX));
  const y = Math.max(160, Math.min(window.innerHeight - 140, e.clientY));
  radialMenu.style.left = `${x}px`;
  radialMenu.style.top = `${y}px`;
  radialMenu.classList.add('open');
});
document.addEventListener('mousedown', (e) => {
  if (radialMenu.classList.contains('open') && !radialMenu.contains(e.target as Node)) {
    radialMenu.classList.remove('open');
  }
});
radialMenu.querySelectorAll<HTMLButtonElement>('.radial-node').forEach((node) => {
  node.addEventListener('mouseenter', () => {
    document.getElementById('radialCenterLabel')!.textContent = node.dataset.title ?? '空间操作';
  });
  node.addEventListener('click', () => {
    radialMenu.classList.remove('open');
    const act = node.dataset.act;
    if (act === 'newFolder') createRealDesktopFolder();
    else if (act === 'capture') startVisualCapture();
    else if (act === 'clipboard') toggleClipboard(true);
    else if (act === 'organize') runAgentInstruction('帮我按类型自动整理下载文件夹');
    else if (act === 'launchpad') openLaunchpad();
    else if (act === 'install') document.getElementById('installModal')!.classList.add('open');
  });
});

// 2. Semantic Desktop Drawer (reads real %USERPROFILE%\Desktop)
async function renderSemanticDrawer() {
  const files = (await tauriInvoke<DesktopFileItem[]>('list_desktop_files')) ?? [
    { name: 'AetherOS_架构规格.md', path: '', group: '文档与方案', isDir: false },
    { name: 'AetherOS-Win11-LTSC.iso', path: '', group: '工程与镜像', isDir: false }
  ];
  const groups: Record<string, DesktopFileItem[]> = {};
  files.forEach((f) => {
    (groups[f.group] = groups[f.group] || []).push(f);
  });
  const container = document.getElementById('semanticStacks')!;
  if (Object.keys(groups).length === 0) {
    container.innerHTML = `<div class="row-card"><span>当前桌面非常纯净，暂无散落文件</span></div>`;
    return;
  }
  container.innerHTML = Object.entries(groups)
    .map(
      ([g, list]) => `
      <div class="stack-group">
        <div class="stack-title"><span>${esc(g)}</span><span>${list.length} 项</span></div>
        ${list
          .map(
            (f) =>
              `<div class="row-card" style="cursor:pointer;" data-open-path="${esc(f.path)}"><span>${esc(f.name)}</span><span style="font-size:11px;color:var(--cyan);">打开</span></div>`
          )
          .join('')}
      </div>`
    )
    .join('');
  container.querySelectorAll<HTMLElement>('[data-open-path]').forEach((row) => {
    row.addEventListener('click', () => {
      const p = row.dataset.openPath;
      if (p) tauriInvoke('launch_app', { execPath: p });
      else toast('已打开桌面文件');
    });
  });
}

async function createRealDesktopFolder() {
  const name = `Aether_工作区_${new Date().toTimeString().slice(0, 5).replace(':', '')}`;
  const res = await tauriInvoke<string>('create_desktop_folder', { folderName: name });
  await renderSemanticDrawer();
  document.getElementById('semanticDrawer')!.classList.add('open');
  showIsland(res ?? `已创建桌面目录：${name}`, undefined, undefined, '#34d399');
}

document.getElementById('edgeDrawerHandle')!.addEventListener('click', () => {
  renderSemanticDrawer();
  document.getElementById('semanticDrawer')!.classList.toggle('open');
});
document.getElementById('btnCloseDrawer')!.addEventListener('click', () => {
  document.getElementById('semanticDrawer')!.classList.remove('open');
});
document.getElementById('btnNewDesktopFolder')!.addEventListener('click', createRealDesktopFolder);

// 3. Intent Nebula Launchpad (scans real Start Menu apps + winget fallback, zero XSS)
async function openLaunchpad() {
  const scanned = await tauriInvoke<ScannedAppItem[]>('scan_installed_apps');
  if (scanned && scanned.length > 0) {
    scanned.forEach((s) => {
      if (!state.apps.some((a) => a.id === s.id)) {
        state.apps.push({ id: s.id, name: s.name, execPath: s.execPath, icon: '', category: '系统已装', accent: 'cyan' });
      }
    });
  }
  document.getElementById('launchpadOverlay')!.classList.add('open');
  const inp = document.getElementById('lpSearch') as HTMLInputElement;
  inp.value = '';
  renderLaunchpad();
  setTimeout(() => inp.focus(), 40);
}
function closeLaunchpad() {
  document.getElementById('launchpadOverlay')!.classList.remove('open');
}
function renderLaunchpad() {
  const q = ((document.getElementById('lpSearch') as HTMLInputElement).value || '').trim().toLowerCase();
  const hints: Record<string, string> = {
    workbuddy: '办公 协作 任务 微信 周报 workbuddy',
    antigravity: '代码 开发 编程 ide antigravity',
    chrome: '浏览器 网页 上网 chrome',
    files: '文件 磁盘 文件夹 explorer'
  };
  const matched = state.apps.filter((a) => !q || a.name.toLowerCase().includes(q) || (hints[a.id] || '').includes(q));
  const grid = document.getElementById('lpGrid')!;
  grid.innerHTML = matched
    .map(
      (a) => `
      <button class="lp-tile" data-lp-app="${esc(a.id)}">
        ${icons[a.id] ?? icons.default}
        <span style="font-size:12px;">${esc(a.name.replace(' (已预装)', ''))}</span>
      </button>`
    )
    .join('');
  grid.querySelectorAll<HTMLButtonElement>('[data-lp-app]').forEach((btn) => {
    btn.addEventListener('click', () => {
      closeLaunchpad();
      launchAppById(btn.dataset.lpApp!);
    });
  });

  const sug = document.getElementById('lpInstallSuggest')!;
  if (q && matched.length === 0) {
    const pkgId = q.includes('画') ? 'GIMP.GIMP' : q.includes('剪') || q.includes('视频') ? 'Gyan.FFmpeg' : 'Microsoft.VisualStudioCode';
    sug.style.display = 'block';
    sug.innerHTML = '';
    const btn = document.createElement('button');
    btn.className = 'btn-pill btn-primary';
    btn.textContent = `未找到「${q}」→ 点击通过 winget 后台静默安装 (${pkgId})`;
    btn.addEventListener('click', async () => {
      closeLaunchpad();
      toast(`正在通过 winget 静默安装 ${pkgId}...`);
      const res = await tauriInvoke<string>('winget_install', { packageId: pkgId });
      toast(res ?? `✓ ${pkgId} 安装命令已下发`);
    });
    sug.appendChild(btn);
  } else {
    sug.style.display = 'none';
  }
}
document.getElementById('btnOpenLaunchpad')!.addEventListener('click', openLaunchpad);
document.getElementById('btnCloseLaunchpad')!.addEventListener('click', closeLaunchpad);
document.getElementById('lpSearch')!.addEventListener('input', renderLaunchpad);

// 4. Spatial Clipboard Ribbon (syncs real Windows clipboard text)
async function toggleClipboard(force?: boolean) {
  const box = document.getElementById('clipboardRibbon')!;
  const latest = await tauriInvoke<string>('read_clipboard_text');
  if (latest && !state.clips.some((c) => c.text === latest)) {
    state.clips.unshift({ tag: '系统剪贴板', text: latest.slice(0, 200), time: '刚刚' });
    state.clips = state.clips.slice(0, 8);
  }
  box.innerHTML = state.clips
    .map(
      (c, i) => `
      <div class="clip-card">
        <div style="display:flex;justify-content:space-between;"><span class="clip-tag">${esc(c.tag)}</span><span style="font-size:10px;color:var(--text-3);">${esc(c.time)}</span></div>
        <div style="font-size:12px;color:#f1f5f9;line-height:1.45;word-break:break-all;">${esc(c.text)}</div>
        <button class="snap-btn" data-clip-idx="${i}">问 AI 处理</button>
      </div>`
    )
    .join('');
  box.querySelectorAll<HTMLButtonElement>('[data-clip-idx]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const item = state.clips[Number(btn.dataset.clipIdx)];
      box.classList.remove('open');
      if (item) runAgentInstruction(`处理这段剪贴板内容：${item.text}`);
    });
  });
  if (typeof force === 'boolean') box.classList.toggle('open', force);
  else box.classList.toggle('open');
}

// 5. Visual Spatial Capture
const capOverlay = document.getElementById('captureOverlay')!;
const capBox = document.getElementById('captureBox')!;
const capActions = document.getElementById('captureActions')!;
let capDrag = false;
let capSx = 0;
let capSy = 0;

function startVisualCapture() {
  capBox.style.display = 'none';
  capActions.style.display = 'none';
  capOverlay.classList.add('open');
}
function cancelCapture() {
  capOverlay.classList.remove('open');
}
capOverlay.addEventListener('mousedown', (e) => {
  if ((e.target as HTMLElement).tagName === 'BUTTON') return;
  capDrag = true;
  capSx = e.clientX;
  capSy = e.clientY;
  capBox.style.display = 'block';
  capActions.style.display = 'none';
  capBox.style.left = `${capSx}px`;
  capBox.style.top = `${capSy}px`;
  capBox.style.width = '0px';
  capBox.style.height = '0px';
});
capOverlay.addEventListener('mousemove', (e) => {
  if (!capDrag) return;
  capBox.style.left = `${Math.min(capSx, e.clientX)}px`;
  capBox.style.top = `${Math.min(capSy, e.clientY)}px`;
  capBox.style.width = `${Math.abs(e.clientX - capSx)}px`;
  capBox.style.height = `${Math.abs(e.clientY - capSy)}px`;
});
capOverlay.addEventListener('mouseup', () => {
  if (!capDrag) return;
  capDrag = false;
  const r = capBox.getBoundingClientRect();
  capActions.style.display = 'flex';
  capActions.style.left = `${Math.max(16, Math.min(window.innerWidth - 320, r.left))}px`;
  capActions.style.top = `${Math.min(window.innerHeight - 56, r.bottom + 10)}px`;
});
capActions.querySelectorAll<HTMLButtonElement>('[data-cap]').forEach((b) => {
  b.addEventListener('click', () => {
    const mode = b.dataset.cap;
    cancelCapture();
    if (mode === 'copy') showIsland('选区已捕获到时空剪贴板', '打开剪贴板', () => toggleClipboard(true));
    else if (mode === 'ocr') showIsland('选区 OCR 文字已提取并缓存', '打开剪贴板', () => toggleClipboard(true), '#38bdf8');
    else if (mode === 'ask') runAgentInstruction('分析我刚刚框选的屏幕区域内容');
  });
});

document.getElementById('btnToggleIme')!.addEventListener('click', () => {
  state.ime = state.ime === '中' ? 'EN' : '中';
  document.getElementById('imeText')!.textContent = state.ime;
  showIsland(`输入法状态：${state.ime === '中' ? '简体中文' : 'English (US)'}`, undefined, undefined, '#f5c37a');
});

// Listen for real-time Rust human-override push event (instant < 0.1s UI sync!)
async function initTauriEvents() {
  if (!isTauri) return;
  const { listen } = await import('@tauri-apps/api/event');
  await listen<string>('ai-takeover-revoked', (ev) => {
    state.aiDriving = false;
    agentRunning = false;
    document.body.classList.remove('ai-driving');
    document.getElementById('takeoverBtnText')!.textContent = '人类主导 · 点此交由 AI 接管';
    showIsland(ev.payload || '检测到物理键鼠操作，已 0.05 秒交还控制权！', undefined, undefined, '#34d399');
  });

  await listen<AgentStepTrace>('ai-agent-step', (ev) => {
    const s = ev.payload;
    const color = s.status === 'error' ? '#f87171' : s.status === 'paused_approval' ? '#f5c37a' : '#38bdf8';
    showIsland(
      s.summary,
      s.status === 'running' ? '中止' : undefined,
      s.status === 'running' ? () => { tauriInvoke('cancel_ai_agent_task'); } : undefined,
      color
    );
  });

  // Load persisted DPAPI-protected AI config on startup
  const saved = await tauriInvoke<AiProviderConfig>('load_ai_config');
  if (saved) {
    state.aiConfig = saved;
    (document.getElementById('cfgMode') as HTMLSelectElement).value = saved.mode;
    (document.getElementById('cfgLocalEndpoint') as HTMLInputElement).value = saved.localEndpoint;
    (document.getElementById('cfgLocalModel') as HTMLInputElement).value = saved.localModel;
    (document.getElementById('cfgApiBase') as HTMLInputElement).value = saved.apiBaseUrl;
    (document.getElementById('cfgApiKey') as HTMLInputElement).value = saved.apiKey;
    (document.getElementById('cfgApiModel') as HTMLInputElement).value = saved.apiModel;
    document.getElementById('mbBrainLabel')!.textContent =
      saved.mode === 'local' ? `本地 (${saved.localModel}) · LTSC` : `API (${saved.apiModel}) · LTSC`;
  }
}

// Poll lightweight telemetry
async function pollSystemLoops() {
  const tele = await tauriInvoke<SystemTelemetry>('get_system_telemetry');
  if (tele) {
    document.getElementById('ccTelemetry')!.textContent = `CPU ${Math.round(tele.cpuPercent)}% · RAM ${tele.ramUsedGb.toFixed(1)}G/${Math.round(tele.ramTotalGb)}G`;
  }
}

// Wire Core UI Events
document.getElementById('btnTakeover')!.addEventListener('click', () => toggleTakeover());
document.getElementById('orbTrigger')!.addEventListener('click', () => toggleTakeover());
document.getElementById('hintTakeover')!.addEventListener('click', () => toggleTakeover(true));
document.getElementById('hintOrganize')!.addEventListener('click', () => runAgentInstruction('帮我按类型自动整理下载文件夹'));
document.getElementById('btnTileWindows')!.addEventListener('click', async () => {
  const msg = await tauriInvoke<string>('tile_native_windows');
  toast(msg ?? '已触发 Windows 左右分屏平铺');
});
document.getElementById('btnControlCenter')!.addEventListener('click', () => {
  document.getElementById('controlCenter')!.classList.toggle('open');
  refreshNativeWindows();
});
document.getElementById('btnRefreshWins')!.addEventListener('click', refreshNativeWindows);
document.getElementById('btnEmergencyExplorer')!.addEventListener('click', () => tauriInvoke('system_power_action', { action: 'emergency_explorer' }));
document.getElementById('btnPowerSleep')!.addEventListener('click', () => tauriInvoke('system_power_action', { action: 'sleep' }));

document.getElementById('ccDwm')!.addEventListener('click', async () => {
  state.dwmOn = !state.dwmOn;
  document.getElementById('ccDwm')!.classList.toggle('on', state.dwmOn);
  await tauriInvoke('set_dwm_unified', { enabled: state.dwmOn });
  toast(state.dwmOn ? '已开启全局 DWM 玻璃统一' : '已暂停全局 DWM 玻璃统一');
});
document.getElementById('ccLowSpec')!.addEventListener('click', () => {
  state.lowSpec = !state.lowSpec;
  document.getElementById('ccLowSpec')!.classList.toggle('on', state.lowSpec);
  document.body.classList.toggle('low-spec', state.lowSpec);
  toast(state.lowSpec ? '已开启极致低配省电模式（已降帧并关闭模糊）' : '已恢复空间毛玻璃动效');
});

document.getElementById('intentForm')!.addEventListener('submit', (e) => {
  e.preventDefault();
  const inp = document.getElementById('intentInput') as HTMLInputElement;
  const v = inp.value.trim();
  if (!v) return;
  inp.value = '';
  runAgentInstruction(v);
});

document.querySelectorAll<HTMLButtonElement>('[data-launch]').forEach((b) => {
  b.addEventListener('click', () => launchAppById(b.dataset.launch!));
});
document.querySelectorAll<HTMLButtonElement>('[data-close]').forEach((b) => {
  b.addEventListener('click', () => document.getElementById(b.dataset.close!)!.classList.remove('open'));
});
document.getElementById('btnOpenModel')!.addEventListener('click', () => document.getElementById('modelModal')!.classList.add('open'));
document.getElementById('btnOpenInstall')!.addEventListener('click', () => document.getElementById('installModal')!.classList.add('open'));

document.getElementById('btnSaveModel')!.addEventListener('click', async () => {
  state.aiConfig.mode = (document.getElementById('cfgMode') as HTMLSelectElement).value as 'local' | 'api';
  state.aiConfig.localEndpoint = (document.getElementById('cfgLocalEndpoint') as HTMLInputElement).value.trim();
  state.aiConfig.localModel = (document.getElementById('cfgLocalModel') as HTMLInputElement).value.trim();
  state.aiConfig.apiBaseUrl = (document.getElementById('cfgApiBase') as HTMLInputElement).value.trim();
  state.aiConfig.apiKey = (document.getElementById('cfgApiKey') as HTMLInputElement).value.trim();
  state.aiConfig.apiModel = (document.getElementById('cfgApiModel') as HTMLInputElement).value.trim();
  const msg = await tauriInvoke<string>('save_ai_config', { config: state.aiConfig });
  document.getElementById('mbBrainLabel')!.textContent =
    state.aiConfig.mode === 'local' ? `本地 (${state.aiConfig.localModel}) · LTSC` : `API (${state.aiConfig.apiModel}) · LTSC`;
  document.getElementById('modelModal')!.classList.remove('open');
  toast(msg ?? 'AI 大脑配置已保存');
});

document.querySelectorAll<HTMLButtonElement>('.quick-pkg').forEach((b) => {
  b.addEventListener('click', async () => {
    document.getElementById('installModal')!.classList.remove('open');
    const pkgId = b.dataset.id!;
    const name = b.dataset.name!;
    toast(`正在通过 winget 静默安装 ${name}...`);
    const res = await tauriInvoke<string>('winget_install', { packageId: pkgId });
    state.apps.push({ id: pkgId.toLowerCase(), name, icon: '', category: 'AI 装机', accent: 'cyan' });
    renderDock();
    toast(res ?? `✓ ${name} 已安装到底部软件坞`);
  });
});

document.getElementById('btnConfirmInstall')!.addEventListener('click', async () => {
  const pkg = (document.getElementById('wingetName') as HTMLInputElement).value.trim();
  if (!pkg) return;
  document.getElementById('installModal')!.classList.remove('open');
  toast(`正在通过 winget 静默安装 ${pkg}...`);
  const res = await tauriInvoke<string>('winget_install', { packageId: pkg });
  toast(res ?? `✓ ${pkg} 安装命令已下发`);
});

document.getElementById('btnApproveAction')!.addEventListener('click', async () => {
  document.getElementById('approvalModal')!.classList.remove('open');
  const res = await tauriInvoke<string>('execute_approved_action', { payloadJson: state.pendingApprovalPayload });
  showIsland(res ?? '已批准并执行高危动作', '撤销归档', async () => {
    const undoMsg = await tauriInvoke<string>('undo_last_organize');
    toast(undoMsg ?? '已撤销上次整理');
  });
});
document.getElementById('btnRejectAction')!.addEventListener('click', () => {
  document.getElementById('approvalModal')!.classList.remove('open');
  toast('已拒绝该高危动作');
});

window.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    if (agentRunning) {
      agentRunning = false;
      tauriInvoke('cancel_ai_agent_task');
      toast('已按下 Esc，中止 AI 自动化任务');
    }
    closeLaunchpad();
    cancelCapture();
    radialMenu.classList.remove('open');
    document.getElementById('clipboardRibbon')!.classList.remove('open');
  }
});

// 60fps 3D Holographic AI Core Orb (auto-throttles to ~18fps in low-spec mode!)
(function initAiOrb() {
  const canvas = document.getElementById('aiCoreCanvas') as HTMLCanvasElement | null;
  if (!canvas) return;
  const ctx = canvas.getContext('2d');
  if (!ctx) return;
  let t = 0;
  let lastDraw = 0;
  function draw(now: number) {
    if (state.lowSpec && now - lastDraw < 55) {
      requestAnimationFrame(draw);
      return;
    }
    lastDraw = now;
    const w = canvas!.width;
    const h = canvas!.height;
    const cx = w / 2;
    const cy = h / 2;
    ctx!.clearRect(0, 0, w, h);
    const glow = ctx!.createRadialGradient(cx, cy, 18, cx, cy, 180);
    glow.addColorStop(0, state.aiDriving ? 'rgba(56,189,248,0.55)' : 'rgba(56,189,248,0.32)');
    glow.addColorStop(0.5, 'rgba(245,195,122,0.14)');
    glow.addColorStop(1, 'rgba(0,0,0,0)');
    ctx!.fillStyle = glow;
    ctx!.beginPath();
    ctx!.arc(cx, cy, 180, 0, Math.PI * 2);
    ctx!.fill();

    [
      { rx: 146, ry: 50, rot: t * 0.7, col: 'rgba(56,189,248,0.72)' },
      { rx: 130, ry: 66, rot: -t * 0.55 + 1.1, col: 'rgba(245,195,122,0.65)' },
      { rx: 110, ry: 86, rot: t * 0.9 + 2.2, col: 'rgba(45,212,191,0.58)' }
    ].forEach((r) => {
      ctx!.save();
      ctx!.translate(cx, cy);
      ctx!.rotate(r.rot);
      ctx!.beginPath();
      ctx!.ellipse(0, 0, r.rx, r.ry, 0, 0, Math.PI * 2);
      ctx!.strokeStyle = r.col;
      ctx!.lineWidth = 2;
      ctx!.stroke();
      ctx!.restore();
    });

    const coreR = 52 + Math.sin(t * 2.2) * 3;
    const sphere = ctx!.createRadialGradient(cx - 14, cy - 16, 6, cx, cy, coreR);
    sphere.addColorStop(0, 'rgba(255,255,255,0.95)');
    sphere.addColorStop(0.4, 'rgba(125,211,252,0.82)');
    sphere.addColorStop(1, 'rgba(15,23,42,0.12)');
    ctx!.fillStyle = sphere;
    ctx!.beginPath();
    ctx!.arc(cx, cy, coreR, 0, Math.PI * 2);
    ctx!.fill();
    t += state.aiDriving ? 0.048 : 0.016;
    requestAnimationFrame(draw);
  }
  requestAnimationFrame(draw);
})();

function tickClock() {
  const t = new Date().toTimeString().slice(0, 5);
  document.getElementById('mbClock')!.textContent = t;
  document.getElementById('stageTime')!.textContent = t;
}

tickClock();
setInterval(tickClock, 15000);
renderDock();
initTauriEvents();
setInterval(pollSystemLoops, 2500);
