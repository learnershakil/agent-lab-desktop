import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  DndContext,
  PointerSensor,
  closestCenter,
  useSensor,
  useSensors,
  type DragEndEvent,
} from '@dnd-kit/core';
import {
  SortableContext,
  arrayMove,
  useSortable,
  verticalListSortingStrategy,
} from '@dnd-kit/sortable';
import { CSS } from '@dnd-kit/utilities';
import {
  Bot,
  ChevronDown,
  ChevronRight,
  Cpu,
  FolderCog,
  Globe,
  GripVertical,
  Layers,
  Sparkles,
  Timer,
  X,
} from 'lucide-react';
import { getAvatarColor } from '../../../constants/theme';
import { useLongPressTimer } from '../../../hooks/useLongPressTimer';
import type { AgentProfile, Category } from '../../../types';
import { getInitials } from '../../../utils/formatting';

interface CategoryNavProps {
  collapsed: boolean;
  categories: Category[];
  agents: AgentProfile[];
  openAgentIds: string[];
  activeAgentId: string | null;
  onSelectAllAgents: () => void;
  onSelectAgent: (agent: AgentProfile) => void;
  onManageAgent: (agent: AgentProfile) => void;
  onExitAgent: (agentId: string) => void;
  onReorderSubset: (reorderedSubsetIds: string[]) => void;
  onManageCategories: () => void;
  onFlyoutOpenChange: (open: boolean, flyoutRightPx?: number) => void;
}

type FlyoutState =
  | { kind: 'all'; top: number }
  | { kind: 'category'; categoryId: string; top: number }
  | null;

function renderCategoryGlyph(category: Category, size = 16) {
  const color = category.color || '#F97316';
  switch (category.icon) {
    case 'sparkles':
      return <Sparkles size={size} color={color} />;
    case 'bot':
      return <Bot size={size} color={color} />;
    case 'cpu':
      return <Cpu size={size} color={color} />;
    default:
      return <Globe size={size} color={color} />;
  }
}

interface SidebarAgentRowProps {
  agent: AgentProfile;
  isOpen: boolean;
  isActive: boolean;
  onSelect: (agent: AgentProfile) => void;
  onManage: (agent: AgentProfile) => void;
  onExit: (agentId: string) => void;
}

const SidebarAgentRow: React.FC<SidebarAgentRowProps> = ({
  agent,
  isOpen,
  isActive,
  onSelect,
  onManage,
  onExit,
}) => {
  const {
    attributes,
    listeners,
    setNodeRef,
    transform,
    transition,
    isDragging,
  } = useSortable({ id: agent.id });

  const { isPressing, progress, handlers } = useLongPressTimer({
    durationMs: 3000,
    onShortClick: () => onSelect(agent),
    onLongPressComplete: () => onManage(agent),
  });

  const avatarColor = useMemo(() => getAvatarColor(agent.id), [agent.id]);
  const initials = useMemo(() => getInitials(agent.name), [agent.name]);

  const style: React.CSSProperties = {
    transform: CSS.Transform.toString(transform),
    transition,
  };

  return (
    <div
      ref={setNodeRef}
      style={style}
      className={`sidebar-agent-row ${isActive ? 'active' : ''} ${isPressing ? 'pressing' : ''} ${
        isDragging ? 'dragging' : ''
      }`}
      data-testid={`sidebar-agent-${agent.id}`}
      onContextMenu={(e) => {
        e.preventDefault();
        onManage(agent);
      }}
    >
      {isPressing && (
        <div
          className="agent-hold-fill"
          style={{ width: `${Math.round(progress * 100)}%` }}
          aria-hidden="true"
        />
      )}

      <button
        type="button"
        className="sidebar-drag-handle"
        aria-label={`Reorder ${agent.name}`}
        title="Drag to reorder"
        {...attributes}
        {...listeners}
      >
        <GripVertical size={13} />
      </button>

      <div
        className="sidebar-agent-trigger"
        role="button"
        tabIndex={0}
        aria-label={`Open ${agent.name}. Hold 3 seconds or right-click to manage.`}
        aria-current={isActive ? 'page' : undefined}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            onSelect(agent);
          } else if ((e.shiftKey && e.key === 'F10') || e.key === 'ContextMenu') {
            e.preventDefault();
            onManage(agent);
          }
        }}
        {...handlers}
      >
        <span
          className={`status-indicator ${isOpen ? 'open' : 'closed'}`}
          title={isOpen ? 'Session live in background/active' : 'Closed'}
        />

        {agent.avatarUrl ? (
          <img src={agent.avatarUrl} alt={agent.name} className="sidebar-agent-avatar" />
        ) : (
          <div
            className="sidebar-agent-initials"
            style={{
              backgroundColor: avatarColor.bg,
              color: avatarColor.text,
              borderColor: avatarColor.border,
            }}
          >
            {initials}
          </div>
        )}

        <span className="sidebar-agent-meta">
          <span className="sidebar-agent-name">{agent.name}</span>
          {agent.shortDescription?.trim() && (
            <span className="sidebar-agent-desc">{agent.shortDescription.trim()}</span>
          )}
        </span>
      </div>

      {isPressing ? (
        <span className="hold-status-pill compact" aria-hidden="true">
          <Timer size={10} />
        </span>
      ) : (
        isOpen && (
          <button
            type="button"
            className="exit-agent-btn"
            title="Exit Agent"
            aria-label={`Exit Agent ${agent.name}`}
            data-testid={`exit-agent-${agent.id}`}
            onPointerDown={(e) => e.stopPropagation()}
            onClick={(e) => {
              e.stopPropagation();
              onExit(agent.id);
            }}
          >
            <X size={13} />
          </button>
        )
      )}
    </div>
  );
};

