import assert from "node:assert/strict";
import { test } from "node:test";
import type { ImapFolder, Mail } from "../shared/types";
import { folderBrowseCoverage, folderTree } from "./folders";
import { filterMail } from "./mail-ui";
import type { MailLocation } from "./navigation";

const initialMailLocation: MailLocation = { page: "mail", view: "all", tab: "primary", settingsSection: "accounts", accountFilter: "all", labelFilter: "all", folder: "", readFilter: "all", relevanceFilter: "all", sort: "newest", query: "", selectedId: null, opened: false };
const folder = (path: string, extra: Partial<ImapFolder> = {}): ImapFolder => ({ path, name: path.split("/").at(-1)!, parent: path.includes("/") ? path.split("/").slice(0, -1).join("/") : undefined, selectable: true, browsable: true, destination: true, ...extra });

test("folder trees nest by server parent, keep Inbox first and keep same-named folders apart", () => {
  const tree = folderTree([folder("Zeta"), folder("Kunden/Projekte"), folder("Kunden", { selectable: false, browsable: false, destination: false }), folder("Privat/Projekte"), folder("INBOX", { role: "inbox", browsable: false }), folder("Orphan/Child", { parent: "Missing" })]);
  assert.deepEqual(tree.map(({ folder, depth }) => [folder.path, depth]), [
    ["INBOX", 0], ["Orphan/Child", 0], ["Kunden", 0], ["Kunden/Projekte", 1], ["Privat/Projekte", 0], ["Zeta", 0],
  ]);
});

test("folder browse coverage explains empty, bounded and resynced results", () => {
  const base = { accountId: "a", path: "P", limit: 50, total: 0, examined: 0, imported: 0, elsewhere: 0, removed: 0, complete: true };
  assert.equal(folderBrowseCoverage(base), "This folder is empty on the server.");
  assert.equal(folderBrowseCoverage({ ...base, total: 60, examined: 50, imported: 49, elsewhere: 1, complete: false }),
    "The newest 50 of 60 emails were checked; older ones stay on the server (limit 50). 49 imported. 1 already cached in another view is not repeated here.");
  assert.equal(folderBrowseCoverage({ ...base, total: 1, examined: 1 }), "The only email in this folder was checked.");
  assert.equal(folderBrowseCoverage({ ...base, total: 2, examined: 2, removed: 2 }), "All 2 emails in this folder were checked. 2 no longer in this folder were removed from this device.");
});

test("an open folder lists only that folder's received mail", () => {
  const mail = (id: string, path?: string, direction?: "sent"): Mail => ({ id, accountId: "a", remoteId: id, sender: "S", address: "s@example.test", to: "me@example.test", subject: id, body: "", preview: "", date: 1, unread: false, archived: !!path, snoozedUntil: null, category: "other", relevance: 1, reason: "", ...(path ? { mailbox: { path, uidValidity: "1", uid: 1 } } : {}), ...(direction ? { direction } : {}) });
  const messages = [mail("inbox"), mail("projects", "Kunden/Projekte"), mail("other", "Privat/Projekte"), mail("sent", "Kunden/Projekte", "sent")];
  assert.deepEqual(filterMail(messages, { ...initialMailLocation, view: "all", folder: "Kunden/Projekte" }).map((m) => m.id), ["projects"]);
  assert.equal(filterMail(messages, { ...initialMailLocation, view: "all", folder: "" }).length, 4);
});
