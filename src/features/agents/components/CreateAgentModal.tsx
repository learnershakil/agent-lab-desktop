import React, { useState } from 'react';
import { Image as ImageIcon, Plus, Trash2, X } from 'lucide-react';
import { CATEGORY_COLOR_SWATCHES } from '../../../constants/theme';
import { formatBackendError, pickImageFilePath } from '../../../lib/tauri/commands';
import type { Category, CreateAgentInput, CreateCategoryInput } from '../../../types';

interface CreateAgentModalProps {
  visible: boolean;
  categories: Category[];
  defaultCategoryId?: string | null;
  suggestedIndex: number;
  onClose: () => void;
  onCreateAgent: (input: CreateAgentInput) => Promise<void>;
  onCreateCategory: (input: CreateCategoryInput) => Promise<Category>;
}

export const CreateAgentModal: React.FC<CreateAgentModalProps> = ({
  visible,
  categories,
  defaultCategoryId,
  suggestedIndex,
  onClose,
  onCreateAgent,
  onCreateCategory,
}) => {
  if (!visible) return null;

  return (
    <CreateAgentForm
      key={`create_agent_${suggestedIndex}_${defaultCategoryId ?? 'all'}`}
      categories={categories}
      defaultCategoryId={defaultCategoryId}
      suggestedIndex={suggestedIndex}
      onClose={onClose}
      onCreateAgent={onCreateAgent}
      onCreateCategory={onCreateCategory}
    />
  );
};

