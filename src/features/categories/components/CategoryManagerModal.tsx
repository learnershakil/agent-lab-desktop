import React, { useState } from 'react';
import {
  AlertTriangle,
  Check,
  Edit3,
  Globe,
  Plus,
  Shield,
  Trash2,
  X,
} from 'lucide-react';
import { CATEGORY_COLOR_SWATCHES, COMMON_OAUTH_PRESETS } from '../../../constants/theme';
import { formatBackendError } from '../../../lib/tauri/commands';
import type { Category, CreateCategoryInput, UpdateCategoryInput } from '../../../types';

interface CategoryManagerModalProps {
  visible: boolean;
  categories: Category[];
  onClose: () => void;
  onCreateCategory: (input: CreateCategoryInput) => Promise<Category>;
  onUpdateCategory: (input: UpdateCategoryInput) => Promise<Category>;
  onDeleteCategory: (categoryId: string, reassignToCategoryId?: string | null) => Promise<void>;
}

type ManagerView =
  | { kind: 'list' }
  | { kind: 'create' }
  | { kind: 'edit'; category: Category }
  | { kind: 'delete'; category: Category };

export const CategoryManagerModal: React.FC<CategoryManagerModalProps> = ({
  visible,
  categories,
  onClose,
  onCreateCategory,
  onUpdateCategory,
  onDeleteCategory,
}) => {
  const [view, setView] = useState<ManagerView>({ kind: 'list' });
  const [name, setName] = useState('');
  const [homepageUrl, setHomepageUrl] = useState('');
  const [color, setColor] = useState<string>(CATEGORY_COLOR_SWATCHES[0]);
  const [allowedDomains, setAllowedDomains] = useState<string[]>([]);
  const [domainDraft, setDomainDraft] = useState('');
  const [reassignTargetId, setReassignTargetId] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!visible) return null;

  const openCreate = () => {
    setName('');
    setHomepageUrl('');
    setColor(CATEGORY_COLOR_SWATCHES[0]);
    setAllowedDomains([]);
    setDomainDraft('');
    setError(null);
    setView({ kind: 'create' });
  };

  const openEdit = (category: Category) => {
    setName(category.name);
    setHomepageUrl(category.homepageUrl);
    setColor(category.color || CATEGORY_COLOR_SWATCHES[0]);
    setAllowedDomains(category.allowedDomains);
    setDomainDraft('');
    setError(null);
    setView({ kind: 'edit', category });
  };

  const openDelete = (category: Category) => {
    const fallbackTarget = categories.find((c) => c.id !== category.id)?.id || '';
    setReassignTargetId(fallbackTarget);
    setError(null);
    setView({ kind: 'delete', category });
  };

  const addDomainTag = (raw: string) => {
    const clean = raw.trim().toLowerCase();
    if (!clean) return;
    if (!allowedDomains.includes(clean)) {
      setAllowedDomains((prev) => [...prev, clean]);
    }
    setDomainDraft('');
  };

  const toggleOAuthPreset = (domains: readonly string[]) => {
    setAllowedDomains((prev) => {
      const allPresent = domains.every((d) => prev.includes(d));
      if (allPresent) {
        return prev.filter((d) => !domains.includes(d));
      }
      const next = [...prev];
      for (const d of domains) {
        if (!next.includes(d)) next.push(d);
      }
      return next;
    });
  };

  const handleSaveForm = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);

    const pendingDomains = domainDraft.trim()
      ? Array.from(new Set([...allowedDomains, domainDraft.trim().toLowerCase()]))
      : allowedDomains;

    try {
      setBusy(true);
      if (view.kind === 'create') {
        await onCreateCategory({
          name: name.trim(),
          homepageUrl: homepageUrl.trim(),
          allowedDomains: pendingDomains,
          color,
        });
      } else if (view.kind === 'edit') {
        await onUpdateCategory({
          id: view.category.id,
          name: name.trim(),
          homepageUrl: homepageUrl.trim(),
          allowedDomains: pendingDomains,
          color,
        });
      }
      setView({ kind: 'list' });
    } catch (err) {
      setError(formatBackendError(err));
    } finally {
      setBusy(false);
    }
  };

  const handleConfirmDelete = async () => {
    if (view.kind !== 'delete') return;
    const cat = view.category;
    setError(null);

    try {
      setBusy(true);
      await onDeleteCategory(cat.id, cat.agentCount > 0 ? reassignTargetId : null);
      setView({ kind: 'list' });
    } catch (err) {
      setError(formatBackendError(err));
    } finally {
      setBusy(false);
    }
  };

  const renderForm = (mode: 'create' | 'edit') => (
    <form onSubmit={handleSaveForm} className="modal-body">
      <div className="field-group">
        <label className="field-label" htmlFor="cat-name-input">
          Category Name
        </label>
        <input
          id="cat-name-input"
          className="text-input"
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder="e.g. Claude, Perplexity, Local LLM"
          maxLength={40}
          required
          autoFocus
        />
      </div>

      <div className="field-group">
        <label className="field-label" htmlFor="cat-url-input">
          Website URL
        </label>
        <input
          id="cat-url-input"
          className="text-input"
          value={homepageUrl}
          onChange={(e) => setHomepageUrl(e.target.value)}
          placeholder="https://example-ai.com"
          required
        />
      </div>

      <div className="field-group">
        <span className="field-label">Display Color</span>
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
          {CATEGORY_COLOR_SWATCHES.map((swatch) => (
            <button
              key={swatch}
              type="button"
              aria-label={`Select color ${swatch}`}
              onClick={() => setColor(swatch)}
              style={{
                width: 28,
                height: 28,
                borderRadius: 999,
                backgroundColor: swatch,
                border: color === swatch ? '2px solid #FFFFFF' : '1px solid rgba(255,255,255,0.2)',
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'center',
                cursor: 'pointer',
              }}
            >
              {color === swatch && <Check size={14} color="#0A0A0D" strokeWidth={3} />}
            </button>
          ))}
        </div>
      </div>

      <div className="field-group">
        <span className="field-label">Trusted Authentication & Redirect Domains</span>
        <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginBottom: 4 }}>
          {COMMON_OAUTH_PRESETS.map((preset) => {
            const active = preset.domains.every((d) => allowedDomains.includes(d));
            return (
              <button
                key={preset.label}
                type="button"
                className="btn"
                style={{
                  padding: '4px 10px',
                  fontSize: 11,
                  background: active ? 'var(--primary-bg)' : 'var(--surface-elevated)',
                  borderColor: active ? 'var(--primary)' : 'var(--border)',
                  color: active ? 'var(--primary-light)' : 'var(--text-secondary)',
                }}
                onClick={() => toggleOAuthPreset(preset.domains)}
              >
                <Shield size={11} />
                {preset.label}
              </button>
            );
          })}
        </div>

        <div style={{ display: 'flex', gap: 8 }}>
          <input
            className="text-input"
            value={domainDraft}
            onChange={(e) => setDomainDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                addDomainTag(domainDraft);
              }
            }}
            placeholder="Add domain (e.g. auth.example.com)"
          />
          <button
            type="button"
            className="btn btn-secondary"
            onClick={() => addDomainTag(domainDraft)}
          >
            Add
          </button>
        </div>

        {allowedDomains.length > 0 && (
          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginTop: 4 }}>
            {allowedDomains.map((dom) => (
              <span
                key={dom}
                className="category-badge mono"
                style={{ padding: '4px 8px', gap: 6 }}
              >
                {dom}
                <button
                  type="button"
                  aria-label={`Remove ${dom}`}
                  onClick={() =>
                    setAllowedDomains((prev) => prev.filter((item) => item !== dom))
                  }
                  style={{
                    background: 'transparent',
                    border: 'none',
                    color: 'var(--text-muted)',
                    cursor: 'pointer',
                    padding: 0,
                    display: 'inline-flex',
                  }}
                >
                  <X size={12} />
                </button>
              </span>
            ))}
          </div>
        )}
      </div>

      {error && <div className="inline-error">{error}</div>}

      <div className="modal-footer" style={{ padding: '12px 0 0', borderTop: 'none' }}>
        <button
          type="button"
          className="btn btn-ghost"
          onClick={() => setView({ kind: 'list' })}
          disabled={busy}
        >
          Back
        </button>
        <button type="submit" className="btn btn-primary" disabled={busy}>
          {busy ? 'Saving...' : mode === 'create' ? 'Create Category' : 'Save Changes'}
        </button>
      </div>
    </form>
  );

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Manage Categories">
      <div className="modal-panel wide">
        <div className="modal-header">
          <div>
            <h2 className="modal-title">
              {view.kind === 'list' && 'Category Manager'}
              {view.kind === 'create' && 'Create Category'}
              {view.kind === 'edit' && `Edit ${view.category.name}`}
              {view.kind === 'delete' && `Delete ${view.category.name}`}
            </h2>
            <p className="modal-subtitle">
              Map AI services and custom websites to isolated agent profiles.
            </p>
          </div>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            aria-label="Close Category Manager"
            onClick={onClose}
            style={{ color: '#FFFFFF', borderColor: 'rgba(255,255,255,0.2)' }}
          >
            <X size={18} />
          </button>
        </div>

        {view.kind === 'list' && (
          <>
            <div className="modal-body">
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center' }}>
                <span style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                  {categories.length} configured {categories.length === 1 ? 'category' : 'categories'}
                </span>
                <button type="button" className="btn btn-primary" onClick={openCreate}>
                  <Plus size={15} />
                  New Category
                </button>
              </div>

              <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
                {categories.map((cat) => (
                  <div
                    key={cat.id}
                    style={{
                      display: 'flex',
                      alignItems: 'center',
                      justifyContent: 'space-between',
                      gap: 12,
                      padding: '12px 14px',
                      borderRadius: 12,
                      background: 'var(--surface-elevated)',
                      border: '1px solid var(--border)',
                    }}
                  >
                    <div style={{ minWidth: 0, flex: 1 }}>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                        <span
                          className="category-dot"
                          style={{ backgroundColor: cat.color || '#F97316' }}
                        />
                        <span style={{ fontWeight: 700, fontSize: 14 }}>{cat.name}</span>
                        <span className="count-pill">
                          {cat.agentCount} {cat.agentCount === 1 ? 'agent' : 'agents'}
                        </span>
                      </div>
                      <div
                        className="mono"
                        style={{
                          fontSize: 12,
                          color: 'var(--text-secondary)',
                          marginTop: 4,
                          overflow: 'hidden',
                          textOverflow: 'ellipsis',
                          whiteSpace: 'nowrap',
                        }}
                      >
                        <Globe size={11} style={{ verticalAlign: 'middle', marginRight: 5 }} />
                        {cat.homepageUrl}
                      </div>
                      {cat.allowedDomains.length > 0 && (
                        <div style={{ fontSize: 11, color: 'var(--text-muted)', marginTop: 3 }}>
                          Trusted auth: {cat.allowedDomains.join(', ')}
                        </div>
                      )}
                    </div>

                    <div style={{ display: 'flex', gap: 6 }}>
                      <button
                        type="button"
                        className="btn btn-ghost btn-icon"
                        title={`Edit ${cat.name}`}
                        aria-label={`Edit ${cat.name}`}
                        onClick={() => openEdit(cat)}
                      >
                        <Edit3 size={15} />
                      </button>
                      <button
                        type="button"
                        className="btn btn-danger btn-icon"
                        title={`Delete ${cat.name}`}
                        aria-label={`Delete ${cat.name}`}
                        onClick={() => openDelete(cat)}
                      >
                        <Trash2 size={15} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </div>

            <div className="modal-footer">
              <button type="button" className="btn btn-ghost" onClick={onClose}>
                Done
              </button>
            </div>
          </>
        )}

        {(view.kind === 'create' || view.kind === 'edit') && renderForm(view.kind)}

        {view.kind === 'delete' && (
          <div className="modal-body">
            <div className="inline-warning">
              <AlertTriangle size={18} />
              <div>
                {view.category.agentCount > 0 ? (
                  <>
                    <strong>{view.category.name}</strong> has{' '}
                    <strong>{view.category.agentCount}</strong> assigned agent(s). Select a target
                    category to reassign them safely (their browser sessions remain untouched).
                  </>
                ) : (
                  <>
                    Delete empty category <strong>{view.category.name}</strong>? This cannot be
                    undone.
                  </>
                )}
              </div>
            </div>

            {view.category.agentCount > 0 && (
              <div className="field-group">
                <label className="field-label" htmlFor="reassign-cat-select">
                  Reassign Agents To
                </label>
                {categories.filter((c) => c.id !== view.category.id).length === 0 ? (
                  <div className="inline-error">
                    Create another category first before deleting the only remaining category.
                  </div>
                ) : (
                  <select
                    id="reassign-cat-select"
                    className="select-input"
                    value={reassignTargetId}
                    onChange={(e) => setReassignTargetId(e.target.value)}
                  >
                    {categories
                      .filter((c) => c.id !== view.category.id)
                      .map((c) => (
                        <option key={c.id} value={c.id}>
                          {c.name} ({c.normalizedHost})
                        </option>
                      ))}
                  </select>
                )}
              </div>
            )}

            {error && <div className="inline-error">{error}</div>}

            <div className="modal-footer" style={{ padding: '12px 0 0', borderTop: 'none' }}>
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => setView({ kind: 'list' })}
                disabled={busy}
              >
                Cancel
              </button>
              <button
                type="button"
                className="btn btn-danger-solid"
                disabled={
                  busy || (view.category.agentCount > 0 && !reassignTargetId)
                }
                onClick={handleConfirmDelete}
              >
                {busy
                  ? 'Deleting...'
                  : view.category.agentCount > 0
                    ? `Reassign & Delete ${view.category.name}`
                    : `Delete ${view.category.name}`}
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
