import React, { useCallback, useEffect, useMemo, useState } from 'react';
import {
  DndContext,
  DragOverlay,
  KeyboardSensor,
  PointerSensor,
  closestCenter,
  useSensor,
  useSensors,
  type DragEndEvent,
  type DragStartEvent,
} from '@dnd-kit/core';
import {
  SortableContext,
  arrayMove,
  sortableKeyboardCoordinates,
  verticalListSortingStrategy,
} from '@dnd-kit/sortable';
import { FolderCog, Plus, RefreshCw, Settings } from 'lucide-react';
import defaultIconUrl from './assets/icon.png';
import { AgentCard } from './features/agents/components/AgentCard';
import { AgentManagementModal } from './features/agents/components/AgentManagementModal';
import { CreateAgentModal } from './features/agents/components/CreateAgentModal';
import { EmptyState } from './features/agents/components/EmptyState';
import { BrowserChrome } from './features/browser/components/BrowserChrome';
import { CategoryManagerModal } from './features/categories/components/CategoryManagerModal';
import { CategoryNav } from './features/categories/components/CategoryNav';
import { SettingsModal } from './features/settings/components/SettingsModal';
import { useLongPressTimer } from './hooks/useLongPressTimer';
import {
  browserReloadActive,
  clearAgentBrowserData,
  clearAllBrowserData,
  createAgent,
  createCategory,
  deleteAgent,
  deleteCategory,
  formatBackendError,
  getSettings,
  listAgents,
  listCategories,
  listOpenAgentIds,
  openAgentBrowser,
  reorderAgents,
  updateAgent,
  updateCategory,
  updateSettings,
} from './lib/tauri/commands';
import { onOpenWindowsChanged } from './lib/tauri/events';
import type {
  AgentProfile,
  AppSettings,
  Category,
  CreateAgentInput,
  CreateCategoryInput,
  UpdateAgentInput,
  UpdateCategoryInput,
  UpdateSettingsInput,
} from './types';

