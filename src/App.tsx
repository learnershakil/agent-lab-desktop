import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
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
import { PanelLeftClose, PanelLeftOpen, Plus, RefreshCw } from 'lucide-react';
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
  browserLoadDestination,
  browserNavigateBack,
  browserNavigateForward,
  browserReload,
  browserReloadActive,
  browserSetHostBounds,
  clearAgentBrowserData,
  clearAllBrowserData,
  createAgent,
  createCategory,
  deleteAgent,
  deleteCategory,
  exitAgentBrowser,
  formatBackendError,
  getBrowserSessionInfo,
  getSettings,
  getWorkspaceSessions,
  listAgents,
  listCategories,
  openAgentBrowser,
  reorderAgents,
  setActiveAgentOverview,
  updateAgent,
  updateCategory,
  updateSettings,
} from './lib/tauri/commands';
import {
  onBrowserBlockedUrl,
  onBrowserDownload,
  onBrowserError,
  onBrowserNavState,
  onBrowserProgress,
  onBrowserSessionUpdated,
  onOpenWindowsChanged,
} from './lib/tauri/events';
import type {
  AgentProfile,
  AppSettings,
  BrowserBlockedUrlEvent,
  BrowserDownloadEvent,
  BrowserErrorEvent,
  BrowserNavStateEvent,
  BrowserSessionInfo,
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
  const [activeAgentId, setActiveAgentId] = useState<string | null>(null);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [flyoutOpen, setFlyoutOpen] = useState(false);
  const [flyoutRightPx, setFlyoutRightPx] = useState(0);

  const [sessionsByAgent, setSessionsByAgent] = useState<Record<string, BrowserSessionInfo>>({});
  const [navByAgent, setNavByAgent] = useState<Record<string, BrowserNavStateEvent>>({});
  const [progressByAgent, setProgressByAgent] = useState<Record<string, number>>({});
  const [errorByAgent, setErrorByAgent] = useState<Record<string, BrowserErrorEvent | null>>({});
  const [blockedByAgent, setBlockedByAgent] = useState<
    Record<string, BrowserBlockedUrlEvent | null>
  >({});
  const [downloadByAgent, setDownloadByAgent] = useState<
    Record<string, BrowserDownloadEvent | null>
  >({});

  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [actionBannerError, setActionBannerError] = useState<string | null>(null);

  const [createModalOpen, setCreateModalOpen] = useState(false);
  const [categoryModalOpen, setCategoryModalOpen] = useState(false);
  const [settingsModalOpen, setSettingsModalOpen] = useState(false);
  const [managedAgent, setManagedAgent] = useState<AgentProfile | null>(null);
  const [activeDragId, setActiveDragId] = useState<string | null>(null);

  const hostSlotRef = useRef<HTMLDivElement | null>(null);
  const lastSentBoundsRef = useRef<string>('');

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
      const [agentList, catList, appSettings, workspaceSnap] = await Promise.all([
        listAgents(),
        listCategories(),
        getSettings(),
        getWorkspaceSessions(),
      ]);
      setAgents(agentList);
      setCategories(catList);
      setSettings(appSettings);
      setOpenAgentIds(workspaceSnap.openAgentIds);
      setActiveAgentId(workspaceSnap.activeAgentId);

      if (workspaceSnap.activeAgentId) {
        getBrowserSessionInfo(workspaceSnap.activeAgentId)
          .then((payload) => {
            setSessionsByAgent((prev) => ({
              ...prev,
              [payload.sessionInfo.agentId]: payload.sessionInfo,
            }));
            setNavByAgent((prev) => ({
              ...prev,
              [payload.navState.agentId]: payload.navState,
            }));
            setErrorByAgent((prev) => ({
              ...prev,
              [payload.sessionInfo.agentId]: payload.lastError,
            }));
          })
          .catch(() => {});
      }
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
      getWorkspaceSessions(),
    ])
      .then(([agentList, catList, appSettings, workspaceSnap]) => {
        if (!active) return;
        setAgents(agentList);
        setCategories(catList);
        setSettings(appSettings);
        setOpenAgentIds(workspaceSnap.openAgentIds);
        setActiveAgentId(workspaceSnap.activeAgentId);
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
    const unlisteners: Array<() => void> = [];

    Promise.all([
      onOpenWindowsChanged((snap) => {
        if (!active) return;
        setOpenAgentIds(snap.openAgentIds);
        setActiveAgentId(snap.activeAgentId);
      }),
      onBrowserNavState((evt) => {
        if (!active) return;
        setNavByAgent((prev) => ({ ...prev, [evt.agentId]: evt }));
        if (evt.loading) {
          setErrorByAgent((prev) => ({ ...prev, [evt.agentId]: null }));
        }
      }),
      onBrowserProgress((evt) => {
        if (!active) return;
        setProgressByAgent((prev) => ({ ...prev, [evt.agentId]: evt.progress }));
      }),
      onBrowserError((evt) => {
        if (!active) return;
        setErrorByAgent((prev) => ({ ...prev, [evt.agentId]: evt }));
      }),
      onBrowserBlockedUrl((evt) => {
        if (!active) return;
        setBlockedByAgent((prev) => {
          const existing = prev[evt.agentId];
          if (existing && existing.host === evt.host) return prev;
          return { ...prev, [evt.agentId]: evt };
        });
      }),
      onBrowserDownload((evt) => {
        if (!active) return;
        setDownloadByAgent((prev) => ({ ...prev, [evt.agentId]: evt }));
      }),
      onBrowserSessionUpdated((info) => {
        if (!active) return;
        setSessionsByAgent((prev) => ({ ...prev, [info.agentId]: info }));
      }),
    ])
      .then((fns) => {
        if (active) unlisteners.push(...fns);
        else fns.forEach((fn) => fn());
      })
      .catch(() => {});

    return () => {
      active = false;
      unlisteners.forEach((fn) => fn());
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
      } else if (activeAgentId && e.altKey && e.key === 'ArrowLeft') {
        e.preventDefault();
        void browserNavigateBack(activeAgentId).catch(() => {});
      } else if (activeAgentId && e.altKey && e.key === 'ArrowRight') {
        e.preventDefault();
        void browserNavigateForward(activeAgentId).catch(() => {});
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [activeAgentId]);

  const activeError = activeAgentId ? errorByAgent[activeAgentId] ?? null : null;
  const anyModalOpen =
    createModalOpen || categoryModalOpen || settingsModalOpen || managedAgent !== null;

  const syncHostBounds = useCallback(() => {
    const el = hostSlotRef.current;
    const nextBounds =
      !el || !activeAgentId || anyModalOpen || activeError
        ? { x: 0, y: 0, width: 0, height: 0, visible: false }
        : (() => {
            const rect = el.getBoundingClientRect();
            const flyoutShift = flyoutOpen ? Math.max(0, flyoutRightPx - rect.left) : 0;
            const x = Math.round(rect.left + flyoutShift);
            const y = Math.round(rect.top);
            const width = Math.max(0, Math.round(rect.width - flyoutShift));
            const height = Math.max(0, Math.round(rect.height));
            return {
              x,
              y,
              width,
              height,
              visible: width > 2 && height > 2,
            };
          })();

    const key = `${nextBounds.x}:${nextBounds.y}:${nextBounds.width}:${nextBounds.height}:${nextBounds.visible}`;
    if (lastSentBoundsRef.current === key) return;
    lastSentBoundsRef.current = key;
    browserSetHostBounds(nextBounds).catch(() => {});
  }, [activeAgentId, activeError, anyModalOpen, flyoutOpen, flyoutRightPx]);

  useEffect(() => {
    syncHostBounds();
    const el = hostSlotRef.current;
    let observer: ResizeObserver | undefined;
    if (el && typeof ResizeObserver !== 'undefined') {
      observer = new ResizeObserver(() => syncHostBounds());
      observer.observe(el);
    }
    window.addEventListener('resize', syncHostBounds);
    return () => {
      if (observer) observer.disconnect();
      window.removeEventListener('resize', syncHostBounds);
    };
  }, [syncHostBounds]);

  const headerHold = useLongPressTimer({
    durationMs: 3000,
    onLongPressComplete: () => setSettingsModalOpen(true),
  });

  const categoryMap = useMemo(() => {
    const map = new Map<string, Category>();
    for (const c of categories) map.set(c.id, c);
    return map;
  }, [categories]);

  const handleOpenAgent = async (agent: AgentProfile) => {
    try {
      setActionBannerError(null);
      const payload = await openAgentBrowser(agent.id);
      setSessionsByAgent((prev) => ({ ...prev, [agent.id]: payload.sessionInfo }));
      setNavByAgent((prev) => ({ ...prev, [agent.id]: payload.navState }));
      setErrorByAgent((prev) => ({ ...prev, [agent.id]: payload.lastError }));
      setOpenAgentIds(payload.openAgentIds);
      setActiveAgentId(payload.activeAgentId);
      const updatedList = await listAgents();
      setAgents(updatedList);
    } catch (err) {
      setActionBannerError(formatBackendError(err));
    }
  };

  const handleSelectAllAgents = async () => {
    try {
      setActionBannerError(null);
      const snap = await setActiveAgentOverview();
      setOpenAgentIds(snap.openAgentIds);
      setActiveAgentId(snap.activeAgentId);
    } catch (err) {
      setActionBannerError(formatBackendError(err));
    }
  };

  const handleExitAgent = async (agentId: string) => {
    try {
      setActionBannerError(null);
      const snap = await exitAgentBrowser(agentId);
      setOpenAgentIds(snap.openAgentIds);
      setActiveAgentId(snap.activeAgentId);
      setErrorByAgent((prev) => {
        const copy = { ...prev };
        delete copy[agentId];
        return copy;
      });
      setBlockedByAgent((prev) => {
        const copy = { ...prev };
        delete copy[agentId];
        return copy;
      });
    } catch (err) {
      setActionBannerError(formatBackendError(err));
    }
  };

  const handleCreateAgent = async (input: CreateAgentInput) => {
    const created = await createAgent(input);
    const payload = await openAgentBrowser(created.id);
    setSessionsByAgent((prev) => ({ ...prev, [created.id]: payload.sessionInfo }));
    setNavByAgent((prev) => ({ ...prev, [created.id]: payload.navState }));
    setOpenAgentIds(payload.openAgentIds);
    setActiveAgentId(payload.activeAgentId);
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

  const handleCommitSubsetOrder = async (reorderedSubsetIds: string[]) => {
    if (reorderedSubsetIds.length < 2) return;
    const previousAgents = agents;
    const subsetSet = new Set(reorderedSubsetIds);
    const subsetMap = new Map(agents.map((a) => [a.id, a]));
    let nextIdx = 0;
    const optimistic = agents.map((a) =>
      subsetSet.has(a.id) ? subsetMap.get(reorderedSubsetIds[nextIdx++])! : a,
    );
    setAgents(optimistic);

    try {
      setActionBannerError(null);
      const persisted = await reorderAgents(reorderedSubsetIds);
      setAgents(persisted);
    } catch (err) {
      setAgents(previousAgents);
      setActionBannerError(formatBackendError(err));
    }
  };

  const handleDragStart = (event: DragStartEvent) => {
    setActiveDragId(String(event.active.id));
  };

  const handleDragEnd = async (event: DragEndEvent) => {
    setActiveDragId(null);
    const { active, over } = event;
    if (!over || active.id === over.id) return;

    const oldIndex = agents.findIndex((a) => a.id === active.id);
    const newIndex = agents.findIndex((a) => a.id === over.id);
    if (oldIndex === -1 || newIndex === -1) return;

    const reordered = arrayMove(agents, oldIndex, newIndex);
    await handleCommitSubsetOrder(reordered.map((a) => a.id));
  };

  const handleFlyoutOpenChange = useCallback((open: boolean, rightPx = 0) => {
    setFlyoutOpen(open);
    setFlyoutRightPx(rightPx);
  }, []);

  const activeDragAgent = activeDragId
    ? agents.find((a) => a.id === activeDragId) ?? null
    : null;

  const activeAgentObj = activeAgentId
    ? agents.find((a) => a.id === activeAgentId) ?? null
    : null;

  const activeSession: BrowserSessionInfo | null = useMemo(() => {
    if (!activeAgentId) return null;
    if (sessionsByAgent[activeAgentId]) return sessionsByAgent[activeAgentId];
    if (!activeAgentObj) return null;
    const cat = categoryMap.get(activeAgentObj.categoryId);
    return {
      agentId: activeAgentObj.id,
      agentName: activeAgentObj.name,
      agentAvatarUrl: activeAgentObj.avatarUrl,
      categoryId: activeAgentObj.categoryId,
      categoryName: cat?.name ?? 'Category',
      categoryColor: cat?.color ?? null,
      categoryHomepageUrl: cat?.homepageUrl ?? '',
      categoryHost: cat?.normalizedHost ?? '',
      storageKey: activeAgentObj.storageKey,
      profileDir: '',
      strictSandbox: settings.strictSandbox,
      allowedHosts: cat?.allowedDomains ?? [],
      engineVerified: true,
      pendingDestinationUrl: null,
    };
  }, [activeAgentId, activeAgentObj, categoryMap, sessionsByAgent, settings.strictSandbox]);

  const activeNavState: BrowserNavStateEvent = useMemo(() => {
    if (activeAgentId && navByAgent[activeAgentId]) {
      return navByAgent[activeAgentId];
    }
    return {
      agentId: activeAgentId || '',
      url: activeSession?.categoryHomepageUrl || '',
      title: activeSession?.categoryName || '',
      canGoBack: false,
      canGoForward: false,
      loading: true,
    };
  }, [activeAgentId, activeSession, navByAgent]);

  return (
    <div className="app-shell">
      <header className="top-header">
        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
          <button
            type="button"
            className="btn btn-secondary btn-icon"
            data-testid="toggle-sidebar-btn"
            aria-label={sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
            title={sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
            onClick={() => setSidebarCollapsed((c) => !c)}
          >
            {sidebarCollapsed ? <PanelLeftOpen size={17} /> : <PanelLeftClose size={17} />}
          </button>

          <div
            className={`brand-hold-area ${headerHold.isPressing ? 'pressing' : ''}`}
            role="button"
            tabIndex={0}
            aria-label="Agents Lab. Hold 3 seconds for Settings."
            title="Hold 3 seconds for Settings (Ctrl+,)"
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
        </div>

        <div className="header-actions">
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
          collapsed={sidebarCollapsed}
          categories={categories}
          agents={agents}
          openAgentIds={openAgentIds}
          activeAgentId={activeAgentId}
          onSelectAllAgents={() => void handleSelectAllAgents()}
          onSelectAgent={(a) => void handleOpenAgent(a)}
          onManageAgent={(a) => setManagedAgent(a)}
          onExitAgent={(id) => void handleExitAgent(id)}
          onReorderSubset={(ids) => void handleCommitSubsetOrder(ids)}
          onManageCategories={() => setCategoryModalOpen(true)}
          onFlyoutOpenChange={handleFlyoutOpenChange}
        />

        <main className="main-content">
          {actionBannerError && (
            <div style={{ padding: '10px 18px 0' }}>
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

          {activeAgentId && activeSession ? (
            <BrowserChrome
              session={activeSession}
              navState={activeNavState}
              progress={progressByAgent[activeAgentId] ?? 0}
              blockedWarning={blockedByAgent[activeAgentId] ?? null}
              errorInfo={activeError}
              downloadNote={downloadByAgent[activeAgentId] ?? null}
              hostSlotRef={hostSlotRef}
              onBack={() => void browserNavigateBack(activeAgentId).catch(() => {})}
              onForward={() => void browserNavigateForward(activeAgentId).catch(() => {})}
              onReload={() => {
                setErrorByAgent((prev) => ({ ...prev, [activeAgentId]: null }));
                void browserReload(activeAgentId).catch(() => {});
              }}
              onOpenHome={() => {
                setErrorByAgent((prev) => ({ ...prev, [activeAgentId]: null }));
                void browserLoadDestination(
                  activeAgentId,
                  activeSession.categoryHomepageUrl,
                ).catch(() => {});
              }}
              onLoadDestination={(url) =>
                void browserLoadDestination(activeAgentId, url).catch(() => {})
              }
              onDismissBlocked={() =>
                setBlockedByAgent((prev) => ({ ...prev, [activeAgentId]: null }))
              }
              onDismissDownload={() =>
                setDownloadByAgent((prev) => ({ ...prev, [activeAgentId]: null }))
              }
            />
          ) : (
            <>
              <div className="content-toolbar">
                <div className="content-heading">
                  <h2 className="content-title">All Agents</h2>
                  <p className="content-subtitle">
                    Click an agent to open inside this window, hold 3s or right-click to manage.
                  </p>
                </div>
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <span
                    className="category-badge"
                    style={{
                      borderColor: settings.strictSandbox
                        ? 'var(--primary-border)'
                        : 'var(--border)',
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
                ) : agents.length === 0 ? (
                  <EmptyState onCreateAgent={() => setCreateModalOpen(true)} />
                ) : (
                  <DndContext
                    sensors={sensors}
                    collisionDetection={closestCenter}
                    onDragStart={handleDragStart}
                    onDragEnd={(evt) => void handleDragEnd(evt)}
                    onDragCancel={() => setActiveDragId(null)}
                  >
                    <SortableContext
                      items={agents.map((a) => a.id)}
                      strategy={verticalListSortingStrategy}
                    >
                      <div className="agent-list">
                        {agents.map((agent) => (
                          <AgentCard
                            key={agent.id}
                            agent={agent}
                            category={categoryMap.get(agent.categoryId)}
                            isOpen={openAgentIds.includes(agent.id)}
                            onOpen={(a) => void handleOpenAgent(a)}
                            onManage={(a) => setManagedAgent(a)}
                            onExit={(id) => void handleExitAgent(id)}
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
            </>
          )}
        </main>
      </div>

      <CreateAgentModal
        visible={createModalOpen}
        categories={categories}
        defaultCategoryId={null}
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
  return <DashboardApp />;
}

export default App;
