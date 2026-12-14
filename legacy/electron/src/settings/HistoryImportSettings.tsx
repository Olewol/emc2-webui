import { useRef, useState } from "react";
import { historyFolderLabel, historyFolders, historyImportUnsupported, type HistoryFolder, type HistoryImportAction, type HistoryImportProgress } from "../../shared/history-import";
import type { Account } from "../../shared/types";

const statusText = {
  idle: "Not started", running: "Importing", stopped: "Stopped", complete: "Complete",
  unavailable: "Unavailable", failed: "Import paused",
} satisfies Record<HistoryImportProgress["status"], string>;

export function HistoryImportSettings({ account, label, progress, onAction }: {
  account: Account;
  label: string;
  progress: HistoryImportProgress[];
  onAction: (accountId: string, folder: HistoryFolder, action: HistoryImportAction) => Promise<void>;
}) {
  const requests = useRef(new Set<HistoryFolder>());
  const [pending, setPending] = useState<HistoryFolder[]>([]);
  const [errors, setErrors] = useState<Partial<Record<HistoryFolder, string>>>({});
  const unsupported = historyImportUnsupported(account.provider);
  async function act(folder: HistoryFolder, action: HistoryImportAction) {
    if (requests.current.has(folder)) return;
    requests.current.add(folder);
    setPending([...requests.current]);
    setErrors(current => ({ ...current, [folder]: undefined }));
    try { await onAction(account.id, folder, action); }
    catch { setErrors(current => ({ ...current, [folder]: "Could not confirm the change. Check the current progress before trying again." })); }
    finally {
      requests.current.delete(folder);
      setPending([...requests.current]);
    }
  }
  return <div className="history-import-settings" id={`settings-history-${account.id}`} tabIndex={-1} role="group" aria-label={`History import for ${label}`}>
    <h3>History import</h3>
    <p className="history-import-note">{unsupported ?? "Import older mail to this device. This doesn’t change mail or flags at the provider."}</p>
    {!unsupported && historyFolders.map(folder => {
      const saved = progress.find(item => item.folder === folder);
      const name = saved?.label ?? historyFolderLabel(folder, account.provider);
      const status = saved?.status ?? "idle";
      const skippedOversized = saved?.skippedOversized ?? 0;
      const action = status === "running" ? "stop" : status === "stopped" || status === "failed" ? "resume" : "start";
      const button = action === "stop" ? "Stop" : action === "resume" ? "Resume" : status === "complete" ? "Start again" : status === "unavailable" ? "Retry" : "Start";
      return <div key={folder} className="settings-row history-import-row" role="group" aria-label={name}>
        <div>
          <strong>{name}</strong>
          <span className="history-import-status" role="status">{status === "complete" && skippedOversized ? "Complete with omissions" : statusText[status]} · {(saved?.imported ?? 0).toLocaleString()} imported
            {saved && <> · {saved.examined.toLocaleString()} examined</>}
            {skippedOversized > 0 && <> · {skippedOversized.toLocaleString()} skipped for size</>}
            {saved?.explanation && <> · {saved.explanation}</>}
          </span>
          {errors[folder] && <p className="history-import-error" role="alert">{errors[folder]}</p>}
        </div>
        <button type="button" className="button" aria-label={`${button} ${name} history import`} aria-disabled={pending.includes(folder)}
          onClick={() => void act(folder, action)}>{button}</button>
      </div>;
    })}
  </div>;
}
