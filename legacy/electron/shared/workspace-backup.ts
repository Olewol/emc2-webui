// Only encrypted bytes cross the file bridge. Paths remain in the main process.
export const BACKUP_MAX_BYTES = 128 * 1024 * 1024;
export type InboxBackupSkip = "account" | "message" | "local" | "limit" | "filter";
export type BackupPreview = {
  manifest: { formatVersion: 1; appVersion: string; createdAt: string; counts: Record<string, number> };
  added: Record<string, number>;
  skipped: Record<string, number>;
  missingAccounts: number;
  inboxSkipped: Record<InboxBackupSkip, number>;
};
export type WorkspaceBackupBridge = {
  save: (encrypted: string) => Promise<boolean>;
  open: () => Promise<string | null>;
};
