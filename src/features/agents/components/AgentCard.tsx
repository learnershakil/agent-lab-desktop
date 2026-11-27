import React, { useMemo } from 'react';
import { useSortable } from '@dnd-kit/sortable';
import { CSS } from '@dnd-kit/utilities';
import { ExternalLink, GripVertical, MoreVertical, Timer } from 'lucide-react';
import { getAvatarColor } from '../../../constants/theme';
import { useLongPressTimer } from '../../../hooks/useLongPressTimer';
import type { AgentProfile, Category } from '../../../types';
import { formatLastActive, getInitials } from '../../../utils/formatting';

interface AgentCardProps {
  agent: AgentProfile;
  category: Category | undefined;
  isOpen: boolean;
  onOpen: (agent: AgentProfile) => void;
  onManage: (agent: AgentProfile) => void;
}

export const AgentCard: React.FC<AgentCardProps> = ({
  agent,
  category,
  isOpen,
  onOpen,
  onManage,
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
    onShortClick: () => onOpen(agent),
    onLongPressComplete: () => onManage(agent),
  });

  const avatarColor = useMemo(() => getAvatarColor(agent.id), [agent.id]);
  const initials = useMemo(() => getInitials(agent.name), [agent.name]);

  const style: React.CSSProperties = {
    transform: CSS.Transform.toString(transform),
    transition,
  };

  const subtitle = agent.shortDescription?.trim()
    ? agent.shortDescription.trim()
    : formatLastActive(agent.lastOpenedAt);

  return (
    <div
      ref={setNodeRef}
      style={style}
      className={`agent-card ${isPressing ? 'pressing' : ''} ${isDragging ? 'dragging' : ''}`}
      data-testid={`agent-card-${agent.id}`}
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
        className="drag-handle"
        aria-label={`Reorder ${agent.name}`}
        title="Drag to reorder"
        {...attributes}
        {...listeners}
      >
        <GripVertical size={16} />
      </button>

      <div
        className="agent-card-main"
        role="button"
        tabIndex={0}
        aria-label={`Open ${agent.name}. Hold 3 seconds or right-click to manage.`}
        onKeyDown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            onOpen(agent);
          } else if ((e.shiftKey && e.key === 'F10') || e.key === 'ContextMenu') {
            e.preventDefault();
            onManage(agent);
          }
        }}
        {...handlers}
      >
        {agent.avatarUrl ? (
          <img src={agent.avatarUrl} alt={agent.name} className="agent-avatar-img" />
        ) : (
          <div
            className="agent-avatar-initials"
            style={{
              backgroundColor: avatarColor.bg,
              color: avatarColor.text,
              borderColor: avatarColor.border,
            }}
          >
            {initials}
          </div>
        )}

        <div className="agent-meta">
          <div className="agent-name-row">
            <span className="agent-name">{agent.name}</span>
            {category && (
              <span className="category-badge">
                <span
                  className="category-dot"
                  style={{ backgroundColor: category.color || '#F97316' }}
                />
                {category.name}
              </span>
            )}
            {isOpen && <span className="open-badge">Open</span>}
          </div>

          <div className="agent-desc-row">
            <span className="agent-desc-text">{subtitle}</span>
            {category && (
              <span className="agent-domain-chip">{category.normalizedHost}</span>
            )}
          </div>
        </div>
      </div>

      <div className="agent-card-actions">
        {isPressing ? (
          <span className="hold-status-pill">
            <Timer size={12} style={{ verticalAlign: 'middle', marginRight: 4 }} />
            Holding 3s...
          </span>
        ) : (
          <>
            <button
              type="button"
              className="btn btn-ghost btn-icon"
              title={`Open ${agent.name}`}
              aria-label={`Launch ${agent.name}`}
              onClick={() => onOpen(agent)}
            >
              <ExternalLink size={15} />
            </button>
            <button
              type="button"
              className="btn btn-ghost btn-icon"
              title={`Manage ${agent.name}`}
              aria-label={`Manage ${agent.name}`}
              onClick={() => onManage(agent)}
            >
              <MoreVertical size={15} />
            </button>
          </>
        )}
      </div>
    </div>
  );
};