const CreateAgentForm: React.FC<Omit<CreateAgentModalProps, 'visible'>> = ({
  categories,
  defaultCategoryId,
  suggestedIndex,
  onClose,
  onCreateAgent,
  onCreateCategory,
}) => {
  const initialCategoryId =
    (defaultCategoryId && categories.some((c) => c.id === defaultCategoryId)
      ? defaultCategoryId
      : categories[0]?.id) || '';

  const [name, setName] = useState(`Agent ${suggestedIndex}`);
  const [shortDescription, setShortDescription] = useState('');
  const [categoryId, setCategoryId] = useState(initialCategoryId);
  const [avatarSourcePath, setAvatarSourcePath] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Inline "+ Create Category" subform state
  const [showInlineCategory, setShowInlineCategory] = useState(false);
  const [newCatName, setNewCatName] = useState('');
  const [newCatUrl, setNewCatUrl] = useState('');
  const [newCatColor, setNewCatColor] = useState<string>(CATEGORY_COLOR_SWATCHES[0]);
  const [creatingCat, setCreatingCat] = useState(false);

  const handlePickAvatar = async () => {
    try {
      const picked = await pickImageFilePath('Choose Agent Avatar');
      if (picked) {
        setAvatarSourcePath(picked);
        setError(null);
      }
    } catch (err) {
      setError(formatBackendError(err));
    }
  };

  const handleCreateInlineCategory = async () => {
    setError(null);
    try {
      setCreatingCat(true);
      const created = await onCreateCategory({
        name: newCatName.trim(),
        homepageUrl: newCatUrl.trim(),
        allowedDomains: [],
        color: newCatColor,
      });
      setCategoryId(created.id);
      setShowInlineCategory(false);
      setNewCatName('');
      setNewCatUrl('');
    } catch (err) {
      setError(formatBackendError(err));
    } finally {
      setCreatingCat(false);
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = name.trim();
    if (!trimmed) {
      setError('Agent name cannot be empty');
      return;
    }
    if (!categoryId) {
      setError('Please select or create a category');
      return;
    }

    try {
      setLoading(true);
      setError(null);
      await onCreateAgent({
        name: trimmed,
        shortDescription: shortDescription.trim() || null,
        avatarSourcePath,
        categoryId,
      });
      onClose();
    } catch (err) {
      setError(formatBackendError(err));
    } finally {
      setLoading(false);
    }
  };

  const selectedCategory = categories.find((c) => c.id === categoryId);

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-label="Create Agent">
      <div className="modal-panel">
        <div className="modal-header">
          <div>
            <h2 className="modal-title">New Agent Profile</h2>
            <p className="modal-subtitle">
              Creates an immutable browser storage partition and opens its category URL.
            </p>
          </div>
          <button
            type="button"
            className="btn btn-ghost btn-icon"
            aria-label="Close"
            onClick={onClose}
            style={{ color: '#FFFFFF', borderColor: 'rgba(255,255,255,0.2)' }}
          >
            <X size={18} />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="modal-body">
          <div className="field-group">
            <span className="field-label">Agent Avatar (Optional)</span>
            <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={handlePickAvatar}
              >
                <ImageIcon size={15} color="#FB923C" />
                {avatarSourcePath ? 'Change Image' : 'Choose Image'}
              </button>
              {avatarSourcePath && (
                <>
                  <span
                    className="mono"
                    style={{
                      fontSize: 11,
                      color: 'var(--text-secondary)',
                      overflow: 'hidden',
                      textOverflow: 'ellipsis',
                      whiteSpace: 'nowrap',
                      maxWidth: 220,
                    }}
                  >
                    {avatarSourcePath.split('/').pop()}
                  </span>
                  <button
                    type="button"
                    className="btn btn-danger btn-icon"
                    aria-label="Remove selected avatar"
                    onClick={() => setAvatarSourcePath(null)}
                  >
                    <Trash2 size={14} />
                  </button>
                </>
              )}
            </div>
          </div>

          <div className="field-group">
            <label className="field-label" htmlFor="create-agent-name">
              Agent Name
            </label>
            <input
              id="create-agent-name"
              className="text-input"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g. Pegu, Work, Research"
              maxLength={40}
              required
              autoFocus
            />
          </div>

          <div className="field-group">
            <label className="field-label" htmlFor="create-agent-desc">
              Short Description (Optional)
            </label>
            <input
              id="create-agent-desc"
              className="text-input"
              value={shortDescription}
              onChange={(e) => setShortDescription(e.target.value)}
              placeholder="e.g. Personal coding and architecture workflows"
              maxLength={80}
            />
          </div>

          <div className="field-group">
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
              <label className="field-label" htmlFor="create-agent-category">
                Category
              </label>
              <button
                type="button"
                className="btn btn-ghost"
                style={{ padding: '4px 10px', fontSize: 11, color: '#FB923C' }}
                onClick={() => setShowInlineCategory((v) => !v)}
              >
                <Plus size={12} />
                {showInlineCategory ? 'Hide New Category' : '+ Create Category'}
              </button>
            </div>

            <select
              id="create-agent-category"
              className="select-input"
              value={categoryId}
              onChange={(e) => setCategoryId(e.target.value)}
              required
            >
              {categories.map((cat) => (
                <option key={cat.id} value={cat.id}>
                  {cat.name} — {cat.homepageUrl}
                </option>
              ))}
            </select>

            {selectedCategory && (
              <span style={{ fontSize: 11, color: 'var(--text-muted)' }}>
                Opens <span className="mono">{selectedCategory.homepageUrl}</span> in an isolated session.
              </span>
            )}
          </div>

          {showInlineCategory && (
            <div
              style={{
                padding: 12,
                borderRadius: 12,
                background: 'var(--surface-elevated)',
                border: '1px solid var(--primary-border)',
                display: 'flex',
                flexDirection: 'column',
                gap: 10,
              }}
            >
              <div style={{ fontSize: 12, fontWeight: 700, color: '#FB923C' }}>
                Quick Create Category
              </div>
              <input
                className="text-input"
                value={newCatName}
                onChange={(e) => setNewCatName(e.target.value)}
                placeholder="Category name (e.g. My Custom AI)"
                maxLength={40}
              />
              <input
                className="text-input"
                value={newCatUrl}
                onChange={(e) => setNewCatUrl(e.target.value)}
                placeholder="Website URL (e.g. https://example-ai.com)"
              />
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between' }}>
                <div style={{ display: 'flex', gap: 6 }}>
                  {CATEGORY_COLOR_SWATCHES.slice(0, 6).map((c) => (
                    <button
                      key={c}
                      type="button"
                      aria-label={`Color ${c}`}
                      onClick={() => setNewCatColor(c)}
                      style={{
                        width: 20,
                        height: 20,
                        borderRadius: 999,
                        backgroundColor: c,
                        border: newCatColor === c ? '2px solid #FFF' : '1px solid transparent',
                        cursor: 'pointer',
                      }}
                    />
                  ))}
                </div>
                <button
                  type="button"
                  className="btn btn-orange"
                  style={{ padding: '6px 12px', fontSize: 12 }}
                  disabled={creatingCat || !newCatName.trim() || !newCatUrl.trim()}
                  onClick={handleCreateInlineCategory}
                >
                  {creatingCat ? 'Adding...' : 'Save Category'}
                </button>
              </div>
            </div>
          )}

          {error && <div className="inline-error">{error}</div>}

          <div className="modal-footer" style={{ padding: '8px 0 0', borderTop: 'none' }}>
            <button type="button" className="btn btn-ghost" onClick={onClose} disabled={loading}>
              Cancel
            </button>
            <button
              type="submit"
              className="btn btn-primary"
              disabled={loading || !name.trim() || !categoryId}
            >
              {loading ? 'Creating...' : 'Create & Open'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
