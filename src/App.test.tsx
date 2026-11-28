import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { invoke } from '@tauri-apps/api/core';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import App from './App';
import type {
  AgentProfile,
  AppSettings,
  Category,
  OpenAgentSessionPayload,
} from './types';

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
  let openIdsState: string[] = [];
  let activeIdState: string | null = null;

  const makePayload = (agentId: string): OpenAgentSessionPayload => {
    const agent = agentsState.find((a) => a.id === agentId) ?? agentsState[0];
    const cat = categoriesState.find((c) => c.id === agent.categoryId) ?? categoriesState[0];
    return {
      sessionInfo: {
        agentId: agent.id,
        agentName: agent.name,
        agentAvatarUrl: agent.avatarUrl,
        categoryId: cat.id,
        categoryName: cat.name,
        categoryColor: cat.color,
        categoryHomepageUrl: cat.homepageUrl,
        categoryHost: cat.normalizedHost,
        storageKey: agent.storageKey,
        profileDir: `/tmp/profiles/${agent.storageKey}`,
        strictSandbox: settingsState.strictSandbox,
        allowedHosts: [cat.normalizedHost, ...cat.allowedDomains],
        engineVerified: true,
        pendingDestinationUrl: null,
      },
      navState: {
        agentId: agent.id,
        url: cat.homepageUrl,
        title: cat.name,
        canGoBack: false,
        canGoForward: false,
        loading: false,
      },
      lastError: null,
      activeAgentId: activeIdState,
      openAgentIds: openIdsState,
    };
  };

  mockedInvoke.mockImplementation(async (cmd: string, args?: unknown) => {
    const payload = (args ?? {}) as Record<string, unknown>;
    switch (cmd) {
      case 'list_agents':
        return agentsState;
      case 'list_categories':
        return categoriesState;
      case 'get_settings':
        return settingsState;
      case 'get_workspace_sessions':
        return { openAgentIds: openIdsState, activeAgentId: activeIdState };
      case 'set_active_agent_overview':
        activeIdState = null;
        return { openAgentIds: openIdsState, activeAgentId: activeIdState };
      case 'get_engine_diagnostics':
        return {
          engineName: 'Tauri 2 / Wry (WebKitGTK)',
          engineVersion: 'WebKitGTK 2.54.3',
          isolationMechanism: 'Per-agent WebKitWebsiteDataManager',
          isolationSupported: true,
          mediaPlaybackEnabled: false,
          mediaStatusNote: "HTML5 media elements guarded (GStreamer 'autoaudiosink' missing)",
          profilesRootDir: '/tmp/profiles',
          databasePath: '/tmp/agents_lab.db',
          openAgentCount: openIdsState.length,
        };
      case 'create_category': {
        const input = payload.input as {
          name: string;
          homepageUrl: string;
          allowedDomains: string[];
          color?: string;
        };
        const created: Category = {
          id: `cat-${categoriesState.length + 1}`,
          name: input.name,
          homepageUrl: input.homepageUrl.startsWith('http')
            ? input.homepageUrl
            : `https://${input.homepageUrl}`,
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
        const input = payload.input as {
          name: string;
          shortDescription?: string;
          categoryId: string;
        };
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
        const input = payload.input as {
          id: string;
          name?: string;
          shortDescription?: string;
          categoryId?: string;
        };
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
      case 'open_agent_browser': {
        const id = payload.agentId as string;
        if (!openIdsState.includes(id)) {
          openIdsState = [...openIdsState, id];
        }
        activeIdState = id;
        return makePayload(id);
      }
      case 'exit_agent_browser': {
        const id = payload.agentId as string;
        openIdsState = openIdsState.filter((x) => x !== id);
        if (activeIdState === id) {
          activeIdState = openIdsState[0] ?? null;
        }
        return { openAgentIds: openIdsState, activeAgentId: activeIdState };
      }
      case 'get_browser_session_info': {
        return makePayload(payload.agentId as string);
      }
      case 'clear_agent_browser_data': {
        const id = payload.agentId as string;
        openIdsState = openIdsState.filter((x) => x !== id);
        if (activeIdState === id) activeIdState = openIdsState[0] ?? null;
        return null;
      }
      case 'clear_all_browser_data': {
        openIdsState = [];
        activeIdState = null;
        return null;
      }
      case 'delete_agent': {
        const id = payload.agentId as string;
        agentsState = agentsState.filter((a) => a.id !== id);
        openIdsState = openIdsState.filter((x) => x !== id);
        if (activeIdState === id) activeIdState = openIdsState[0] ?? null;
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
      case 'get_agent_storage_stats':
        return {
          storageKey: 'agent_profile_agent_1',
          profileDir: '/tmp/profiles/agent_profile_agent_1',
          diskSizeBytes: 4096,
          fileCount: 3,
        };
      case 'browser_set_host_bounds':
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

describe('Agents Lab Desktop Single-Window Workspace', () => {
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
      expect(screen.getByTestId('agent-card-agent-1')).toBeInTheDocument();
    });
  });

  it('renders clean header without Settings/Categories buttons and Discord-style expandable sidebar', async () => {
    setupMockBackend();
    render(<App />);
    await waitFor(() => expect(screen.getByTestId('agent-card-agent-1')).toBeInTheDocument());

    // Header has ONLY sidebar toggle, brand hold trigger, and Create Agent
    const header = screen.getByRole('banner');
    expect(within(header).getByRole('button', { name: 'Create Agent' })).toBeInTheDocument();
    expect(within(header).getByTestId('toggle-sidebar-btn')).toBeInTheDocument();
    expect(within(header).queryByRole('button', { name: 'Categories' })).not.toBeInTheDocument();
    expect(within(header).queryByRole('button', { name: 'Settings' })).not.toBeInTheDocument();

    // Manage Categories remains in sidebar footer
    expect(screen.getByTestId('sidebar-manage-categories')).toBeInTheDocument();

    // No redundant Launch or three-dot buttons exist on cards or sidebar items
    expect(screen.queryByRole('button', { name: /Launch /i })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^Manage Pegu/i })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^Manage Work/i })).not.toBeInTheDocument();

    // Expand/collapse Gemini category in sidebar hides nested Pegu row without leaving overview
    const geminiHeading = screen.getByTestId('category-heading-cat-gemini');
    expect(screen.getByTestId('sidebar-agent-agent-1')).toBeInTheDocument();
    fireEvent.click(geminiHeading);
    expect(screen.queryByTestId('sidebar-agent-agent-1')).not.toBeInTheDocument();
    fireEvent.click(geminiHeading);
    expect(screen.getByTestId('sidebar-agent-agent-1')).toBeInTheDocument();
  });

  it('opens agents inside right pane, switches preserving live sessions, and supports X Exit Agent', async () => {
    setupMockBackend();
    render(<App />);
    await waitFor(() => expect(screen.getByTestId('sidebar-agent-agent-1')).toBeInTheDocument());

    // Closed agents do NOT display Exit [X] button
    expect(screen.queryByTestId('exit-agent-agent-1')).not.toBeInTheDocument();

    // Short-click Pegu in sidebar -> opens integrated BrowserChrome in same window
    const peguTrigger = within(screen.getByTestId('sidebar-agent-agent-1')).getByRole('button', {
      name: /Open Pegu\./i,
    });
    fireEvent.pointerDown(peguTrigger, { button: 0, clientX: 5, clientY: 5 });
    fireEvent.pointerUp(peguTrigger, { button: 0, clientX: 5, clientY: 5 });

    await waitFor(() => {
      expect(screen.getByTestId('browser-pane-agent-1')).toBeInTheDocument();
    });
    expect(screen.getByText('gemini.google.com')).toBeInTheDocument();
    expect(screen.getByTestId('exit-agent-agent-1')).toBeInTheDocument();

    // Inspect Session Info drawer & Reload
    fireEvent.click(screen.getByRole('button', { name: 'Session Info' }));
    await waitFor(() => {
      expect(screen.getByText('agent_profile_agent_1')).toBeInTheDocument();
      expect(screen.getByText(/Verified WebKitGTK Partition/i)).toBeInTheDocument();
    });
    fireEvent.click(screen.getByRole('button', { name: 'Reload' }));
    expect(mockedInvoke).toHaveBeenCalledWith('browser_reload', { agentId: 'agent-1' });

    // Switch to Work -> Pegu stays open in sidebar (X remains visible!)
    const workTrigger = within(screen.getByTestId('sidebar-agent-agent-2')).getByRole('button', {
      name: /Open Work\./i,
    });
    fireEvent.pointerDown(workTrigger, { button: 0, clientX: 5, clientY: 5 });
    fireEvent.pointerUp(workTrigger, { button: 0, clientX: 5, clientY: 5 });

    await waitFor(() => {
      expect(screen.getByTestId('browser-pane-agent-2')).toBeInTheDocument();
    });
    expect(screen.getByTestId('exit-agent-agent-1')).toBeInTheDocument();
    expect(screen.getByTestId('exit-agent-agent-2')).toBeInTheDocument();

    // Click X on Pegu -> exits only Pegu; Work remains active and open
    fireEvent.click(screen.getByTestId('exit-agent-agent-1'));
    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith('exit_agent_browser', { agentId: 'agent-1' });
      expect(screen.queryByTestId('exit-agent-agent-1')).not.toBeInTheDocument();
    });
    expect(screen.getByTestId('browser-pane-agent-2')).toBeInTheDocument();
    expect(screen.getByTestId('exit-agent-agent-2')).toBeInTheDocument();

    // Exit Work -> returns to All Agents overview cleanly
    fireEvent.click(screen.getByTestId('exit-agent-agent-2'));
    await waitFor(() => {
      expect(screen.getByTestId('agent-card-agent-1')).toBeInTheDocument();
    });
  });

  it('collapses sidebar and opens interactive hover flyout to switch agents', async () => {
    setupMockBackend();
    render(<App />);
    await waitFor(() => expect(screen.getByTestId('agent-card-agent-1')).toBeInTheDocument());

    fireEvent.click(screen.getByTestId('toggle-sidebar-btn'));

    const geminiRailBtn = screen.getByTestId('collapsed-category-cat-gemini');
    fireEvent.mouseEnter(geminiRailBtn);

    const flyout = await screen.findByRole('region', { name: 'Gemini Agents' });
    expect(within(flyout).getByText('Pegu')).toBeInTheDocument();
    expect(within(flyout).getByText('Primary research')).toBeInTheDocument();

    fireEvent.click(within(flyout).getByText('Pegu'));
    await waitFor(() => {
      expect(screen.getByTestId('browser-pane-agent-1')).toBeInTheDocument();
    });
  });

  it('creates an inline category inside Create Agent dialog and opens new agent in window', async () => {
    setupMockBackend();
    render(<App />);
    await waitFor(() => expect(screen.getByTestId('agent-card-agent-1')).toBeInTheDocument());

    fireEvent.click(screen.getByRole('button', { name: 'Create Agent' }));
    const dialog = screen.getByRole('dialog', { name: 'Create Agent' });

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

  it('distinguishes short click, cancelled hold, 3s long press with exact 4 menu items, and right-click management', async () => {
    vi.useFakeTimers();
    try {
      setupMockBackend();
      render(<App />);
      await act(async () => {
        await Promise.resolve();
      });

      const peguCard = screen.getByTestId('agent-card-agent-1');
      const peguBtn = within(peguCard).getByRole('button', { name: /Open Pegu\./i });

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

      // Jump back to All Agents overview to verify 1.5s & 3s holds cleanly
      fireEvent.click(screen.getByTestId('nav-all-agents'));
      await act(async () => {
        await Promise.resolve();
      });
      mockedInvoke.mockClear();

      const peguCard2 = screen.getByTestId('agent-card-agent-1');
      const peguBtn2 = within(peguCard2).getByRole('button', { name: /Open Pegu\./i });

      // 2. Cancelled 1.5s hold triggers neither open nor manage
      fireEvent.pointerDown(peguBtn2, { button: 0, clientX: 10, clientY: 10 });
      act(() => {
        vi.advanceTimersByTime(1500);
      });
      fireEvent.pointerUp(peguBtn2, { button: 0, clientX: 10, clientY: 10 });
      expect(mockedInvoke).not.toHaveBeenCalled();
      expect(screen.queryByRole('dialog', { name: 'Manage Pegu' })).not.toBeInTheDocument();

      // 3. Full 3s long press opens management menu with exact 4 actions and NO Manage Categories
      fireEvent.pointerDown(peguBtn2, { button: 0, clientX: 10, clientY: 10 });
      act(() => {
        vi.advanceTimersByTime(3000);
      });
      const manageDialog = screen.getByRole('dialog', { name: 'Manage Pegu' });
      expect(within(manageDialog).getByText('Edit Agent')).toBeInTheDocument();
      expect(within(manageDialog).getByText('Change Category')).toBeInTheDocument();
      expect(within(manageDialog).getByText('Clear Browsing Data')).toBeInTheDocument();
      expect(within(manageDialog).getByText('Delete Agent')).toBeInTheDocument();
      expect(within(manageDialog).queryByText(/Manage Categories/i)).not.toBeInTheDocument();

      fireEvent.pointerUp(peguBtn2, { button: 0, clientX: 10, clientY: 10 });
      expect(mockedInvoke).not.toHaveBeenCalledWith('open_agent_browser', expect.anything());

      // Close modal, then right-click opens management immediately
      fireEvent.click(within(manageDialog).getByRole('button', { name: 'Close' }));
      fireEvent.contextMenu(screen.getByTestId('agent-card-agent-1'));
      expect(screen.getByRole('dialog', { name: 'Manage Pegu' })).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it('supports editing agent, clearing browsing data, and deleting agent with confirmation', async () => {
    setupMockBackend();
    render(<App />);
    await waitFor(() => expect(screen.getByTestId('agent-card-agent-1')).toBeInTheDocument());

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
      expect(screen.getAllByText('Pegu Prime').length).toBeGreaterThan(0);
    });

    fireEvent.contextMenu(screen.getByTestId('agent-card-agent-1'));
    const dialog2 = screen.getByRole('dialog', { name: 'Manage Pegu Prime' });
    fireEvent.click(within(dialog2).getByText('Clear Browsing Data'));
    fireEvent.click(within(dialog2).getByRole('button', { name: 'Confirm Clear Data' }));

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith('clear_agent_browser_data', {
        agentId: 'agent-1',
      });
    });

    fireEvent.contextMenu(screen.getByTestId('agent-card-agent-1'));
    const dialog3 = screen.getByRole('dialog', { name: 'Manage Pegu Prime' });
    fireEvent.click(within(dialog3).getByText('Delete Agent'));
    fireEvent.click(within(dialog3).getByRole('button', { name: 'Confirm Delete Agent' }));

    await waitFor(() => {
      expect(mockedInvoke).toHaveBeenCalledWith('delete_agent', { agentId: 'agent-1' });
      expect(screen.queryByText('Pegu Prime')).not.toBeInTheDocument();
    });
  });

  it('requires reassignment when deleting a category that still has agents via sidebar Manage Categories', async () => {
    setupMockBackend();
    render(<App />);
    await waitFor(() => expect(screen.getByTestId('agent-card-agent-1')).toBeInTheDocument());

    fireEvent.click(screen.getByTestId('sidebar-manage-categories'));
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

  it('opens Settings via 3s header long-press, toggles strict sandbox, and clears all sessions', async () => {
    vi.useFakeTimers();
    try {
      setupMockBackend();
      render(<App />);
      await act(async () => {
        await Promise.resolve();
      });

      const brandBtn = screen.getByRole('button', { name: /Agents Lab\. Hold 3 seconds/i });
      fireEvent.pointerDown(brandBtn, { button: 0, clientX: 20, clientY: 20 });
      act(() => {
        vi.advanceTimersByTime(3000);
      });
      fireEvent.pointerUp(brandBtn, { button: 0, clientX: 20, clientY: 20 });

      const settingsDialog = screen.getByRole('dialog', { name: 'Application Settings' });
      const sandboxToggle = within(settingsDialog).getByLabelText('Strict Agent Sandbox');
      expect(sandboxToggle).toBeChecked();
      fireEvent.click(sandboxToggle);

      fireEvent.click(within(settingsDialog).getByRole('button', { name: 'Clear All Data' }));
      fireEvent.click(within(settingsDialog).getByRole('button', { name: 'Confirm Clear All' }));

      await act(async () => {
        await Promise.resolve();
      });

      expect(mockedInvoke).toHaveBeenCalledWith('clear_all_browser_data');
      expect(
        within(settingsDialog).getByText(/All agent browser sessions were cleared/i),
      ).toBeInTheDocument();

      fireEvent.click(within(settingsDialog).getByRole('button', { name: 'Save Settings' }));
      await act(async () => {
        await Promise.resolve();
      });

      expect(mockedInvoke).toHaveBeenCalledWith('update_settings', {
        input: { strictSandbox: false, appIconSourcePath: undefined },
      });
    } finally {
      vi.useRealTimers();
    }
  });
});