export const CategoryNav: React.FC<CategoryNavProps> = ({
  collapsed,
  categories,
  agents,
  openAgentIds,
  activeAgentId,
  onSelectAllAgents,
  onSelectAgent,
  onManageAgent,
  onExitAgent,
  onReorderSubset,
  onManageCategories,
  onFlyoutOpenChange,
}) => {
  const [collapsedCategories, setCollapsedCategories] = useState<Record<string, boolean>>({});
  const [flyout, setFlyout] = useState<FlyoutState>(null);
  const closeTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const flyoutRef = useRef<HTMLDivElement | null>(null);

  const sensors = useSensors(
    useSensor(PointerSensor, {
      activationConstraint: { distance: 6 },
    }),
  );

  const agentsByCategory = useMemo(() => {
    const grouped = new Map<string, AgentProfile[]>();
    for (const cat of categories) grouped.set(cat.id, []);
    for (const agent of agents) {
      const bucket = grouped.get(agent.categoryId);
      if (bucket) bucket.push(agent);
    }
    return grouped;
  }, [agents, categories]);

  const cancelFlyoutClose = () => {
    if (closeTimerRef.current !== null) {
      clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }
  };

  const scheduleFlyoutClose = () => {
    cancelFlyoutClose();
    closeTimerRef.current = setTimeout(() => {
      setFlyout(null);
      onFlyoutOpenChange(false);
    }, 150);
  };

  useEffect(() => {
    if (!collapsed) {
      cancelFlyoutClose();
      onFlyoutOpenChange(false);
    }
  }, [collapsed, onFlyoutOpenChange]);

  useEffect(() => cancelFlyoutClose, []);

  const openFlyout = (next: FlyoutState) => {
    cancelFlyoutClose();
    setFlyout(next);
    if (next) {
      onFlyoutOpenChange(true, 306);
    } else {
      onFlyoutOpenChange(false);
    }
  };

  const activeFlyout = collapsed ? flyout : null;

  const toggleCategoryExpanded = (categoryId: string) => {
    setCollapsedCategories((prev) => ({
      ...prev,
      [categoryId]: !prev[categoryId],
    }));
  };

  const handleCategoryDragEnd = (catAgents: AgentProfile[], evt: DragEndEvent) => {
    const { active, over } = evt;
    if (!over || active.id === over.id) return;
    const oldIndex = catAgents.findIndex((a) => a.id === active.id);
    const newIndex = catAgents.findIndex((a) => a.id === over.id);
    if (oldIndex === -1 || newIndex === -1) return;
    const reordered = arrayMove(catAgents, oldIndex, newIndex);
    onReorderSubset(reordered.map((a) => a.id));
  };

  const flyoutCategory =
    activeFlyout?.kind === 'category'
      ? categories.find((c) => c.id === activeFlyout.categoryId) ?? null
      : null;

  return (
    <aside
      className={`category-sidebar ${collapsed ? 'collapsed' : ''}`}
      aria-label="Workspace Navigation"
    >
      {collapsed ? (
        <div className="collapsed-rail">
          <button
            type="button"
            className={`rail-icon-btn ${activeAgentId === null ? 'active' : ''}`}
            aria-label="All Agents Overview"
            title="All Agents"
            onClick={() => {
              openFlyout(null);
              onSelectAllAgents();
            }}
            onMouseEnter={(e) => {
              const rect = e.currentTarget.getBoundingClientRect();
              openFlyout({ kind: 'all', top: rect.top });
            }}
            onFocus={(e) => {
              const rect = e.currentTarget.getBoundingClientRect();
              openFlyout({ kind: 'all', top: rect.top });
            }}
            onMouseLeave={scheduleFlyoutClose}
            onBlur={scheduleFlyoutClose}
          >
            <Layers size={18} color={activeAgentId === null ? '#FB923C' : '#A1A1AA'} />
          </button>

          <div className="rail-divider" />

          <div className="rail-categories">
            {categories.map((cat) => {
              const catAgents = agentsByCategory.get(cat.id) ?? [];
              const hasActive = catAgents.some((a) => a.id === activeAgentId);
              const hasOpen = catAgents.some((a) => openAgentIds.includes(a.id));
              return (
                <button
                  key={cat.id}
                  type="button"
                  className={`rail-icon-btn ${hasActive ? 'active' : ''}`}
                  data-testid={`collapsed-category-${cat.id}`}
                  aria-label={`${cat.name} (${catAgents.length} agents)`}
                  style={{
                    borderColor: hasActive ? cat.color || 'var(--primary)' : undefined,
                  }}
                  onMouseEnter={(e) => {
                    const rect = e.currentTarget.getBoundingClientRect();
                    openFlyout({ kind: 'category', categoryId: cat.id, top: rect.top });
                  }}
                  onFocus={(e) => {
                    const rect = e.currentTarget.getBoundingClientRect();
                    openFlyout({ kind: 'category', categoryId: cat.id, top: rect.top });
                  }}
                  onClick={(e) => {
                    const rect = e.currentTarget.getBoundingClientRect();
                    openFlyout({ kind: 'category', categoryId: cat.id, top: rect.top });
                  }}
                  onMouseLeave={scheduleFlyoutClose}
                  onBlur={scheduleFlyoutClose}
                >
                  {renderCategoryGlyph(cat, 18)}
                  {hasOpen && <span className="rail-open-dot" />}
                </button>
              );
            })}
          </div>

          <div className="sidebar-footer collapsed">
            <button
              type="button"
              className="rail-icon-btn"
              aria-label="Manage Categories"
              title="Manage Categories"
              onClick={() => {
                openFlyout(null);
                onManageCategories();
              }}
            >
              <FolderCog size={18} color="#FB923C" />
            </button>
          </div>

          {activeFlyout && (
            <div
              ref={flyoutRef}
              className="sidebar-flyout"
              style={{ top: Math.max(70, Math.min(activeFlyout.top, window.innerHeight - 280)) }}
              role="region"
              aria-label={
                activeFlyout.kind === 'all'
                  ? 'All Agents Overview'
                  : `${flyoutCategory?.name ?? 'Category'} Agents`
              }
              onMouseEnter={cancelFlyoutClose}
              onMouseLeave={scheduleFlyoutClose}
            >
              {activeFlyout.kind === 'all' ? (
                <>
                  <div className="flyout-header">
                    <Layers size={14} color="#FB923C" />
                    <span>All Agents</span>
                    <span className="count-pill">{agents.length}</span>
                  </div>
                  <p className="flyout-sub">
                    {openAgentIds.length} live session{openAgentIds.length === 1 ? '' : 's'} running
                    in memory.
                  </p>
                  <button
                    type="button"
                    className="btn btn-secondary"
                    style={{ width: '100%', padding: '7px 10px', fontSize: 12 }}
                    onClick={() => {
                      openFlyout(null);
                      onSelectAllAgents();
                    }}
                  >
                    Open Workspace Overview
                  </button>
                  {openAgentIds.length > 0 && (
                    <div className="flyout-list" style={{ marginTop: 8 }}>
                      {agents
                        .filter((a) => openAgentIds.includes(a.id))
                        .map((agent) => (
                          <div key={agent.id} className="flyout-agent-row">
                            <button
                              type="button"
                              className="flyout-agent-btn"
                              onClick={() => {
                                openFlyout(null);
                                onSelectAgent(agent);
                              }}
                            >
                              <span className="status-indicator open" />
                              <span className="flyout-agent-info">
                                <span className="sidebar-agent-name">{agent.name}</span>
                                {agent.shortDescription && (
                                  <span className="sidebar-agent-desc">
                                    {agent.shortDescription}
                                  </span>
                                )}
                              </span>
                            </button>
                            <button
                              type="button"
                              className="exit-agent-btn"
                              title="Exit Agent"
                              aria-label={`Exit Agent ${agent.name}`}
                              onClick={(e) => {
                                e.stopPropagation();
                                onExitAgent(agent.id);
                              }}
                            >
                              <X size={12} />
                            </button>
                          </div>
                        ))}
                    </div>
                  )}
                </>
              ) : flyoutCategory ? (
                <>
                  <div className="flyout-header">
                    {renderCategoryGlyph(flyoutCategory, 15)}
                    <span>{flyoutCategory.name}</span>
                    <span className="count-pill">
                      {(agentsByCategory.get(flyoutCategory.id) ?? []).length}
                    </span>
                  </div>
                  <div className="flyout-host mono">{flyoutCategory.normalizedHost}</div>
                  <div className="flyout-list">
                    {(agentsByCategory.get(flyoutCategory.id) ?? []).length === 0 ? (
                      <div className="flyout-empty">No agents assigned yet.</div>
                    ) : (
                      (agentsByCategory.get(flyoutCategory.id) ?? []).map((agent) => {
                        const isOpen = openAgentIds.includes(agent.id);
                        const isActive = activeAgentId === agent.id;
                        return (
                          <div
                            key={agent.id}
                            className={`flyout-agent-row ${isActive ? 'active' : ''}`}
                          >
                            <button
                              type="button"
                              className="flyout-agent-btn"
                              onClick={() => {
                                openFlyout(null);
                                onSelectAgent(agent);
                              }}
                            >
                              <span className={`status-indicator ${isOpen ? 'open' : 'closed'}`} />
                              <span className="flyout-agent-info">
                                <span className="sidebar-agent-name">{agent.name}</span>
                                {agent.shortDescription && (
                                  <span className="sidebar-agent-desc">
                                    {agent.shortDescription}
                                  </span>
                                )}
                              </span>
                            </button>
                            {isOpen && (
                              <button
                                type="button"
                                className="exit-agent-btn"
                                title="Exit Agent"
                                aria-label={`Exit Agent ${agent.name}`}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  onExitAgent(agent.id);
                                }}
                              >
                                <X size={12} />
                              </button>
                            )}
                          </div>
                        );
                      })
                    )}
                  </div>
                </>
              ) : null}
            </div>
          )}
        </div>
      ) : (
        <>
          <div className="sidebar-section-label">Workspaces</div>

          <button
            type="button"
            className={`all-agents-nav-item ${activeAgentId === null ? 'active' : ''}`}
            data-testid="nav-all-agents"
            onClick={onSelectAllAgents}
          >
            <span className="category-nav-left">
              <Layers size={15} color={activeAgentId === null ? '#FB923C' : '#A1A1AA'} />
              <span className="category-nav-name">All Agents</span>
            </span>
            <span className="count-pill">{agents.length}</span>
          </button>

          <div className="sidebar-section-label" style={{ marginTop: 14 }}>
            Categories
          </div>

          <nav className="sidebar-tree-scroll">
            {categories.map((cat) => {
              const catAgents = agentsByCategory.get(cat.id) ?? [];
              const isCollapsedGroup = Boolean(collapsedCategories[cat.id]);
              return (
                <div key={cat.id} className="sidebar-category-group">
                  <button
                    type="button"
                    className="sidebar-category-heading"
                    data-testid={`category-heading-${cat.id}`}
                    aria-expanded={!isCollapsedGroup}
                    onClick={() => toggleCategoryExpanded(cat.id)}
                  >
                    <span className="category-nav-left">
                      {isCollapsedGroup ? (
                        <ChevronRight size={13} color="var(--text-muted)" />
                      ) : (
                        <ChevronDown size={13} color="var(--text-muted)" />
                      )}
                      <span
                        className="category-dot"
                        style={{ backgroundColor: cat.color || '#F97316' }}
                      />
                      <span className="sidebar-category-title">{cat.name}</span>
                    </span>
                    <span className="count-pill">{catAgents.length}</span>
                  </button>

                  {!isCollapsedGroup && (
                    <div className="sidebar-agent-children">
                      {catAgents.length === 0 ? (
                        <div className="sidebar-empty-cat">Empty category</div>
                      ) : (
                        <DndContext
                          sensors={sensors}
                          collisionDetection={closestCenter}
                          onDragEnd={(evt) => handleCategoryDragEnd(catAgents, evt)}
                        >
                          <SortableContext
                            items={catAgents.map((a) => a.id)}
                            strategy={verticalListSortingStrategy}
                          >
                            {catAgents.map((agent) => (
                              <SidebarAgentRow
                                key={agent.id}
                                agent={agent}
                                isOpen={openAgentIds.includes(agent.id)}
                                isActive={activeAgentId === agent.id}
                                onSelect={onSelectAgent}
                                onManage={onManageAgent}
                                onExit={onExitAgent}
                              />
                            ))}
                          </SortableContext>
                        </DndContext>
                      )}
                    </div>
                  )}
                </div>
              );
            })}
          </nav>

          <div className="sidebar-footer">
            <button
              type="button"
              className="btn btn-ghost"
              data-testid="sidebar-manage-categories"
              style={{ width: '100%', justifyContent: 'flex-start' }}
              onClick={onManageCategories}
            >
              <FolderCog size={15} color="#FB923C" />
              Manage Categories
            </button>
          </div>
        </>
      )}
    </aside>
  );
};
