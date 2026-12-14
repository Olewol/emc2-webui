import { z } from "zod";

const savedViewId = z.string().uuid();
const startupView = z.discriminatedUnion("kind", [
  z.object({ kind: z.literal("attention") }),
  z.object({ kind: z.literal("today") }),
  z.object({ kind: z.literal("inbox") }),
  z.object({ kind: z.literal("saved"), id: savedViewId }),
]);
const inboxPreferences = z.object({
  startup: startupView,
  pinned: z.array(savedViewId),
  excludedAccounts: z.array(z.string()),
});
export type InboxPreferences = z.infer<typeof inboxPreferences>;
export type InboxPreferencesChange = (current: InboxPreferences) => Partial<InboxPreferences>;
export const inboxPreferencesKey = "emc2.inbox-preferences.v1";

export function readInboxPreferences(fallback?: InboxPreferences): InboxPreferences {
  try {
    const result = inboxPreferences.safeParse(JSON.parse(localStorage.getItem(inboxPreferencesKey) || "null"));
    if (result.success) return { ...result.data, pinned: [...new Set(result.data.pinned)] };
  } catch { /* Use defaults when storage is unavailable. */ }
  return fallback ?? { startup: { kind: "attention" }, pinned: [], excludedAccounts: [] };
}

export function saveInboxPreferences(value: InboxPreferences) {
  try { localStorage.setItem(inboxPreferencesKey, JSON.stringify(value)); return true; }
  catch { return false; }
}

export function movePinnedView(ids: string[], id: string, direction: -1 | 1) {
  const index = ids.indexOf(id);
  const target = index + direction;
  if (index < 0 || target < 0 || target >= ids.length) return ids;
  const next = [...ids];
  [next[index], next[target]] = [next[target], next[index]];
  return next;
}
