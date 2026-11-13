/**
 * EngineIconButton — the small icon that opens the engine section from the Meta pane (header, transcript entries, I-Loop block).
 * Accessible by construction: a native <button> (keyboard: Tab, Enter/Space), an aria-label, a native tooltip (title), a visible focus ring
 * (App.css .meta-engine-btn). The Meta pane stays where it is — the engine opens in the main area beside it; this only sets the shared
 * engine navigation state (engineNav.ts) and switches the tab.
 */
import React from 'react';
import { GitBranch } from 'lucide-react';

export const EngineIconButton: React.FC<{
  label: string;
  onOpen: () => void;
  size?: number;
}> = ({ label, onOpen, size = 14 }) => (
  <button type="button" className="meta-engine-btn" aria-label={label} title={label} onClick={(e) => { e.stopPropagation(); onOpen(); }}>
    <GitBranch size={size} aria-hidden="true" />
  </button>
);

export default EngineIconButton;