export const DashboardApp: React.FC = () => {
  const [agents, setAgents] = useState<AgentProfile[]>([]);
  const [categories, setCategories] = useState<Category[]>([]);
  const [settings, setSettings] = useState<AppSettings>({
    strictSandbox: true,
    appIconPath: null,
    appIconUrl: null,
  });
  const [openAgentIds, setOpenAgentIds] = useState<string[]>([]);
  const [selectedCategoryId, setSelectedCategoryId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [actionBannerError, setActionBannerError] = useState<string | null>(null);

  const [createModalOpen, setCreateModalOpen] = useState(false);
  const [categoryModalOpen, setCategoryModalOpen] = useState(false);
  const [settingsModalOpen, setSettingsModalOpen] = useState(false);
  const [managedAgent, setManagedAgent] = useState<AgentProfile | null>(null);
  const [activeDragId, setActiveDragId] = useState<string | null>(null);

  const sensors = useSensors(
    useSensor(PointerSensor, {
      activationConstraint: { distance: 6 },
    }),
    useSensor(KeyboardSensor, {
      coordinateGetter: sortableKeyboardCoordinates,
    }),
  );

  const refreshAll = useCallback(async () => {
    try {
      setError(null);
      const [agentList, catList, appSettings, openIds] = await Promise.all([
        listAgents(),
        listCategories(),
        getSettings(),
        listOpenAgentIds(),
      ]);
      setAgents(agentList);
      setCategories(catList);
      setSettings(appSettings);
      setOpenAgentIds(openIds);
    } catch (err) {
      setError(formatBackendError(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    let active = true;
    Promise.all([
      listAgents(),
      listCategories(),
      getSettings(),
      listOpenAgentIds(),
    ])
      .then(([agentList, catList, appSettings, openIds]) => {
        if (!active) return;
        setAgents(agentList);
        setCategories(catList);
        setSettings(appSettings);
        setOpenAgentIds(openIds);
        setError(null);
      })
      .catch((err) => {
        if (active) setError(formatBackendError(err));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    onOpenWindowsChanged((ids) => {
      if (active) setOpenAgentIds(ids);
    })
      .then((fn) => {
        if (active) unlisten = fn;
        else fn();
      })
      .catch(() => {});

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, []);

  // Desktop keyboard shortcuts (suppressed while typing inside form inputs)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const isEditable =
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable);

      if ((e.ctrlKey || e.metaKey) && e.key === ',') {
        e.preventDefault();
        setSettingsModalOpen(true);
        return;
      }

      if (isEditable) return;

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'n') {
        e.preventDefault();
        setCreateModalOpen(true);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r') {
        e.preventDefault();
        void browserReloadActive().catch(() => {});
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const headerHold = useLongPressTimer({
    durationMs: 3000,
    onLongPressComplete: () => setSettingsModalOpen(true),
  });

  const categoryMap = useMemo(() => {
    const map = new Map<string, Category>();
    for (const c of categories) map.set(c.id, c);
    return map;
  }, [categories]);

  const effectiveCategoryId =
    selectedCategoryId && categoryMap.has(selectedCategoryId) ? selectedCategoryId : null;
  const selectedCategory = effectiveCategoryId ? categoryMap.get(effectiveCategoryId) : undefined;

  const visibleAgents = useMemo(() => {
    if (!effectiveCategoryId) return agents;
    return agents.filter((a) => a.categoryId === effectiveCategoryId);
  }, [agents, effectiveCategoryId]);

  const handleOpenAgent = async (agent: AgentProfile) => {
    try {
      setActionBannerError(null);
      await openAgentBrowser(agent.id);
      await refreshAll();
    } catch (err) {
      setActionBannerError(formatBackendError(err));
    }
  };

  const handleCreateAgent = async (input: CreateAgentInput) => {
    const created = await createAgent(input);
    await refreshAll();
    await openAgentBrowser(created.id);
    await refreshAll();
  };

  const handleUpdateAgent = async (input: UpdateAgentInput) => {
    await updateAgent(input);
    await refreshAll();
  };

  const handleClearAgentData = async (agentId: string) => {
    await clearAgentBrowserData(agentId);
    await refreshAll();
  };

  const handleDeleteAgent = async (agentId: string) => {
    await deleteAgent(agentId);
    await refreshAll();
  };

  const handleCreateCategory = async (input: CreateCategoryInput): Promise<Category> => {
    const created = await createCategory(input);
    await refreshAll();
    return created;
  };

  const handleUpdateCategory = async (input: UpdateCategoryInput): Promise<Category> => {
    const updated = await updateCategory(input);
    await refreshAll();
    return updated;
  };

  const handleDeleteCategory = async (
    categoryId: string,
    reassignToCategoryId?: string | null,
  ) => {
    await deleteCategory(categoryId, reassignToCategoryId);
    await refreshAll();
  };

  const handleSaveSettings = async (input: UpdateSettingsInput) => {
    const updated = await updateSettings(input);
    setSettings(updated);
  };

  const handleClearAllSessions = async () => {
    await clearAllBrowserData();
    await refreshAll();
  };

  const handleDragStart = (event: DragStartEvent) => {
    setActiveDragId(String(event.active.id));
  };

  const handleDragEnd = async (event: DragEndEvent) => {
    setActiveDragId(null);
    const { active, over } = event;
    if (!over || active.id === over.id) return;

    const oldIndex = visibleAgents.findIndex((a) => a.id === active.id);
    const newIndex = visibleAgents.findIndex((a) => a.id === over.id);
    if (oldIndex === -1 || newIndex === -1) return;

    const reorderedVisible = arrayMove(visibleAgents, oldIndex, newIndex);
    const previousAgents = agents;

    // Optimistically update canonical order locally, then commit atomically in SQLite
    const subsetIds = new Set(visibleAgents.map((a) => a.id));
    let nextVisibleIdx = 0;
    const optimisticCanonical = agents.map((a) =>
      subsetIds.has(a.id) ? reorderedVisible[nextVisibleIdx++] : a,
    );
    setAgents(optimisticCanonical);

    try {
      setActionBannerError(null);
      const persisted = await reorderAgents(reorderedVisible.map((a) => a.id));
      setAgents(persisted);
    } catch (err) {
      setAgents(previousAgents);
      setActionBannerError(formatBackendError(err));
    }
  };

  const activeDragAgent = activeDragId
    ? agents.find((a) => a.id === activeDragId) ?? null
    : null;

  return (
    <div className="app-shell">
      <header className="top-header">
        <div
          className={`brand-hold-area ${headerHold.isPressing ? 'pressing' : ''}`}
          role="button"
          tabIndex={0}
          aria-label="Agents Lab. Hold 3 seconds for Settings."
          title="Hold 3 seconds to open Settings"
          onKeyDown={(e) => {
            if (e.key === 'Enter') setSettingsModalOpen(true);
          }}
          {...headerHold.handlers}
        >
          <img
            src={settings.appIconUrl || defaultIconUrl}
            alt="Agents Lab"
            className="brand-icon"
          />
          <div>
            <h1 className="brand-title">Agents Lab</h1>
            <p className="brand-subtitle">
              <span>
                {agents.length} {agents.length === 1 ? 'Agent' : 'Agents'}
              </span>
              <span>•</span>
              <span>{categories.length} Categories</span>
              {openAgentIds.length > 0 && (
                <>
                  <span>•</span>
                  <span style={{ color: '#86efac' }}>{openAgentIds.length} Open</span>
                </>
              )}
            </p>
          </div>
        </div>

        <div className="header-actions">
          <button
            type="button"
            className="btn btn-secondary"
            onClick={() => setCategoryModalOpen(true)}
          >
            <FolderCog size={15} />
            Categories
          </button>
          <button
            type="button"
            className="btn btn-secondary"
            onClick={() => setSettingsModalOpen(true)}
            title="Settings (Ctrl+,)"
          >
            <Settings size={15} />
            Settings
          </button>
          <button
            type="button"
            className="btn btn-primary"
            onClick={() => setCreateModalOpen(true)}
            title="Create Agent (Ctrl+N)"
          >
            <Plus size={16} />
            Create Agent
          </button>
        </div>

        {headerHold.isPressing && (
          <div className="header-hold-track">
            <div
              className="header-hold-fill"
              style={{ width: `${Math.round(headerHold.progress * 100)}%` }}
            />
          </div>
        )}
      </header>

      <div className="workspace-body">
        <CategoryNav
          categories={categories}
          totalAgentCount={agents.length}
          selectedCategoryId={effectiveCategoryId}
          onSelectCategory={setSelectedCategoryId}
          onManageCategories={() => setCategoryModalOpen(true)}
        />

        <main className="main-content">
          <div className="content-toolbar">
            <div className="content-heading">
              <h2 className="content-title">
                {selectedCategory ? selectedCategory.name : 'All Agents'}
              </h2>
              <p className="content-subtitle">
                {selectedCategory
                  ? `Opens ${selectedCategory.homepageUrl} with independent browser storage.`
                  : 'Click to launch, drag handle to reorder, hold 3s or right-click to manage.'}
              </p>
            </div>
            <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
              <span
                className="category-badge"
                style={{
                  borderColor: settings.strictSandbox ? 'var(--primary-border)' : 'var(--border)',
                  color: settings.strictSandbox ? '#FB923C' : 'var(--text-secondary)',
                }}
              >
                {settings.strictSandbox ? 'Strict Sandbox ON' : 'Open Sandbox'}
              </span>
              <button
                type="button"
                className="btn btn-ghost btn-icon"
                title="Refresh"
                aria-label="Refresh Agents"
                onClick={() => void refreshAll()}
              >
                <RefreshCw size={15} />
              </button>
            </div>
          </div>

          {actionBannerError && (
            <div style={{ padding: '12px 24px 0' }}>
              <div className="inline-error" style={{ justifyContent: 'space-between' }}>
                <span>{actionBannerError}</span>
                <button
                  type="button"
                  className="btn btn-ghost"
                  style={{ padding: '3px 8px', fontSize: 11 }}
                  onClick={() => setActionBannerError(null)}
                >
                  Dismiss
                </button>
              </div>
            </div>
          )}

          <div className="agent-scroll-area">
            {loading ? (
              <div className="state-card">
                <p style={{ margin: 0, color: 'var(--text-secondary)' }}>
                  Initializing isolated agent workspace...
                </p>
              </div>
            ) : error ? (
              <div className="state-card">
                <div className="inline-error">{error}</div>
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={() => void refreshAll()}
                >
                  Retry
                </button>
              </div>
            ) : visibleAgents.length === 0 ? (
              <EmptyState
                categoryName={selectedCategory?.name}
                onCreateAgent={() => setCreateModalOpen(true)}
              />
            ) : (
              <DndContext
                sensors={sensors}
                collisionDetection={closestCenter}
                onDragStart={handleDragStart}
                onDragEnd={(evt) => void handleDragEnd(evt)}
                onDragCancel={() => setActiveDragId(null)}
              >
                <SortableContext
                  items={visibleAgents.map((a) => a.id)}
                  strategy={verticalListSortingStrategy}
                >
                  <div className="agent-list">
                    {visibleAgents.map((agent) => (
                      <AgentCard
                        key={agent.id}
                        agent={agent}
                        category={categoryMap.get(agent.categoryId)}
                        isOpen={openAgentIds.includes(agent.id)}
                        onOpen={(a) => void handleOpenAgent(a)}
                        onManage={(a) => setManagedAgent(a)}
                      />
                    ))}
                  </div>
                </SortableContext>

                <DragOverlay>
                  {activeDragAgent ? (
                    <div
                      className="agent-card dragging"
                      style={{ width: '100%', maxWidth: 980 }}
                    >
                      <span className="agent-name">{activeDragAgent.name}</span>
                    </div>
                  ) : null}
                </DragOverlay>
              </DndContext>
            )}
          </div>
        </main>
      </div>

      <CreateAgentModal
        visible={createModalOpen}
        categories={categories}
        defaultCategoryId={effectiveCategoryId}
        suggestedIndex={agents.length + 1}
        onClose={() => setCreateModalOpen(false)}
        onCreateAgent={handleCreateAgent}
        onCreateCategory={handleCreateCategory}
      />

      <AgentManagementModal
        visible={managedAgent !== null}
        agent={managedAgent}
        categories={categories}
        isOpenInBrowser={managedAgent ? openAgentIds.includes(managedAgent.id) : false}
        onClose={() => setManagedAgent(null)}
        onUpdateAgent={handleUpdateAgent}
        onClearBrowserData={handleClearAgentData}
        onDeleteAgent={handleDeleteAgent}
        onOpenCategoryManager={() => setCategoryModalOpen(true)}
      />

      <CategoryManagerModal
        visible={categoryModalOpen}
        categories={categories}
        onClose={() => setCategoryModalOpen(false)}
        onCreateCategory={handleCreateCategory}
        onUpdateCategory={handleUpdateCategory}
        onDeleteCategory={handleDeleteCategory}
      />

      <SettingsModal
        visible={settingsModalOpen}
        settings={settings}
        agentCount={agents.length}
        onClose={() => setSettingsModalOpen(false)}
        onSaveSettings={handleSaveSettings}
        onClearAllSessions={handleClearAllSessions}
      />
    </div>
  );
};

export function App() {
  const params = new URLSearchParams(window.location.search);
  const view = params.get('view');
  const agentId = params.get('agentId');

  if (view === 'browser-chrome' && agentId) {
    return <BrowserChrome agentId={agentId} />;
  }

  return <DashboardApp />;
}

export default App;
