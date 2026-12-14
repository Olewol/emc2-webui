import { useState } from "react";
import { imapFolderBrowseLimit, type ImapFolder, type ImapFolderBrowse } from "../shared/types";

export type FolderFavorite = { path: string; name: string };
const favoritesKey = "emc2.folder-favorites";
const readFavorites = (): Record<string, FolderFavorite[]> => {
  try {
    const saved = JSON.parse(localStorage.getItem(favoritesKey) || "{}");
    return saved && typeof saved === "object" && !Array.isArray(saved) ? saved : {};
  } catch { return {}; }
};

// Pinned folders are a local choice per account, like folded sidebar groups.
export function useFolderFavorites() {
  const [favorites, setFavorites] = useState(readFavorites);
  const toggle = (accountId: string, folder: FolderFavorite) => setFavorites((current) => {
    const list = current[accountId] || [];
    const next = { ...current, [accountId]: list.some((item) => item.path === folder.path)
      ? list.filter((item) => item.path !== folder.path) : [...list, { path: folder.path, name: folder.name }] };
    try { localStorage.setItem(favoritesKey, JSON.stringify(next)); } catch { /* The choice lasts this session. */ }
    return next;
  });
  return { of: (accountId: string) => favorites[accountId] || [], toggle };
}

// Depth-first order under each parent, Inbox first, then by name. A folder
// whose parent is not listed starts at the top level.
export function folderTree(folders: ImapFolder[]) {
  const paths = new Set(folders.map((folder) => folder.path));
  const children = new Map<string | undefined, ImapFolder[]>();
  for (const folder of folders) {
    const parent = folder.parent && paths.has(folder.parent) && folder.parent !== folder.path ? folder.parent : undefined;
    children.set(parent, [...(children.get(parent) || []), folder]);
  }
  const rank = (folder: ImapFolder) => folder.role === "inbox" ? 0 : 1;
  const ordered: { folder: ImapFolder; depth: number }[] = [];
  const seen = new Set<string>();
  const walk = (parent: string | undefined, depth: number) => {
    for (const folder of (children.get(parent) || []).sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name) || a.path.localeCompare(b.path))) {
      if (seen.has(folder.path)) continue;
      seen.add(folder.path);
      ordered.push({ folder, depth });
      walk(folder.path, depth + 1);
    }
  };
  walk(undefined, 0);
  return ordered;
}

export function folderBrowseCoverage(result: ImapFolderBrowse) {
  if (!result.total) return "This folder is empty on the server.";
  const shown = result.complete ? (result.total === 1 ? "The only email in this folder was checked." : `All ${result.total} emails in this folder were checked.`)
    : `The newest ${result.examined} of ${result.total} emails were checked; older ones stay on the server (limit ${imapFolderBrowseLimit}).`;
  const notes = [
    result.imported ? `${result.imported} imported.` : "",
    result.elsewhere ? `${result.elsewhere} already cached in another view ${result.elsewhere === 1 ? "is" : "are"} not repeated here.` : "",
    result.removed ? `${result.removed} no longer in this folder ${result.removed === 1 ? "was" : "were"} removed from this device.` : "",
  ].filter(Boolean);
  return [shown, ...notes].join(" ");
}
