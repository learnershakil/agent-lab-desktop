import React, { useState } from 'react';
import {
  ChevronRight,
  Edit3,
  FolderCog,
  Image as ImageIcon,
  Layers,
  RefreshCw,
  Trash2,
  X,
} from 'lucide-react';
import { getAvatarColor } from '../../../constants/theme';
import { formatBackendError, pickImageFilePath } from '../../../lib/tauri/commands';
import type { AgentProfile, Category, UpdateAgentInput } from '../../../types';
import { getInitials } from '../../../utils/formatting';

interface AgentManagementModalProps {
  visible: boolean;
  agent: AgentProfile | null;
  categories: Category[];
  isOpenInBrowser: boolean;
  onClose: () => void;
  onUpdateAgent: (input: UpdateAgentInput) => Promise<void>;
  onClearBrowserData: (agentId: string) => Promise<void>;
  onDeleteAgent: (agentId: string) => Promise<void>;
  onOpenCategoryManager: () => void;
}

type ManagementView =
  | 'menu'
  | 'edit'
  | 'change_category'
  | 'confirm_clear'
  | 'confirm_delete';

export const AgentManagementModal: React.FC<AgentManagementModalProps> = ({
  visible,
  agent,
  categories,
  isOpenInBrowser,
  onClose,
  onUpdateAgent,
  onClearBrowserData,
  onDeleteAgent,
  onOpenCategoryManager,
}) => {
  if (!visible || !agent) return null;

  return (
    <ManagementContent
      key={agent.id}
      agent={agent}
      categories={categories}
      isOpenInBrowser={isOpenInBrowser}
      onClose={onClose}
      onUpdateAgent={onUpdateAgent}
      onClearBrowserData={onClearBrowserData}
      onDeleteAgent={onDeleteAgent}
      onOpenCategoryManager={onOpenCategoryManager}
    />
  );
};

