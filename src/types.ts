export type AiBrainMode = 'local' | 'api';
export type NavSection = 'home' | 'apps' | 'workspaces' | 'files' | 'automation' | 'models' | 'settings';

export interface InstalledApp {
  id: string;
  name: string;
  wingetId?: string;
  execPath?: string;
  icon: string;
  category: string;
  preinstalled?: boolean;
  running?: boolean;
  accent: string;
}

export interface SystemTelemetry {
  cpuPercent: number;
  ramUsedGb: number;
  ramTotalGb: number;
  gpuOrNpuPercent: number;
  lowSpecMode: boolean;
  uptimeText: string;
}

export interface AiProviderConfig {
  mode: AiBrainMode;
  localEndpoint: string;
  localModel: string;
  autoUnloadMinutes: number;
  apiBaseUrl: string;
  apiKey: string;
  apiModel: string;
}

export interface PendingApproval {
  id: string;
  source: string;
  title: string;
  detail: string;
  status: 'running' | 'pending' | 'approved' | 'undone';
}

export interface AuditEntry {
  id: string;
  time: string;
  actor: string;
  action: string;
  reversible: boolean;
  undone?: boolean;
}
