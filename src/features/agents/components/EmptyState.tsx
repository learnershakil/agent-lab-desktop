import React from 'react';
import { Cpu, Layers, Plus, ShieldCheck, ArrowUpDown } from 'lucide-react';

interface EmptyStateProps {
  categoryName?: string;
  onCreateAgent: () => void;
}

export const EmptyState: React.FC<EmptyStateProps> = ({ categoryName, onCreateAgent }) => {
  return (
    <div className="state-card">
      <div className="empty-icon-badge">
        <Cpu size={30} />
      </div>
      <div>
        <h2 style={{ margin: 0, fontSize: 19, fontWeight: 800 }}>
          {categoryName ? `No Agents in ${categoryName}` : 'No Agents Yet'}
        </h2>
        <p style={{ margin: '6px 0 0', fontSize: 13, color: 'var(--text-secondary)', lineHeight: 1.5 }}>
          {categoryName
            ? `Create an isolated agent assigned to ${categoryName}, or switch to All Agents.`
            : 'Create dedicated agent profiles with independent cookies, localStorage, and IndexedDB sessions.'}
        </p>
      </div>

      {!categoryName && (
        <div className="feature-checklist">
          <div className="feature-checklist-item">
            <ShieldCheck size={15} color="#F97316" />
            <span>Each agent runs in its own isolated WebKitGTK storage directory</span>
          </div>
          <div className="feature-checklist-item">
            <Layers size={15} color="#F97316" />
            <span>Categories map agents to Gemini, ChatGPT, Muse, or custom AI sites</span>
          </div>
          <div className="feature-checklist-item">
            <ArrowUpDown size={15} color="#F97316" />
            <span>Drag-and-drop to reorder, hold 3s or right-click any card to manage</span>
          </div>
        </div>
      )}

      <button type="button" className="btn btn-primary" onClick={onCreateAgent}>
        <Plus size={16} />
        {categoryName ? `Create ${categoryName} Agent` : 'Create First Agent'}
      </button>
    </div>
  );
};
