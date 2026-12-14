export const historyFolders = ["sent", "archive"] as const;
export type HistoryFolder = typeof historyFolders[number];
export type HistoryImportStatus = "idle" | "running" | "stopped" | "complete" | "unavailable" | "failed";
export type HistoryImportProgress = {
  accountId: string;
  folder: HistoryFolder;
  label: "Sent" | "Archive" | "All Mail";
  status: HistoryImportStatus;
  examined: number;
  imported: number;
  skippedOversized?: number;
  updatedAt?: number;
  explanation?: string;
};
export type HistoryImportAction = "start" | "stop" | "resume";
export type HistoryImportActionResponse = { progress: HistoryImportProgress };

export function historyImportUnsupported(provider: string): string | undefined {
  if (provider === "microsoft") return "History import isn’t available for Outlook and Microsoft 365 accounts.";
}

export function historyFolderLabel(folder: HistoryFolder, provider: string): HistoryImportProgress["label"] {
  return folder === "sent" ? "Sent" : provider === "gmail-imap" ? "All Mail" : "Archive";
}
