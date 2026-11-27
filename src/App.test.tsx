import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from './App';
import type { AgentProfile, AppSettings, Category } from './types';

const mockedInvoke = vi.mocked(invoke);

const baseCategories: Category[] = [
  {
    id: 'cat-gemini',
    name: 'Gemini',
    homepageUrl: 'https://gemini.google.com',
    normalizedHost: 'gemini.google.com',
    allowedDomains: ['accounts.google.com'],
    icon: 'sparkles',
    color: '#3B82F6',
    isPreset: true,
    agentCount: 1,
    createdAt: 1000,
    updatedAt: 1000,
  },
  {
    id: 'cat-chatgpt',
    name: 'ChatGPT',
    homepageUrl: 'https://chatgpt.com',
    normalizedHost: 'chatgpt.com',
    allowedDomains: ['auth.openai.com'],
    icon: 'bot',
    color: '#10B981',
    isPreset: true,
    agentCount: 1,
    createdAt: 1000,
    updatedAt: 1000,
  },
];

const baseAgents: AgentProfile[] = [
  {
    id: 'agent-1',
    name: 'Pegu',
    shortDescription: 'Primary research',
    avatarPath: null,
    avatarUrl: null,
    categoryId: 'cat-gemini',
    storageKey: 'agent_profile_agent_1',
    sortOrder: 0,
    createdAt: 1000,
    updatedAt: 1000,
    lastOpenedAt: 1000,
  },
  {
    id: 'agent-2',
    name: 'Work',
    shortDescription: 'Coding tasks',
    avatarPath: null,
    avatarUrl: null,
    categoryId: 'cat-chatgpt',
    storageKey: 'agent_profile_agent_2',
    sortOrder: 1,
    createdAt: 1001,
    updatedAt: 1001,
    lastOpenedAt: 1001,
  },
];

const baseSettings: AppSettings = {
  strictSandbox: true,
  appIconPath: null,
  appIconUrl: null,
};

