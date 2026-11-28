export interface Category {
  id: string;
  name: string;
  homepageUrl: string;
  normalizedHost: string;
  allowedDomains: string[];
  icon: string | null;
  color: string | null;
  isPreset: boolean;
  agentCount: number;
  createdAt: number;
  updatedAt: number;
}

export interface AgentProfile {
  id: string;
  name: string;
  shortDescription: string | null;
  avatarPath: string | null;
  avatarUrl: string | null;
  categoryId: string;
  storageKey: string;
  sortOrder: number;
  createdAt: number;
  updatedAt: number;
  lastOpenedAt: number | null;
}

export interface AppSettings {
  strictSandbox: boolean;
  appIconPath: string | null;
  appIconUrl: string | null;
}

export interface EngineDiagnostics {
  engineName: string;
  engineVersion: string;
  isolationMechanism: string;
  isolationSupported: boolean;
  mediaPlaybackEnabled: boolean;
  mediaStatusNote: string | null;
  profilesRootDir: string;
  databasePath: string;
  openAgentCount: number;
}

export interface BrowserSessionInfo {
  agentId: string;
  agentName: string;
  agentAvatarUrl: string | null;
  categoryId: string;
  categoryName: string;
  categoryColor: string | null;
  categoryHomepageUrl: string;
  categoryHost: string;
  storageKey: string;
  profileDir: string;
  strictSandbox: boolean;
  allowedHosts: string[];
  engineVerified: boolean;
  pendingDestinationUrl: string | null;
}

export interface BrowserNavStateEvent {
  agentId: string;
  url: string;
  title: string;
  canGoBack: boolean;
  canGoForward: boolean;
  loading: boolean;
}

export interface BrowserProgressEvent {
  agentId: string;
  progress: number;
}

export interface BrowserErrorEvent {
  agentId: string;
  code: number;
  description: string;
  failingUrl: string;
}

export interface BrowserBlockedUrlEvent {
  agentId: string;
  url: string;
  host: string;
  reason: string;
}

export interface BrowserDownloadEvent {
  agentId: string;
  fileName: string;
  path: string | null;
  status: 'started' | 'completed' | 'failed';
}

export interface OpenAgentSessionPayload {
  sessionInfo: BrowserSessionInfo;
  navState: BrowserNavStateEvent;
  lastError: BrowserErrorEvent | null;
  activeAgentId: string | null;
  openAgentIds: string[];
}

export interface WorkspaceSessionsSnapshot {
  openAgentIds: string[];
  activeAgentId: string | null;
}

export interface HostBounds {
  x: number;
  y: number;
  width: number;
  height: number;
  visible: boolean;
}

export interface AgentStorageStats {
  storageKey: string;
  profileDir: string;
  diskSizeBytes: number;
  fileCount: number;
}

export interface CreateCategoryInput {
  name: string;
  homepageUrl: string;
  allowedDomains: string[];
  icon?: string | null;
  color?: string | null;
}

export interface UpdateCategoryInput {
  id: string;
  name?: string;
  homepageUrl?: string;
  allowedDomains?: string[];
  icon?: string | null;
  color?: string | null;
}

export interface CreateAgentInput {
  name: string;
  shortDescription?: string | null;
  avatarSourcePath?: string | null;
  categoryId: string;
}

export interface UpdateAgentInput {
  id: string;
  name?: string;
  shortDescription?: string | null;
  avatarSourcePath?: string | null;
  categoryId?: string;
}

export interface UpdateSettingsInput {
  strictSandbox?: boolean;
  appIconSourcePath?: string | null;
}
