import type { InboxTab } from "./inbox-tabs";

export type AutoLabelDefinition = {
  accountId: string;
  name: string;
  match: { kind: "filter"; query: string } | { kind: "ai"; prompt: string };
  tab: InboxTab | null;
  except?: string;
};

export type AutoLabel = AutoLabelDefinition & { id: string; revision: string; createdAt: number; paused?: boolean; order?: number };
export type AutoLabelMatch = Pick<AutoLabel, "id" | "tab" | "createdAt" | "order"> & { runId?: string };
export const autoLabelOrder = (a: AutoLabelMatch, b: AutoLabelMatch) =>
  (a.order ?? Number.MAX_SAFE_INTEGER) - (b.order ?? Number.MAX_SAFE_INTEGER) ||
  a.createdAt - b.createdAt || a.id.localeCompare(b.id);
export type AutoLabelRun = { id: string; accountId: string; labelId: string; at: number; count: number; undoneAt?: number };
export type AutoLabelPreview = {
  token: string;
  examined: number;
  matches: { id: string; subject: string }[];
  changes?: { id: string; subject: string; date: number }[];
};

export const autoLabelPreviewLimit = 10;
