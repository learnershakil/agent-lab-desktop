import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import type {
  AgentProfile,
  AgentStorageStats,
  AppSettings,
  Category,
  CreateAgentInput,
  CreateCategoryInput,
  EngineDiagnostics,
  HostBounds,
  OpenAgentSessionPayload,
  UpdateAgentInput,
  UpdateCategoryInput,
  UpdateSettingsInput,
  WorkspaceSessionsSnapshot,
} from '../../types';

export function formatBackendError(err: unknown): string {
  if (typeof err === 'string') return err;
  if (err && typeof err === 'object' && 'message' in err) {
    const msg = String((err as { message: unknown }).message);
    return msg
      .replace(/^Validation error:\s*/i, '')
      .replace(/^Category has assigned agents:\s*/i, '');
  }
  if (err instanceof Error) return err.message;
  return 'An unexpected error occurred';
}

export async function listAgents(): Promise<AgentProfile[]> {
  return invoke<AgentProfile[]>('list_agents');
}

export async function createAgent(input: CreateAgentInput): Promise<AgentProfile> {
  return invoke<AgentProfile>('create_agent', { input });
}

export async function updateAgent(input: UpdateAgentInput): Promise<AgentProfile> {
  return invoke<AgentProfile>('update_agent', { input });
}

export async function reorderAgents(orderedIds: string[]): Promise<AgentProfile[]> {
  return invoke<AgentProfile[]>('reorder_agents', { orderedIds });
}

export async function clearAgentBrowserData(agentId: string): Promise<void> {
  return invoke<void>('clear_agent_browser_data', { agentId });
}

export async function deleteAgent(agentId: string): Promise<void> {
  return invoke<void>('delete_agent', { agentId });
}

export async function listCategories(): Promise<Category[]> {
  return invoke<Category[]>('list_categories');
}

export async function createCategory(input: CreateCategoryInput): Promise<Category> {
  return invoke<Category>('create_category', { input });
}

export async function updateCategory(input: UpdateCategoryInput): Promise<Category> {
  return invoke<Category>('update_category', { input });
}

export async function deleteCategory(
  categoryId: string,
  reassignToCategoryId?: string | null,
): Promise<void> {
  return invoke<void>('delete_category', {
    categoryId,
    reassignToCategoryId: reassignToCategoryId ?? null,
  });
}

export async function getSettings(): Promise<AppSettings> {
  return invoke<AppSettings>('get_settings');
}

export async function updateSettings(input: UpdateSettingsInput): Promise<AppSettings> {
  return invoke<AppSettings>('update_settings', { input });
}

export async function clearAllBrowserData(): Promise<void> {
  return invoke<void>('clear_all_browser_data');
}

export async function getEngineDiagnostics(): Promise<EngineDiagnostics> {
  return invoke<EngineDiagnostics>('get_engine_diagnostics');
}

export async function openAgentBrowser(agentId: string): Promise<OpenAgentSessionPayload> {
  return invoke<OpenAgentSessionPayload>('open_agent_browser', { agentId });
}

export async function exitAgentBrowser(agentId: string): Promise<WorkspaceSessionsSnapshot> {
  return invoke<WorkspaceSessionsSnapshot>('exit_agent_browser', { agentId });
}

export async function setActiveAgentOverview(): Promise<WorkspaceSessionsSnapshot> {
  return invoke<WorkspaceSessionsSnapshot>('set_active_agent_overview');
}

export async function getWorkspaceSessions(): Promise<WorkspaceSessionsSnapshot> {
  return invoke<WorkspaceSessionsSnapshot>('get_workspace_sessions');
}

export async function getBrowserSessionInfo(agentId: string): Promise<OpenAgentSessionPayload> {
  return invoke<OpenAgentSessionPayload>('get_browser_session_info', { agentId });
}

export async function browserNavigateBack(agentId: string): Promise<void> {
  return invoke<void>('browser_navigate_back', { agentId });
}

export async function browserNavigateForward(agentId: string): Promise<void> {
  return invoke<void>('browser_navigate_forward', { agentId });
}

export async function browserReload(agentId: string): Promise<void> {
  return invoke<void>('browser_reload', { agentId });
}

export async function browserReloadActive(): Promise<void> {
  return invoke<void>('browser_reload_active');
}

export async function browserLoadDestination(agentId: string, url: string): Promise<void> {
  return invoke<void>('browser_load_destination', { agentId, url });
}

export async function browserSetHostBounds(bounds: HostBounds): Promise<void> {
  return invoke<void>('browser_set_host_bounds', { bounds });
}

export async function getAgentStorageStats(agentId: string): Promise<AgentStorageStats> {
  return invoke<AgentStorageStats>('get_agent_storage_stats', { agentId });
}

export async function pickImageFilePath(title = 'Select Image'): Promise<string | null> {
  const selected = await open({
    title,
    multiple: false,
    directory: false,
    filters: [
      {
        name: 'Images',
        extensions: ['png', 'jpg', 'jpeg', 'webp'],
      },
    ],
  });
  if (typeof selected === 'string' && selected.trim()) {
    return selected;
  }
  return null;
}