function setupMockBackend(overrides?: {
  agents?: AgentProfile[];
  categories?: Category[];
  settings?: AppSettings;
}) {
  let agentsState = [...(overrides?.agents ?? baseAgents)];
  let categoriesState = [...(overrides?.categories ?? baseCategories)];
  let settingsState = { ...(overrides?.settings ?? baseSettings) };

  mockedInvoke.mockImplementation(async (cmd: string, args?: unknown) => {
    const payload = (args ?? {}) as Record<string, unknown>;
    switch (cmd) {
      case 'list_agents':
        return agentsState;
      case 'list_categories':
        return categoriesState;
      case 'get_settings':
        return settingsState;
      case 'list_open_agent_ids':
        return [];
      case 'get_engine_diagnostics':
        return {
          engineName: 'Tauri 2 / Wry (WebKitGTK)',
          engineVersion: 'WebKitGTK 2.54.3',
          isolationMechanism: 'Per-agent WebKitWebsiteDataManager',
          isolationSupported: true,
          profilesRootDir: '/tmp/profiles',
          databasePath: '/tmp/agents_lab.db',
          openAgentCount: 0,
        };
      case 'create_category': {
        const input = payload.input as { name: string; homepageUrl: string; allowedDomains: string[]; color?: string };
        const created: Category = {
          id: `cat-${categoriesState.length + 1}`,
          name: input.name,
          homepageUrl: input.homepageUrl.startsWith('http') ? input.homepageUrl : `https://${input.homepageUrl}`,
          normalizedHost: input.homepageUrl.replace(/^https?:\/\//, ''),
          allowedDomains: input.allowedDomains ?? [],
          icon: null,
          color: input.color ?? '#F97316',
          isPreset: false,
          agentCount: 0,
          createdAt: Date.now(),
          updatedAt: Date.now(),
        };
        categoriesState = [...categoriesState, created];
        return created;
      }
      case 'create_agent': {
        const input = payload.input as { name: string; shortDescription?: string; categoryId: string };
        const created: AgentProfile = {
          id: `agent-${agentsState.length + 1}`,
          name: input.name,
          shortDescription: input.shortDescription ?? null,
          avatarPath: null,
          avatarUrl: null,
          categoryId: input.categoryId,
          storageKey: `agent_profile_${agentsState.length + 1}`,
          sortOrder: agentsState.length,
          createdAt: Date.now(),
          updatedAt: Date.now(),
          lastOpenedAt: Date.now(),
        };
        agentsState = [...agentsState, created];
        return created;
      }
      case 'update_agent': {
        const input = payload.input as { id: string; name?: string; shortDescription?: string; categoryId?: string };
        agentsState = agentsState.map((a) =>
          a.id === input.id
            ? {
                ...a,
                name: input.name ?? a.name,
                shortDescription: input.shortDescription ?? a.shortDescription,
                categoryId: input.categoryId ?? a.categoryId,
              }
            : a,
        );
        return agentsState.find((a) => a.id === input.id);
      }
      case 'clear_agent_browser_data':
      case 'open_agent_browser':
        return null;
      case 'delete_agent': {
        const id = payload.agentId as string;
        agentsState = agentsState.filter((a) => a.id !== id);
        return null;
      }
      case 'delete_category': {
        const catId = payload.categoryId as string;
        const reassignTo = payload.reassignToCategoryId as string | null;
        if (reassignTo) {
          agentsState = agentsState.map((a) =>
            a.categoryId === catId ? { ...a, categoryId: reassignTo } : a,
          );
        }
        categoriesState = categoriesState.filter((c) => c.id !== catId);
        return null;
      }
      case 'get_browser_session_info':
        return {
          agentId: 'agent-1',
          agentName: 'Pegu',
          agentAvatarUrl: null,
          categoryId: 'cat-gemini',
          categoryName: 'Gemini',
          categoryColor: '#3B82F6',
          categoryHomepageUrl: 'https://gemini.google.com',
          categoryHost: 'gemini.google.com',
          storageKey: 'agent_profile_agent_1',
          profileDir: '/tmp/profiles/agent_profile_agent_1',
          strictSandbox: true,
          allowedHosts: ['gemini.google.com', 'accounts.google.com'],
          engineVerified: true,
          pendingDestinationUrl: null,
        };
      case 'get_agent_storage_stats':
        return {
          storageKey: 'agent_profile_agent_1',
          profileDir: '/tmp/profiles/agent_profile_agent_1',
          diskSizeBytes: 4096,
          fileCount: 3,
        };
      case 'browser_set_chrome_height':
      case 'browser_reload':
        return null;
      case 'update_settings': {
        const input = payload.input as { strictSandbox?: boolean };
        settingsState = {
          ...settingsState,
          strictSandbox: input.strictSandbox ?? settingsState.strictSandbox,
        };
        return settingsState;
      }
      default:
        return null;
    }
  });
}

describe('Agents Lab Desktop Dashboard', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    window.history.replaceState({}, '', '/');
  });

  it('renders loading then empty state when zero agents exist', async () => {
    setupMockBackend({ agents: [] });
    render(<App />);
    expect(screen.getByText(/Initializing isolated agent workspace/i)).toBeInTheDocument();

    await waitFor(() => {
      expect(screen.getByText('No Agents Yet')).toBeInTheDocument();
    });
    expect(screen.getByRole('button', { name: /Create First Agent/i })).toBeInTheDocument();
  });

  it('renders error state with retry button when backend fails', async () => {
    mockedInvoke.mockRejectedValueOnce(new Error('SQLite locked'));
    render(<App />);

    await waitFor(() => {
      expect(screen.getByText(/SQLite locked/i)).toBeInTheDocument();
    });

    setupMockBackend();
    fireEvent.click(screen.getByRole('button', { name: 'Retry' }));

    await waitFor(() => {
      expect(screen.getByText('Pegu')).toBeInTheDocument();
    });
  });

  it('filters agents by category and supports empty-category state', async () => {
    setupMockBackend({
      categories: [
        ...baseCategories,
        {
          id: 'cat-muse',
          name: 'Muse',
          homepageUrl: 'https://muse.ai',
          normalizedHost: 'muse.ai',
          allowedDomains: [],
          icon: 'cpu',
          color: '#F97316',
          isPreset: true,
          agentCount: 0,
          createdAt: 1000,
          updatedAt: 1000,
        },
      ],
    });

    render(<App />);
    await waitFor(() => expect(screen.getByText('Pegu')).toBeInTheDocument());
    expect(screen.getByText('Work')).toBeInTheDocument();

    fireEvent.click(screen.getByTestId('category-nav-cat-gemini'));
    expect(screen.getByText('Pegu')).toBeInTheDocument();
    expect(screen.queryByText('Work')).not.toBeInTheDocument();

    fireEvent.click(screen.getByTestId('category-nav-cat-muse'));
    expect(screen.getByText('No Agents in Muse')).toBeInTheDocument();
  });

  it('creates an inline category inside Create Agent dialog and opens new agent', async () => {
    setupMockBackend();
    render(<App />);
    await waitFor(() => expect(screen.getByText('Pegu')).toBeInTheDocument());

    fireEvent.click(screen.getByRole('button', { name: 'Create Agent' }));
    const dialog = screen.getByRole('dialog', { name: 'Create Agent' });

    // Create category inline without closing dialog
    fireEvent.click(within(dialog).getByRole('button', { name: /\+ Create Category/i }));
    fireEvent.change(within(dialog).getByPlaceholderText(/Category name/i), {
      target: { value: 'Claude' },
    });
    fireEvent.change(within(dialog).getByPlaceholderText(/Website URL/i), {
      target: { value: 'https://claude.ai' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Save Category' }));

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith(
        'create_category',
        expect.objectContaining({
          input: expect.objectContaining({ name: 'Claude', homepageUrl: 'https://claude.ai' }),
        }),
      );
    });

    fireEvent.change(within(dialog).getByLabelText('Agent Name'), {
      target: { value: 'Claude Pro' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Create & Open' }));

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith(
        'create_agent',
        expect.objectContaining({
          input: expect.objectContaining({ name: 'Claude Pro', categoryId: 'cat-3' }),
        }),
      );
      expect(mockedInvoke).toHaveBeenCalledWith('open_agent_browser', { agentId: 'agent-3' });
    });
  });

  it('distinguishes short click, cancelled hold, 3s long press, and right-click management', async () => {
    vi.useFakeTimers();
    try {
      setupMockBackend();
      render(<App />);
      await act(async () => {
        await Promise.resolve();
      });

      const peguBtn = screen.getByRole('button', { name: /Open Pegu\./i });

      // 1. Short click opens agent
      fireEvent.pointerDown(peguBtn, { button: 0, clientX: 10, clientY: 10 });
      act(() => {
        vi.advanceTimersByTime(150);
      });
      fireEvent.pointerUp(peguBtn, { button: 0, clientX: 10, clientY: 10 });
      await act(async () => {
        await Promise.resolve();
      });
      expect(mockedInvoke).toHaveBeenCalledWith('open_agent_browser', { agentId: 'agent-1' });

      mockedInvoke.mockClear();

      // 2. Cancelled 1.5s hold triggers neither open nor manage
      fireEvent.pointerDown(peguBtn, { button: 0, clientX: 10, clientY: 10 });
      act(() => {
        vi.advanceTimersByTime(1500);
      });
      fireEvent.pointerUp(peguBtn, { button: 0, clientX: 10, clientY: 10 });
      expect(mockedInvoke).not.toHaveBeenCalled();
      expect(screen.queryByRole('dialog', { name: 'Manage Pegu' })).not.toBeInTheDocument();

      // 3. Full 3s long press opens management menu; pointerUp afterwards must NOT open browser
      fireEvent.pointerDown(peguBtn, { button: 0, clientX: 10, clientY: 10 });
      act(() => {
        vi.advanceTimersByTime(3000);
      });
      expect(screen.getByRole('dialog', { name: 'Manage Pegu' })).toBeInTheDocument();

      fireEvent.pointerUp(peguBtn, { button: 0, clientX: 10, clientY: 10 });
      expect(mockedInvoke).not.toHaveBeenCalledWith('open_agent_browser', expect.anything());

      // Close modal, then test right-click context menu opens immediately
      fireEvent.click(screen.getByRole('button', { name: 'Close' }));
      expect(screen.queryByRole('dialog', { name: 'Manage Pegu' })).not.toBeInTheDocument();

      fireEvent.contextMenu(screen.getByTestId('agent-card-agent-1'));
      expect(screen.getByRole('dialog', { name: 'Manage Pegu' })).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it('supports editing agent, clearing browser data, and deleting agent with confirmation', async () => {
    setupMockBackend();
    render(<App />);
    await waitFor(() => expect(screen.getByText('Pegu')).toBeInTheDocument());

    // Open management via right-click -> Edit Agent
    fireEvent.contextMenu(screen.getByTestId('agent-card-agent-1'));
    const dialog = screen.getByRole('dialog', { name: 'Manage Pegu' });
    fireEvent.click(within(dialog).getByText('Edit Agent'));
    fireEvent.change(within(dialog).getByLabelText('Agent Name'), {
      target: { value: 'Pegu Prime' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Save Changes' }));

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith(
        'update_agent',
        expect.objectContaining({
          input: expect.objectContaining({ id: 'agent-1', name: 'Pegu Prime' }),
        }),
      );
      expect(screen.getByText('Pegu Prime')).toBeInTheDocument();
    });

    // Clear browser data confirmation
    fireEvent.contextMenu(screen.getByTestId('agent-card-agent-1'));
    const dialog2 = screen.getByRole('dialog', { name: 'Manage Pegu Prime' });
    fireEvent.click(within(dialog2).getByText('Clear Browser Data'));
    fireEvent.click(within(dialog2).getByRole('button', { name: 'Clear Browser Data' }));

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith('clear_agent_browser_data', {
        agentId: 'agent-1',
      });
    });

    // Delete agent confirmation
    fireEvent.contextMenu(screen.getByTestId('agent-card-agent-1'));
    const dialog3 = screen.getByRole('dialog', { name: 'Manage Pegu Prime' });
    fireEvent.click(within(dialog3).getByText('Delete Agent'));
    fireEvent.click(within(dialog3).getByRole('button', { name: 'Delete Agent' }));

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith('delete_agent', { agentId: 'agent-1' });
      expect(screen.queryByText('Pegu Prime')).not.toBeInTheDocument();
    });
  });

  it('requires reassignment when deleting a category that still has agents', async () => {
    setupMockBackend();
    render(<App />);
    await waitFor(() => expect(screen.getByText('Pegu')).toBeInTheDocument());

    fireEvent.click(screen.getByRole('button', { name: 'Categories' }));
    const catDialog = screen.getByRole('dialog', { name: 'Manage Categories' });

    fireEvent.click(within(catDialog).getByRole('button', { name: 'Delete Gemini' }));
    expect(within(catDialog).getByText(/Reassign Agents To/i)).toBeInTheDocument();
    fireEvent.click(within(catDialog).getByRole('button', { name: /Reassign & Delete Gemini/i }));

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith('delete_category', {
        categoryId: 'cat-gemini',
        reassignToCategoryId: 'cat-chatgpt',
      });
    });
  });

  it('toggles strict sandbox and clears all sessions in Settings modal', async () => {
    setupMockBackend();
    render(<App />);
    await waitFor(() => expect(screen.getByText('Pegu')).toBeInTheDocument());

    fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
    const settingsDialog = screen.getByRole('dialog', { name: 'Application Settings' });

    const sandboxToggle = within(settingsDialog).getByLabelText('Strict Agent Sandbox');
    expect(sandboxToggle).toBeChecked();
    fireEvent.click(sandboxToggle);

    fireEvent.click(within(settingsDialog).getByRole('button', { name: 'Clear All Data' }));
    fireEvent.click(within(settingsDialog).getByRole('button', { name: 'Confirm Clear All' }));

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith('clear_all_browser_data');
      expect(within(settingsDialog).getByText(/All agent browser sessions were cleared/i)).toBeInTheDocument();
    });

    fireEvent.click(within(settingsDialog).getByRole('button', { name: 'Save Settings' }));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith('update_settings', {
        input: { strictSandbox: false, appIconSourcePath: undefined },
      });
    });
  });

  it('renders BrowserChrome mode with session info drawer and reload button', async () => {
    setupMockBackend();
    window.history.replaceState({}, '', '/?view=browser-chrome&agentId=agent-1');
    render(<App />);

    await waitFor(() => expect(screen.getByText('Pegu')).toBeInTheDocument());
    expect(screen.getByText('Gemini')).toBeInTheDocument();
    expect(screen.getByText('gemini.google.com')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Session Info' }));
    await waitFor(() => {
      expect(screen.getByText('agent_profile_agent_1')).toBeInTheDocument();
      expect(screen.getByText(/Verified WebKitGTK Partition/i)).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Reload' }));
    expect(mockedInvoke).toHaveBeenCalledWith('browser_reload', { agentId: 'agent-1' });
  });
});
