import { useEffect, useState } from "react";
import type { ImapFolder, ImapFolderList } from "../../shared/types";
import type { Api } from "../api";
import { folderTree, type FolderFavorite } from "../folders";
import { Folder, Star } from "../ui/icons";
import { Redact } from "../ui/Privacy";

type Load = { phase: "loading" } | { phase: "failed"; message: string } | { phase: "done"; list: ImapFolderList };

const roleNames: Partial<Record<NonNullable<ImapFolder["role"]>, string>> = {
  inbox: "Inbox", archive: "Archive", all: "All Mail", sent: "Sent", drafts: "Drafts", trash: "Trash", junk: "Junk", flagged: "Flagged", important: "Important",
};

// One account's folders, as the server lists them. Browse opens a folder;
// move picks a destination in the same account.
export function FolderPicker({ api, accountId, mode, current, favorites, busy, onPick, onFavorite }: {
  api: Api;
  accountId: string;
  mode: "browse" | "move";
  current?: string;
  favorites: FolderFavorite[];
  busy: boolean;
  onPick: (folder: ImapFolder) => void;
  onFavorite?: (folder: ImapFolder) => void;
}) {
  const [load, setLoad] = useState<Load>({ phase: "loading" });
  const [filter, setFilter] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    setLoad({ phase: "loading" });
    api<ImapFolderList>(`/accounts/${encodeURIComponent(accountId)}/folders`, "GET", undefined, controller.signal).then(
      (list) => { if (!controller.signal.aborted) setLoad({ phase: "done", list }); },
      (error: unknown) => { if (!controller.signal.aborted) setLoad({ phase: "failed", message: error instanceof Error && error.message ? error.message : "Folders are unavailable." }); });
    return () => controller.abort();
  }, [api, accountId]);
  if (load.phase === "loading") return <p className="note" role="status">Loading folders from the server…</p>;
  if (load.phase === "failed") return <p className="note" role="alert">Folders are unavailable: {load.message}</p>;
  const query = filter.trim().toLocaleLowerCase();
  const rows = folderTree(load.list.folders).filter(({ folder }) => !query || folder.path.toLocaleLowerCase().includes(query));
  const shown = new Set(rows.map(({ folder }) => folder.path));
  const isCurrent = (folder: ImapFolder) => folder.path === current || (folder.role === "inbox" && current?.toUpperCase() === "INBOX");
  const usable = (folder: ImapFolder) => mode === "move" ? folder.destination && !isCurrent(folder) : folder.browsable || folder.role === "inbox";
  const reason = (folder: ImapFolder) => !folder.selectable ? "Contains folders only"
    : mode === "move" ? isCurrent(folder) ? "Current folder" : !folder.destination ? "Not a move destination" : undefined
    : !usable(folder) ? "Has its own view" : undefined;
  return <div className="folder-picker">
    <input type="search" aria-label="Filter folders" placeholder="Filter folders" value={filter} onChange={(event) => setFilter(event.target.value)} />
    {!load.list.complete && <p className="note">The server listed more than {load.list.limit} folders. Only the first {load.list.limit} are shown.</p>}
    {!load.list.folders.length ? <p className="note">This account lists no folders.</p>
      : !rows.length ? <p className="note">No folder matches this filter.</p>
      : <ul className="folder-options" aria-label={mode === "move" ? "Destination folders" : "Folders"}>
        {rows.map(({ folder, depth }) => {
          const why = reason(folder);
          const pinned = favorites.some((item) => item.path === folder.path);
          // Rows whose parent is filtered out or unlisted name it, so equal leaf names stay distinct.
          const context = folder.parent && !shown.has(folder.parent) ? folder.parent : undefined;
          return <li key={folder.path} style={{ paddingInlineStart: `${depth * 16}px` }}>
            <button type="button" className="folder-option" disabled={busy || !!why} onClick={() => onPick(folder)}>
              <Folder color="currentColor" size={16} />
              <span className="folder-name"><Redact text={folder.name} />{context && <span className="folder-parent"> in <Redact text={context} /></span>}</span>
              {folder.role && roleNames[folder.role]?.toLowerCase() !== folder.name.toLowerCase() && <span className="folder-role">{roleNames[folder.role]}</span>}
              {why && <span className="folder-reason">{why}</span>}
            </button>
            {onFavorite && folder.browsable && <button type="button" className="folder-favorite" aria-pressed={pinned} disabled={busy}
              aria-label={pinned ? "Unpin from sidebar" : "Pin to sidebar"} title={pinned ? "Unpin from sidebar" : "Pin to sidebar"} onClick={() => onFavorite(folder)}>
              <Star color="currentColor" size={14} />
            </button>}
          </li>;
        })}
      </ul>}
  </div>;
}