const ManagementContent: React.FC<Omit<AgentManagementModalProps, 'visible' | 'agent'> & { agent: AgentProfile }> = ({
  agent,
  categories,
  isOpenInBrowser,
  onClose,
  onUpdateAgent,
  onClearBrowserData,
  onDeleteAgent,
  onOpenCategoryManager,
}) => {
  const [view, setView] = useState<ManagementView>('menu');
  const [name, setName] = useState(agent.name);
  const [shortDescription, setShortDescription] = useState(agent.shortDescription || '');
  const [categoryId, setCategoryId] = useState(agent.categoryId);
  const [avatarAction, setAvatarAction] = useState<string | undefined>(undefined);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const avatarColor = getAvatarColor(agent.id);
  const currentCategory = categories.find((c) => c.id === agent.categoryId);

  const handlePickAvatar = async () => {
    try {
      const picked = await pickImageFilePath('Select Agent Avatar');
      if (picked) {
        setAvatarAction(picked);
      }
    } catch (err) {
      setError(formatBackendError(err));
    }
  };

  const handleSaveEdit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) {
      setError('Agent name cannot be empty');
      return;
    }
    try {
      setBusy(true);
      setError(null);
      await onUpdateAgent({
        id: agent.id,
        name: name.trim(),
        shortDescription: shortDescription.trim(),
        avatarSourcePath: avatarAction,
        categoryId,
      });
      onClose();
    } catch (err) {
      setError(formatBackendError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleChangeCategory = async (targetCategoryId: string) => {
    if (targetCategoryId === agent.categoryId) {
      onClose();
      return;
    }
    try {
      setBusy(true);
      setError(null);
      await onUpdateAgent({
        id: agent.id,
        categoryId: targetCategoryId,
      });
      onClose();
    } catch (err) {
      setError(formatBackendError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDestructive = async (fn: () => Promise<void>) => {
    try {
      setBusy(true);
      setError(null);
      await fn();
      onClose();
    } catch (err) {
      setError(formatBackendError(err));
    } finally {
      setBusy(false);
    }
  };

  const avatarRemoved = avatarAction === '';

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label={`Manage ${agent.name}`}>
      <div className="modal-panel">
        <div className="modal-header plain">
          <div style={{ display: 'flex', alignItems: 'center', gap: 12, minWidth: 0 }}>
            {agent.avatarUrl && !avatarRemoved ? (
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
                {getInitials(agent.name)}
              </div>
            )}
            <div style={{ minWidth: 0 }}>
              <h2 className="modal-title" style={{ whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>
                {agent.name}
              </h2>
              <p className="modal-subtitle mono" style={{ color: 'var(--text-muted)' }}>
                {currentCategory?.name ?? 'Unknown Category'} • {agent.storageKey}
              </p>
            </div>
          </div>

          <button
            type="button"
            className="btn btn-ghost btn-icon"
            aria-label="Close"
            onClick={onClose}
            disabled={busy}
          >
            <X size={18} />
          </button>
        </div>

        {view === 'menu' && (
          <div className="modal-body">
            <button
              type="button"
              className="menu-action-btn"
              onClick={() => {
                setError(null);
                setView('edit');
              }}
            >
              <span className="menu-action-icon" style={{ background: 'var(--primary-bg)', color: 'var(--primary-light)' }}>
                <Edit3 size={18} />
              </span>
              <span style={{ flex: 1 }}>
                <strong style={{ display: 'block', fontSize: 14 }}>Edit Agent</strong>
                <span style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                  Update name, description, avatar, or category. Keeps login session.
                </span>
              </span>
              <ChevronRight size={16} color="var(--text-muted)" />
            </button>

            <button
              type="button"
              className="menu-action-btn"
              onClick={() => {
                setError(null);
                setView('change_category');
              }}
            >
              <span className="menu-action-icon" style={{ background: 'rgba(59,130,246,0.14)', color: '#60a5fa' }}>
                <Layers size={18} />
              </span>
              <span style={{ flex: 1 }}>
                <strong style={{ display: 'block', fontSize: 14 }}>Change Category</strong>
                <span style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                  Switch website destination while preserving cookies & storage.
                </span>
              </span>
              <ChevronRight size={16} color="var(--text-muted)" />
            </button>

            <button
              type="button"
              className="menu-action-btn"
              onClick={() => {
                setError(null);
                setView('confirm_clear');
              }}
            >
              <span className="menu-action-icon" style={{ background: 'rgba(245,158,11,0.14)', color: '#fbbf24' }}>
                <RefreshCw size={18} />
              </span>
              <span style={{ flex: 1 }}>
                <strong style={{ display: 'block', fontSize: 14, color: '#fbbf24' }}>
                  Clear Browser Data
                </strong>
                <span style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                  Wipes cookies, localStorage, IndexedDB, and cache for this agent only.
                </span>
              </span>
              <ChevronRight size={16} color="var(--text-muted)" />
            </button>

            <button
              type="button"
              className="menu-action-btn"
              onClick={() => {
                setError(null);
                setView('confirm_delete');
              }}
            >
              <span className="menu-action-icon" style={{ background: 'rgba(239,68,68,0.14)', color: '#f87171' }}>
                <Trash2 size={18} />
              </span>
              <span style={{ flex: 1 }}>
                <strong style={{ display: 'block', fontSize: 14, color: '#f87171' }}>
                  Delete Agent
                </strong>
                <span style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                  Closes browser, deletes profile storage directory and agent metadata.
                </span>
              </span>
              <ChevronRight size={16} color="var(--text-muted)" />
            </button>

            <button
              type="button"
              className="menu-action-btn"
              onClick={() => {
                onClose();
                onOpenCategoryManager();
              }}
            >
              <span className="menu-action-icon" style={{ background: 'rgba(255,255,255,0.08)', color: '#e4e4e7' }}>
                <FolderCog size={18} />
              </span>
              <span style={{ flex: 1 }}>
                <strong style={{ display: 'block', fontSize: 14 }}>
                  Manage Categories / Create Category
                </strong>
                <span style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                  Edit category URLs, add custom AI providers, or configure auth domains.
                </span>
              </span>
              <ChevronRight size={16} color="var(--text-muted)" />
            </button>
          </div>
        )}

        {view === 'edit' && (
          <form onSubmit={handleSaveEdit} className="modal-body">
            <div className="field-group">
              <span className="field-label">Avatar</span>
              <div style={{ display: 'flex', gap: 10, alignItems: 'center' }}>
                <button type="button" className="btn btn-secondary" onClick={handlePickAvatar}>
                  <ImageIcon size={14} color="#FB923C" />
                  Choose New Avatar
                </button>
                {(agent.avatarUrl || (avatarAction && avatarAction !== '')) && !avatarRemoved && (
                  <button
                    type="button"
                    className="btn btn-danger"
                    onClick={() => setAvatarAction('')}
                  >
                    Remove Avatar
                  </button>
                )}
                {avatarAction && avatarAction !== '' && (
                  <span className="mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                    {avatarAction.split('/').pop()}
                  </span>
                )}
              </div>
            </div>

            <div className="field-group">
              <label className="field-label" htmlFor="edit-agent-name">
                Agent Name
              </label>
              <input
                id="edit-agent-name"
                className="text-input"
                value={name}
                onChange={(e) => setName(e.target.value)}
                maxLength={40}
                required
              />
            </div>

            <div className="field-group">
              <label className="field-label" htmlFor="edit-agent-desc">
                Short Description
              </label>
              <input
                id="edit-agent-desc"
                className="text-input"
                value={shortDescription}
                onChange={(e) => setShortDescription(e.target.value)}
                maxLength={80}
              />
            </div>

            <div className="field-group">
              <label className="field-label" htmlFor="edit-agent-cat">
                Category
              </label>
              <select
                id="edit-agent-cat"
                className="select-input"
                value={categoryId}
                onChange={(e) => setCategoryId(e.target.value)}
              >
                {categories.map((cat) => (
                  <option key={cat.id} value={cat.id}>
                    {cat.name} ({cat.normalizedHost})
                  </option>
                ))}
              </select>
            </div>

            {error && <div className="inline-error">{error}</div>}

            <div className="modal-footer" style={{ padding: '8px 0 0', borderTop: 'none' }}>
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => setView('menu')}
                disabled={busy}
              >
                Back
              </button>
              <button type="submit" className="btn btn-primary" disabled={busy || !name.trim()}>
                {busy ? 'Saving...' : 'Save Changes'}
              </button>
            </div>
          </form>
        )}

        {view === 'change_category' && (
          <div className="modal-body">
            {isOpenInBrowser && (
              <div className="inline-warning">
                <span>
                  This agent window is currently open. Changing its category preserves your active
                  session and offers a reload prompt inside the browser toolbar.
                </span>
              </div>
            )}

            <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              {categories.map((cat) => {
                const isCurrent = cat.id === agent.categoryId;
                return (
                  <button
                    key={cat.id}
                    type="button"
                    className="menu-action-btn"
                    style={{
                      borderColor: isCurrent ? 'var(--primary)' : undefined,
                      background: isCurrent ? 'var(--primary-bg)' : undefined,
                    }}
                    disabled={busy}
                    onClick={() => handleChangeCategory(cat.id)}
                  >
                    <span
                      className="category-dot"
                      style={{ backgroundColor: cat.color || '#F97316', width: 12, height: 12 }}
                    />
                    <span style={{ flex: 1 }}>
                      <strong style={{ display: 'block', fontSize: 13 }}>{cat.name}</strong>
                      <span className="mono" style={{ fontSize: 11, color: 'var(--text-secondary)' }}>
                        {cat.homepageUrl}
                      </span>
                    </span>
                    {isCurrent && (
                      <span className="count-pill" style={{ color: '#FB923C' }}>
                        Current
                      </span>
                    )}
                  </button>
                );
              })}
            </div>

            {error && <div className="inline-error">{error}</div>}

            <div className="modal-footer" style={{ padding: '8px 0 0', borderTop: 'none' }}>
              <button type="button" className="btn btn-ghost" onClick={() => setView('menu')}>
                Back
              </button>
            </div>
          </div>
        )}

        {view === 'confirm_clear' && (
          <div className="modal-body">
            <div className="inline-warning">
              <span>
                This will close any open browser window for <strong>{agent.name}</strong> and
                permanently erase its cookies, localStorage, IndexedDB, and cache. Your agent
                card and other agents remain untouched.
              </span>
            </div>

            {error && <div className="inline-error">{error}</div>}

            <div className="modal-footer" style={{ padding: '8px 0 0', borderTop: 'none' }}>
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => setView('menu')}
                disabled={busy}
              >
                Cancel
              </button>
              <button
                type="button"
                className="btn btn-warning"
                disabled={busy}
                onClick={() => handleDestructive(() => onClearBrowserData(agent.id))}
              >
                {busy ? 'Clearing...' : 'Clear Browser Data'}
              </button>
            </div>
          </div>
        )}

        {view === 'confirm_delete' && (
          <div className="modal-body">
            <div className="inline-error">
              <span>
                Permanently delete <strong>{agent.name}</strong>? Its browser window, isolated
                storage directory, and metadata will be removed immediately.
              </span>
            </div>

            {error && <div className="inline-error">{error}</div>}

            <div className="modal-footer" style={{ padding: '8px 0 0', borderTop: 'none' }}>
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => setView('menu')}
                disabled={busy}
              >
                Cancel
              </button>
              <button
                type="button"
                className="btn btn-danger-solid"
                disabled={busy}
                onClick={() => handleDestructive(() => onDeleteAgent(agent.id))}
              >
                {busy ? 'Deleting...' : 'Delete Agent'}
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
