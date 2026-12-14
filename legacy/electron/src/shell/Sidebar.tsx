import { accountStatus, accountsNeedingAttention } from "../account-status";
import { Fragment, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import type { Account } from "../../shared/types";
import { accountLabel } from "../mail-ui";
import { ProviderIcon } from "../mail/Avatar";
import { relative, sidebarViews, viewNames, type View } from "../mail/format";
import { SlidingNav } from "../ui/SlidingNav";
import { Check, ChevronDown, ChevronUp, Close, Compose, Folder, Mail as MailIcon, MailStack, Pin, Plus, Settings } from "../ui/icons";
import type { SavedViewChoice } from "../saved-views";
import { Redact } from "../ui/Privacy";
import type { FolderFavorite } from "../folders";
import { captionDoubleClick, type Corner } from "./PaneHeader";
import { TrafficLights } from "../ui/TrafficLights";

const draftsIcon = new URL("../assets/drafts.png", import.meta.url).href;

const foldedKey = "sidebar-folded";
const readFolded = () => {
  try { return new Set<string>(JSON.parse(localStorage.getItem(foldedKey) || "[]")); }
  catch { return new Set<string>(); }
};

// A source-list section heading. Like Finder and Mail, it folds its section
// away; the chevron appears on hover or when folded.
function Heading({ id, folded, onFold, children }: {
  id: string;
  folded: boolean;
  onFold: (id: string) => void;
  children: ReactNode;
}) {
  return (
    <div className="sidebar-heading">
      <button aria-expanded={!folded} onClick={() => onFold(id)}>
        {children}
        <ChevronDown color="currentColor" size={11} className={folded ? "folded" : undefined} />
      </button>
    </div>
  );
}

/**
 * Persistent mail navigation, account filters and bottom Settings action.
 */
// Show Workspace, Mail and Accounts in the maintainer's order (ADR 0139).
export function Sidebar({
  open, corner, maximized, settings, mail, sections,
}: {
  open: boolean;
  corner: Corner;
  maximized: boolean;
  settings: boolean;
  mail: {
    view: View;
    onView: (view: View) => void;
    pinned?: SavedViewChoice[];
    activePin?: string;
    onPinned?: (id: string) => void;
    onMovePinned?: (id: string, direction: -1 | 1) => void;
    onUnpin?: (id: string) => void;
    inboxCount?: number;
    attentionCount?: number;
    snoozedCount?: number;
    waitingDueCount?: number;
    handledCount?: number;
    dueCount?: number;
    accounts: Account[];
    accountFilter: string;
    onAccount: (id: string) => void;
    privacy: boolean;
    blocked: boolean;
    busy: boolean;
    onAddAccount: () => void;
    onCompose: () => void;
    onDrafts: () => void;
    draftCount?: number;
    onSettings: () => void;
    onAccountSettings: (id?: string) => void;
    shortcut: (action: "compose" | "settings") => string;
    syncing: boolean;
    lastSync: number | null;
    onSync: () => void;
    // Pinned folders of the filtered IMAP account.
    folders?: { accountId: string; favorites: FolderFavorite[]; active: string; onOpen: (path: string) => void; onBrowse: () => void };
  };
  sections: {
    onClose: () => void;
  };
}) {
  const [folded, setFolded] = useState(readFolded);
  // An open folder is the selected mailbox, so no mail view is highlighted with it.
  const openFolder = settings ? "" : mail.folders?.active || "";
  const [editingPins, setEditingPins] = useState(false);
  const editPins = useRef<HTMLButtonElement>(null);
  const inboxButton = useRef<HTMLButtonElement>(null);
  const movedPinControl = useRef<HTMLButtonElement>(null);
  const pinned = mail.pinned ?? [];
  useLayoutEffect(() => {
    movedPinControl.current?.focus();
    movedPinControl.current = null;
  }, [pinned]);
  const fold = (id: string) => setFolded((current) => {
    const next = new Set(current);
    if (!next.delete(id)) next.add(id);
    try { localStorage.setItem(foldedKey, JSON.stringify([...next])); } catch { /* The choice lasts this session. */ }
    return next;
  });
  const selectedAccount = mail.accounts.find(account => account.id === mail.accountFilter);
  const selectedIndex = selectedAccount ? mail.accounts.indexOf(selectedAccount) : -1;
  const footerLabel = selectedAccount ? accountLabel(selectedAccount, selectedIndex, mail.privacy, mail.accounts) : "Accounts";
  const attentionCount = accountsNeedingAttention(mail.accounts);
  return (
    <aside
      id="sidebar"
      className={open ? "sidebar" : "sidebar closed"}
      aria-label="Mailboxes"
      inert={!open}
    >
      <div className={corner === "reserve" ? "sidebar-head reserve-lights" : "sidebar-head"} onDoubleClick={captionDoubleClick}>
        {corner === "left" && <TrafficLights maximized={maximized} />}
        <span className="sidebar-brand" role="img" aria-label="Emc²">
          <img className="brand-light" src="/brand/lockup-mass.svg" alt="" />
          <img className="brand-dark" src="/brand/lockup-lumen.svg" alt="" />
        </span>
      </div>
        <div className="sidebar-content" key="mail" inert={mail.blocked}>
          <div className="sidebar-group sidebar-primary">
            <button className="primary-button new-message" title={`Compose (${mail.shortcut("compose")})`} onClick={mail.onCompose}>
              <Compose size={16} />
              New message
            </button>
          </div>
          {(["workspace", "mail"] as const).map((group) => <SlidingNav key={group} activeKey={settings || openFolder ? null : mail.activePin ?? mail.view} label={group === "workspace" ? "Workspace views" : "Mail views"} className="sidebar-group">
            <Heading id={group} folded={folded.has(group)} onFold={fold}>{group === "workspace" ? "Workspace" : "Mail"}</Heading>
            {!folded.has(group) && sidebarViews.filter(({ view }) => ["actions", "calendar", "projects", "agents", "contacts"].includes(view) === (group === "workspace")).map(({ view, Icon }) => {
              const total = view === "actions" ? mail.dueCount ?? null : view === "snoozed" ? mail.snoozedCount : view === "waiting" ? mail.waitingDueCount : view === "handled" ? mail.handledCount : view === "inbox" ? mail.inboxCount : view === "attention" ? mail.attentionCount : null;
              if (view === "snoozed" && total === 0 && mail.view !== view) return null;
              return (
                <Fragment key={view}><button
                  ref={view === "inbox" ? inboxButton : undefined}
                  aria-label={view === "actions" ? mail.dueCount === undefined ? "Today, due follow-ups unavailable" : `Today, ${mail.dueCount} due follow-ups` : view === "waiting" && total ? `Waiting, ${total} due` : undefined}
                  className={!settings && !openFolder && !mail.activePin && mail.view === view ? "active" : undefined}
                  aria-current={!settings && !openFolder && !mail.activePin && mail.view === view ? "page" : undefined}
                  onClick={() => mail.onView(view)}
                >
                  <Icon color="currentColor" size={16} />
                  {viewNames[view]}
                  {view === "actions" && mail.dueCount === undefined ? <span className="sidebar-count" aria-hidden="true">?</span> : total != null && total > 0 && <span className="sidebar-count" data-zero={total === 0 ? "" : undefined}>{total}</span>}
                </button>
                {view === "inbox" && <button className={!settings && mail.view === "drafts" && !mail.activePin ? "active" : undefined} aria-current={!settings && mail.view === "drafts" && !mail.activePin ? "page" : undefined} aria-label={mail.draftCount === undefined ? "Drafts" : `Drafts, ${mail.draftCount} saved`} disabled={mail.blocked || mail.busy || !mail.accounts.length} onClick={mail.onDrafts}>
                  <span className="drafts-mark" style={{ maskImage: `url(${draftsIcon})`, WebkitMaskImage: `url(${draftsIcon})` }} aria-hidden="true" />
                  Drafts
                  {mail.draftCount !== undefined && <span className="sidebar-count" data-zero={mail.draftCount === 0 ? "" : undefined}>{mail.draftCount}</span>}
                </button>}</Fragment>
              );
            })}
            {group === "mail" && !folded.has(group) && pinned.length > 0 && <>
              {pinned.map((pin, index) => <Fragment key={pin.id}>
                <button type="button" className={!settings && mail.activePin === pin.id ? "active" : undefined}
                  aria-current={!settings && mail.activePin === pin.id ? "page" : undefined}
                  disabled={!pin.available || mail.blocked}
                  title={pin.available ? pin.label : `${pin.label} (unavailable)`}
                  onClick={() => { setEditingPins(false); mail.onPinned?.(pin.id); }}>
                  <Pin color="currentColor" size={16} /><span className="sidebar-name">{pin.label}</span>
                </button>
                {editingPins && <div className="sidebar-pin-controls" role="group" aria-label={`Edit ${pin.label}`}>
                  <button type="button" aria-label={`Move ${pin.label} up`} aria-disabled={index === 0}
                    onClick={event => {
                      if (index === 0) return;
                      movedPinControl.current = event.currentTarget;
                      mail.onMovePinned?.(pin.id, -1);
                    }}><ChevronUp size={15} /></button>
                  <button type="button" aria-label={`Move ${pin.label} down`} aria-disabled={index === pinned.length - 1}
                    onClick={event => {
                      if (index === pinned.length - 1) return;
                      movedPinControl.current = event.currentTarget;
                      mail.onMovePinned?.(pin.id, 1);
                    }}><ChevronDown size={15} /></button>
                  <button type="button" aria-label={`Unpin ${pin.label}`} onClick={() => {
                    if (pinned.length === 1) { setEditingPins(false); inboxButton.current?.focus(); }
                    else editPins.current?.focus();
                    mail.onUnpin?.(pin.id);
                  }}><Close size={15} /></button>
                </div>}
              </Fragment>)}
              <button type="button" ref={editPins} aria-expanded={editingPins}
                onClick={() => setEditingPins(value => !value)}>
                {editingPins ? <Check size={16} /> : <Settings size={16} />}
                {editingPins ? "Done editing pins" : "Edit pinned views"}
              </button>
            </>}
          </SlidingNav>)}
          <SlidingNav activeKey={mail.accountFilter} label="Filter accounts" className="sidebar-group sidebar-accounts">
            <Heading id="accounts" folded={folded.has("accounts")} onFold={fold}>Accounts</Heading>
            {!folded.has("accounts") && mail.accounts.length > 0 && (
              <button
                className={mail.accountFilter === "all" ? "active" : undefined}
                aria-pressed={mail.accountFilter === "all"}
                disabled={mail.blocked}
                onClick={() => mail.onAccount("all")}
              >
                <kbd>0</kbd><MailStack color="currentColor" size={16} /><span className="sidebar-name">All accounts</span>
              </button>
            )}
            {!folded.has("accounts") && mail.accounts.map((account, index) => (
              <Fragment key={account.id}><button
                key={account.id}
                title={accountLabel(account, index, mail.privacy, mail.accounts)}
                className={mail.accountFilter === account.id ? "active" : undefined}
                aria-pressed={mail.accountFilter === account.id}
                disabled={mail.blocked}
                onClick={() => mail.onAccount(account.id)}
              >
                {index < 9 && <kbd>{index + 1}</kbd>}
                <ProviderIcon provider={account.provider} email={account.email} />
                <span className="sidebar-name">
                  <i className="account-dot" data-tone={index % 4} aria-hidden="true" />
                  {accountLabel(account, index, mail.privacy, mail.accounts)}
                </span>
              </button>
              {(account.error || account.syncFailure || account.syncWarning || account.syncStatus) && <button type="button" className="account-warning" disabled={mail.blocked}
                data-state={account.error || account.syncFailure || account.syncWarning ? "attention" : "busy"}
                title={accountStatus(account)}
                aria-label={`${accountLabel(account, index, mail.privacy, mail.accounts)}: ${accountStatus(account)} Open account settings.`}
                onClick={() => mail.onAccountSettings?.(account.id)}>
                <i className="error-dot" aria-hidden="true" />
              </button>}
              {mail.folders?.accountId === account.id && <div className="sidebar-folders" role="group" aria-label="Folders">
                {mail.folders.favorites.map((folder) => (
                  <button key={folder.path} type="button" disabled={mail.blocked}
                    className={openFolder === folder.path ? "active" : undefined} aria-current={openFolder === folder.path ? "page" : undefined}
                    onClick={() => mail.folders!.onOpen(folder.path)}>
                    <Folder color="currentColor" size={14} /><span className="sidebar-name"><Redact text={mail.folders!.favorites.some((other) => other !== folder && other.name === folder.name) ? folder.path : folder.name} /></span>
                  </button>
                ))}
                {openFolder && !mail.folders.favorites.some((folder) => folder.path === openFolder) && <button type="button" className="active" aria-current="page" disabled={mail.blocked}
                  onClick={() => mail.folders!.onOpen(openFolder)}>
                  <Folder color="currentColor" size={14} /><span className="sidebar-name"><Redact text={openFolder} /></span>
                </button>}
                <button type="button" className="sidebar-folders-browse" disabled={mail.blocked} onClick={mail.folders.onBrowse}>
                  <Folder color="currentColor" size={14} /><span className="sidebar-name">Folders…</span>
                </button>
              </div>}
              </Fragment>
            ))}
            {!folded.has("accounts") && (
              <button className="sidebar-add" disabled={mail.blocked || mail.busy}
                onClick={mail.onAddAccount}>
                <Plus color="currentColor" size={16} />
                Add account
              </button>
            )}
          </SlidingNav>
        </div>
          <div className="sidebar-account-footer">
            <button type="button" className="sidebar-account-card" disabled={mail.blocked}
              aria-label={`Manage accounts, ${footerLabel}${mail.accounts.length ? "" : ", Connect an account"}`} onClick={() => mail.onAccountSettings(selectedAccount?.id)}>
              <span className="sidebar-account-avatar" aria-hidden="true">
                {selectedAccount ? <ProviderIcon provider={selectedAccount.provider} email={selectedAccount.email} /> : <MailIcon size={18} />}
              </span>
              <span className="sidebar-account-text">
                <strong>{footerLabel}</strong>
                <span>{mail.accounts.length ? `${mail.accounts.length} connected ${mail.accounts.length === 1 ? "account" : "accounts"}` : "Connect an account"}</span>
              </span>
            </button>
          </div>
          <div className="sidebar-footer">
            <button
              className="sync"
              disabled={mail.syncing || !mail.accounts.length}
              onClick={mail.onSync}
              title={attentionCount && !mail.syncing
                ? `${attentionCount === 1 ? "1 account needs" : `${attentionCount} accounts need`} attention. Last synced ${mail.lastSync ? relative(mail.lastSync) : "never"}. Sync mail`
                : "Sync mail"}
            >
              <span aria-live="polite" aria-atomic="true">
                {mail.syncing
                  ? "Syncing"
                  : attentionCount
                    ? <><i className="error-dot" aria-hidden="true" />{attentionCount === 1 ? "Needs attention" : `${attentionCount} need attention`}</>
                    : mail.lastSync
                      ? `Synced ${relative(mail.lastSync)}`
                      : "Not synced"}
              </span>
            </button>
            <button className="sidebar-settings" aria-label={settings ? "Close settings" : "Settings"} aria-current={settings ? "page" : undefined} title={`Settings (${mail.shortcut("settings")})`}
              onClick={settings ? sections.onClose : mail.onSettings}>
              <Settings color="currentColor" size={16} />
            </button>
          </div>
    </aside>
  );
}
