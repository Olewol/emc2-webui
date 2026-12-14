import { useEffect, useRef, useState } from "react";
import type { ImapFolderBrowse } from "../../shared/types";
import type { Api } from "../api";
import { folderBrowseCoverage } from "../folders";
import { Notice } from "../ui/Toasts";

type Run = { key: string } & ({ phase: "running" } | { phase: "done"; result: ImapFolderBrowse } | { phase: "failed"; message: string });

// Opening a folder imports its newest emails once; Refresh checks again.
export function FolderStatus({ api, accountId, path, revision, blocked, reload }: {
  api: Api;
  accountId: string;
  path: string;
  revision: number;
  blocked: boolean;
  reload: () => Promise<unknown>;
}) {
  const key = `${accountId}\n${path}`;
  const [run, setRun] = useState<Run>();
  const [attempt, setAttempt] = useState(0);
  const request = useRef<AbortController | undefined>(undefined);
  useEffect(() => {
    const controller = new AbortController();
    request.current = controller;
    setRun({ key, phase: "running" });
    void api<ImapFolderBrowse>(`/accounts/${encodeURIComponent(accountId)}/folders/browse`, "POST", { path }, controller.signal).then((result) => {
      if (controller.signal.aborted) return;
      setRun({ key, phase: "done", result });
      if ((result.imported || result.removed) && !window.desktop?.onMailChanged) void reload().catch(() => {});
    }, (error: unknown) => {
      if (controller.signal.aborted) return;
      setRun({ key, phase: "failed", message: error instanceof Error && error.message ? error.message : "This folder could not be read. Cached mail is unchanged." });
    });
    return () => controller.abort();
  }, [key, attempt, revision]);
  const state = run?.key === key ? run : undefined;
  const refresh = <button type="button" className="button" disabled={blocked || state?.phase === "running"} onClick={() => setAttempt((value) => value + 1)}>Refresh folder</button>;
  return <div className="folder-status">
    {!state || state.phase === "running" ? <span role="status">Reading this folder from the server…</span>
      : state.phase === "done" ? <span role="status">{folderBrowseCoverage(state.result)}</span>
      : <Notice text={state.message} />}
    {" "}{refresh}
  </div>;
}
