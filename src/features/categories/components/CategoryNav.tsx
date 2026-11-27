import React from 'react';
import { FolderCog, Globe, Layers } from 'lucide-react';
import type { Category } from '../../../types';

interface CategoryNavProps {
  categories: Category[];
  totalAgentCount: number;
  selectedCategoryId: string | null;
  onSelectCategory: (categoryId: string | null) => void;
  onManageCategories: () => void;
}

export const CategoryNav: React.FC<CategoryNavProps> = ({
  categories,
  totalAgentCount,
  selectedCategoryId,
  onSelectCategory,
  onManageCategories,
}) => {
  return (
    <aside className="category-sidebar" aria-label="Category Navigation">
      <div className="sidebar-section-label">Workspaces</div>

      <nav className="category-nav-list">
        <button
          type="button"
          className={`category-nav-item ${selectedCategoryId === null ? 'active' : ''}`}
          onClick={() => onSelectCategory(null)}
        >
          <span className="category-nav-left">
            <Layers size={15} color={selectedCategoryId === null ? '#FB923C' : '#A1A1AA'} />
            <span className="category-nav-text">
              <span className="category-nav-name" style={{ display: 'block' }}>
                All Agents
              </span>
              <span className="category-nav-host" style={{ display: 'block' }}>
                Canonical sequence
              </span>
            </span>
          </span>
          <span className="count-pill">{totalAgentCount}</span>
        </button>

        <div className="sidebar-section-label" style={{ marginTop: 14 }}>
          Categories
        </div>

        {categories.map((cat) => {
          const isActive = selectedCategoryId === cat.id;
          return (
            <button
              key={cat.id}
              type="button"
              className={`category-nav-item ${isActive ? 'active' : ''}`}
              onClick={() => onSelectCategory(cat.id)}
              data-testid={`category-nav-${cat.id}`}
            >
              <span className="category-nav-left">
                <span
                  className="category-dot"
                  style={{ backgroundColor: cat.color || '#F97316' }}
                />
                <span className="category-nav-text">
                  <span className="category-nav-name" style={{ display: 'block' }}>
                    {cat.name}
                  </span>
                  <span className="category-nav-host" style={{ display: 'block' }}>
                    <Globe size={10} style={{ verticalAlign: 'middle', marginRight: 4 }} />
                    {cat.normalizedHost}
                  </span>
                </span>
              </span>
              <span className="count-pill">{cat.agentCount}</span>
            </button>
          );
        })}
      </nav>

      <div className="sidebar-footer">
        <button
          type="button"
          className="btn btn-ghost"
          style={{ width: '100%', justifyContent: 'flex-start' }}
          onClick={onManageCategories}
        >
          <FolderCog size={15} color="#FB923C" />
          Manage Categories
        </button>
      </div>
    </aside>
  );
};
