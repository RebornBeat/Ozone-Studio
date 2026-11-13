/**
 * Deep links — stable hash routes for the operator surfaces that notifications, the status bar and awaiting items point at.
 *
 *   #held-calls     Marketplace → Jurisdiction (held outbound calls + requirements to accept)
 *   #jurisdiction   Marketplace → Jurisdiction (policy, requirements, merge defaults, erasure)
 *   #history        History tab
 *   #devices        Devices tab (pairing + Device keys approval)
 *
 * `openDeepLink(name)` sets the hash (so the link can be copied/bookmarked/reloaded) and switches the tab through the existing navigation bus;
 * `useHashDeepLinks()` (mounted once in ThemeArea) does the same when the page loads with the hash or the hash changes. Other hashes (for
 * example the engine view's own) are left alone. A sub-view a mounted/unmounted destination needs (Marketplace's Jurisdiction tab) travels
 * through `takePendingSubView` / `onSubView`, the same pending-then-subscribe pattern as navigation.ts.
 */
import { useEffect } from "react";
import { navigateTo } from "./navigation";

export interface DeepLink {
  tabId: string;
  /** Sub-view inside the destination tab, when it has one. */
  subView?: string;
}

export const DEEP_LINKS: Record<string, DeepLink> = {
  "held-calls": { tabId: "marketplace", subView: "jurisdiction" },
  jurisdiction: { tabId: "marketplace", subView: "jurisdiction" },
  history: { tabId: "history-view" },
  devices: { tabId: "devices" },
};

type SubViewHandler = (tabId: string, subView: string) => void;
const subHandlers = new Set<SubViewHandler>();
const pendingSub = new Map<string, string>();

/** A mounted destination subscribes to sub-view requests. */
export function onSubView(h: SubViewHandler): () => void {
  subHandlers.add(h);
  return () => subHandlers.delete(h);
}
/** A destination that mounts AFTER the link was followed picks up its sub-view once. */
export function takePendingSubView(tabId: string): string | null {
  const v = pendingSub.get(tabId) ?? null;
  pendingSub.delete(tabId);
  return v;
}

function apply(link: DeepLink): void {
  if (link.subView) {
    pendingSub.set(link.tabId, link.subView);
    subHandlers.forEach((h) => h(link.tabId, link.subView as string));
  }
  navigateTo({ kind: "tab", tabId: link.tabId });
}

/** Follow a deep link by name (sets the hash so the address can be shared or reloaded). Unknown names do nothing and return false. */
export function openDeepLink(name: string): boolean {
  const link = DEEP_LINKS[name];
  if (!link) return false;
  try {
    if (window.location.hash !== `#${name}`) window.location.hash = name;
  } catch {
    /* a host page that forbids hash changes still gets the in-app navigation below */
  }
  apply(link);
  return true;
}

/** Mount once: follow the hash on load and on change. */
export function useHashDeepLinks(): void {
  useEffect(() => {
    const follow = () => {
      const name = window.location.hash.replace(/^#/, "");
      const link = DEEP_LINKS[name];
      if (link) apply(link);
    };
    follow();
    window.addEventListener("hashchange", follow);
    return () => window.removeEventListener("hashchange", follow);
  }, []);
}
