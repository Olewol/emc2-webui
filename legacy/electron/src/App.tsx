import { OutboxNotices } from "./compose/OutboxNotices";
import { replyReminderDefaults, type ReplyReminder } from "../shared/reply-reminders";
import { ReplyReminderDialog, WaitingView, reminderFor, useReminderClock } from "./mail/ReplyReminders";
import type { LocalMailUndo, LocalMailActionResponse } from "../shared/local-mail-undo";
import { mailSearchScope, widenMailSearch } from "./mail-search-scope";
import { SearchToolbar } from "./shell/SearchToolbar";
import { useSavedViews, type SavedViewEdit } from "./saved-views";
import { movePinnedView, readInboxPreferences, saveInboxPreferences, type InboxPreferencesChange } from "./inbox-preferences";
import type { SavedViewDefinition } from "../shared/saved-views";
import { readNotifications, saveNotifications } from "./notifications";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";
import { correspondents, inboxDecision, inboxTabs, isCorrespondent, protectCorrespondent, type InboxDecision, type InboxTab } from "../shared/inbox-tabs";
import type { Commitment, SentCoverage } from "../shared/workspace";
import type { HistoryImportActionResponse } from "../shared/history-import";
import type { Draft, ImapFolder, OutboxStatus, RendererMail as Mail, RendererState as State, StateResponse, BootstrapResponse } from "../shared/types";
import { emptyComposePreferences, type ComposePreferences } from "../shared/mail-features";
import { initialCompose } from "./compose/ComposePreferences";
import { replyRecipients } from "./compose/recipients";
import { ApiError, coalesceReload } from "./api";
import { applyAppearance, hexColor, readAppearance, resolveScheme, saveAppearance } from "./appearance";
import type { ThemePreview } from "./themes";
import { ComposePanel, sendCompose, type Compose } from "./compose/ComposePanel";
import { DraftList } from "./compose/DraftList";
import { DraftSession, type DraftProgress } from "./compose/draft-session";
import { AccountSetupDialog, type AccountSetup } from "./dialogs/ConnectDialog";
import { LabelForm } from "./dialogs/LabelForm";
import { FolderPicker } from "./dialogs/FolderPicker";
import { FolderStatus } from "./mail/FolderStatus";
import { useFolderFavorites } from "./folders";
import { ShortcutsDialog } from "./dialogs/ShortcutsDialog";
import { SnoozeMenu } from "./dialogs/SnoozeMenu";
import { TeachDialog } from "./dialogs/TeachDialog";
import { MoveToTabDialog } from "./dialogs/MoveToTabDialog";
import { TrashDialog } from "./dialogs/TrashDialog";
import { CommandPalette, type PaletteCommand } from "./dialogs/CommandPalette";
import { interactionActions, interactionPlatform, matches, read as readInteraction, save as saveInteraction, shortcutLabel } from "./interaction";
import { InboxTabs } from "./mail/InboxTabs";
import { ListEmpty } from "./mail/ListEmpty";
import { MailActions } from "./mail/MailActions";
import { MailFilters, type PinnedScope } from "./mail/MailFilters";
import type { MailIdentity } from "../shared/bulk-mail";
import { exclusiveScope, useBackgroundActions, type ActionScope } from "./background-actions";
import { useMailMutations } from "./mail/use-mail-mutations";
import { useBulkMailAction } from "./mail/use-bulk-mail-action";
import { BulkMailSelection } from "./mail/BulkMailSelection";
import { MailList } from "./mail/MailList";
import { ProviderSearch } from "./mail/ProviderSearch";
import { Workbench } from "./work/Workbench";
import { QuickTrack } from "./work/QuickTrack";
import { MeetingDialog } from "./work/EventPanel";
import { useWorkspace } from "./work/useWorkspace";
import { openCommitment } from "../shared/commitment-dates";
import { nextRegion, regionOf, regionOrder, type Region } from "./region-focus";
import { Reader, ReaderEmpty } from "./mail/Reader";
import { tabName, viewNames, viewOrder, type View } from "./mail/format";
import { accountLabel, customLabels, textSizeShortcut, filterMail, labelFilterKey, matchesLabel, markMailRead, needsAttention } from "./mail-ui";
import { reuseMailState } from "./mail-state";
import { MailSearchApiContext, useMailSearch } from "./use-mail-search";
import { replySource, useMailBody } from "./mail-body";
import { useMailNavigation, rememberBrowserUpdateLocation, type MailLocation } from "./navigation";
import { applyPrivacyWords, collectPrivateNames, emptyPrivacyWords, learnedOwnerNames, redactPrivateText, sameNames, workOwnerNames } from "./privacy";
import { ContactsPage } from "./contacts/ContactsPage";
import { SettingsPage } from "./settings/SettingsPage";
import { PaneHeader, type Corner } from "./shell/PaneHeader";
import { Sidebar } from "./shell/Sidebar";
import { UpdateNotice } from "./shell/UpdateNotice";
import { BrowserUpdateNotice, type BrowserWrites } from "./shell/BrowserUpdateNotice";
import { ContextMenu, mailMenuRequest, type MenuAction } from "./ui/ContextMenu";
import { Dialog } from "./ui/Dialog";
import { MailPrivacy, PrivacyContext, Redact } from "./ui/Privacy";
import { RemoteImagesContext, saveRemoteImages, savedRemoteImages } from "./ui/RemoteImages";
import { drawsWindowControls, systemCaption } from "./ui/TrafficLights";
import { useMedia } from "./ui/useMedia";
import { useSwipe } from "./ui/useSwipe";
import { CredentialFallbackNotice } from "./shell/CredentialFallbackNotice";
import { RustBackupNotice } from "./shell/RustBackupNotice";
import { Notice, NotificationProvider, ToastStack, useToasts } from "./ui/Toasts";
import { ArrowLeft, ArrowRight, Eye, EyeOff, Image as ImageIcon, ImageOff, SidebarIcon } from "./ui/icons";

// Direction the list pane enters from: tabs slide sideways, mail opens upward.
type Motion = "forward" | "back" | "open" | "close";

const empty: State = {
  accounts: [],
  messages: [],
  labels: [],
  rules: [],
  googleConfigured: false,
  googleClientId: null,
  jevConfigured: false,
  jevProvider: "typesafe",
  lastSync: null,
  syncing: false,
};

/** Coordinates mail views, compose actions and desktop events for the active local session. */
export function App() {
  const [state, setState] = useState(empty);
  const [composeDraft, setComposeDraft] = useState<ComposePreferences>();
  const [composeSaving, setComposeSaving] = useState(false);
  const composeSaveLock = useRef(false);
  const [inboxPreferences, setInboxPreferences] = useState(readInboxPreferences);
  const inboxSaveFailed = useRef(false);
  const startupView = useRef(inboxPreferences.startup).current;
  const startupResolved = useRef(false);
  const navigation = useMailNavigation(startupView.kind === "today" ? "actions" : startupView.kind === "saved" ? "inbox" : startupView.kind);
  const { page, settingsSection, view, tab, accountFilter, labelFilter, folder, selectedId, query, opened, readFilter, relevanceFilter, sort } = navigation.location;
  const setSelectedId = (selectedId: string | null) =>
    navigation.update((current) => ({ ...current, selectedId }));
  const setOpened = (opened: boolean) =>
    navigation.update((current) => ({ ...current, opened }));
  const [interaction, setInteraction] = useState(readInteraction);
  const shortcut = (action: typeof interactionActions[number]["id"]) => shortcutLabel(interaction.shortcuts[action]);
  const [searching, setSearching] = useState(false);
  const [searchOptions, setSearchOptions] = useState(false);
  const settingsSearchPending = useRef(false);
  const settings = page === "settings";
  const [accountSettingsTarget, setAccountSettingsTarget] = useState<string>();
  const [historySettingsTarget, setHistorySettingsTarget] = useState(false);
  const inlineWorkView = view === "actions" || view === "projects" || view === "calendar";
  const contactsView = view === "contacts";
  const workView = view === "actions" || view === "calendar" || view === "projects" || view === "agents";
  const waitingView = view === "waiting";
  const nonMailView = workView || contactsView || waitingView;
  const [reminderEditor, setReminderEditor] = useState<{ mail?: Mail; item?: ReplyReminder }>();
  const setSettings = (next: boolean | ((current: boolean) => boolean)) => {
    const value = typeof next === "function" ? next(settings) : next;
    navigate({ page: value ? "settings" : "mail" });
  };
  useEffect(() => {
    if (!settings && settingsSearchPending.current) {
      settingsSearchPending.current = false;
      searchRef.current?.focus();
    }
  }, [settings]);
  const setSettingsSection = (settingsSection: MailLocation["settingsSection"]) => navigate({ settingsSection });
  const setLabelFilter = (labelFilter: string) => navigation.update(current => ({ ...current, labelFilter, savedViewId: undefined }));
  const [labelMail, setLabelMail] = useState<Mail | null>(null);
  const [folderDialog, setFolderDialog] = useState<{ mode: "browse"; accountId: string } | { mode: "move"; mail: Mail } | null>(null);
  const folderFavorites = useFolderFavorites();
  const [contextMenu, setContextMenu] = useState<ReturnType<typeof mailMenuRequest> | null>(null);
  const closeContextMenu = useCallback(() => setContextMenu(null), []);
  const [connecting, setConnecting] = useState<AccountSetup | null>(null);
  const accountSetupOpener = useRef<HTMLElement | null>(null);
  const openAccountSetup = () => {
    accountSetupOpener.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setConnecting({ page: "address", email: "" });
  };
  const connectionGeneration = useRef(0);
  useLayoutEffect(() => { connectionGeneration.current++; }, [connecting]);
  const [compose, setCompose] = useState<Compose | null>(null);
  const [replyContext, setReplyContext] = useState<Mail | undefined>();
  const afterCompose = useRef<
    { type: "visit"; patch: Partial<MailLocation>; search: boolean } |
    { type: "history"; direction: -1 | 1 } |
    { type: "new" | "connect" | "commands" | "filters" | "shortcuts" } | null
  >(null);
  const leaveCompose = (next: NonNullable<typeof afterCompose.current>) => runDraftAction(async session => {
    await session.flush();
    afterCompose.current = next;
    draftSession.current = null;
    setCompose(null);
  });

  const [draftProgress, setDraftProgress] = useState<DraftProgress>({ phase: "idle", message: "Draft saves on this device as you type." });
  const draftSession = useRef<DraftSession | null>(null);
  const composeGeneration = useRef(0);
  const forwardRequest = useRef<{ source: Mail; generation: number; valid: boolean; context: string } | null>(null);
  const draftLock = useRef(false);
  const draftAdmissionLock = useRef(false);
  const attachmentTask = useRef<Promise<void> | undefined>(undefined);
  const draftTask = useRef<Promise<void> | undefined>(undefined);
  const [updateInstalling, setUpdateInstalling] = useState(false);
  useLayoutEffect(() => {
    const request = forwardRequest.current;
    if (request && (updateInstalling || request.context !== JSON.stringify(navigation.location) ||
      !state.accounts.some(account => account.id === request.source.accountId) ||
      !state.messages.some(mail => mail.id === request.source.id && mail.accountId === request.source.accountId && mail.remoteId === request.source.remoteId))) request.valid = false;
  });
  useEffect(() => () => { if (forwardRequest.current) forwardRequest.current.valid = false; }, []);
  const sendTask = useRef<Promise<void> | undefined>(undefined);
  const [quickSource, setQuickSource] = useState<string | null>(null);
  const [meetingMail, setMeetingMail] = useState<Mail | null>(null);
  const [trackingItem, setTrackingItem] = useState<Commitment | undefined>();
  const [trackingDraft, setTrackingDraft] = useState<Partial<Commitment> | undefined>();
  const [trackingSession, setTrackingSession] = useState(0);
  const [trackingSource, setTrackingSource] = useState<string | undefined>(undefined);
  const [teach, setTeach] = useState<Mail | null>(null);
  const [moveTabMail, setMoveTabMail] = useState<Mail | null>(null);
  const [snooze, setSnooze] = useState<(ReturnType<typeof mailMenuRequest> & { mail: Mail }) | null>(null);
  const closeSnooze = useCallback(() => setSnooze(null), []);
  const showSnooze = (mail: Mail, event?: ReactMouseEvent<HTMLElement>) => {
    const anchor = event?.currentTarget || document.getElementById(`mail-${mail.id}`) || document.activeElement as HTMLElement;
    const bounds = anchor.getBoundingClientRect();
    setSnooze({ mail, mailId: mail.id, anchor,
      x: event?.detail ? event.clientX : bounds.left, y: event?.detail ? event.clientY : bounds.bottom });
  };
  const [trashMail, setTrashMail] = useState<Mail | null>(null);
  const gmailPrefix = useRef({ key: "", at: 0 });
  const [scheduledOpen, setScheduledOpen] = useState(false);
  const [shortcuts, setShortcuts] = useState(false);
  const [palette, setPalette] = useState(false);
  const [settingsModal, setSettingsModal] = useState(false);
  const [workModal, setWorkModal] = useState(false);
  // The shared unload guard also protects an event form with unsaved changes.
  const [eventDirty, setEventDirty] = useState(false);
  useEffect(() => { if (updateInstalling) setPalette(false); }, [updateInstalling]);
  const bulkBatch = useBulkMailAction();
  const mailMutations = useMailMutations();
  const [bulkBlocking, setBulkBlocking] = useState(false);
  const [savedViewEdit, setSavedViewEdit] = useState<SavedViewEdit | null>(null);
  const [reviewingUnsubscribe, setReviewingUnsubscribe] = useState(false);
  const [railSelect, setRailSelect] = useState<HTMLElement | null>(null);
  const [railActions, setRailActions] = useState<HTMLElement | null>(null);
  const toolbarBlocked = !!(savedViewEdit || reviewingUnsubscribe || bulkBlocking || scheduledOpen || teach || moveTabMail || snooze || trashMail || shortcuts || labelMail || folderDialog || connecting || updateInstalling || settingsModal || workModal || quickSource || meetingMail || reminderEditor);
  const navigationBlocked = settings || !!compose || toolbarBlocked;
  const excludedFromInbox = (location: Pick<MailLocation, "view" | "accountFilter">, mail: Mail) =>
    location.view === "inbox" && location.accountFilter === "all" && inboxPreferences.excludedAccounts.includes(mail.accountId);
  const navigate = (patch: Partial<MailLocation>, search = false) => {
    if (toolbarBlocked) return false;
    if (compose) { leaveCompose({ type: "visit", patch, search }); return false; }
    navigation.visit(patch, search);
    return true;
  };
  const travel = (direction: -1 | 1) => {
    if (toolbarBlocked || contextMenu || palette) return;
    if (compose) {
      if (direction === 1 && !navigation.canForward) return;
      leaveCompose({ type: "history", direction }); return;
    }
    const active = document.activeElement;
    const restoreFocus = active === document.body || active instanceof HTMLElement && !!active.closest(".row, .message");
    navigation.travel(direction, (target) => {
      const accountExists = target.accountFilter === "all" ||
        state.accounts.some((account) => account.id === target.accountFilter);
      const mail = state.messages.find((mail) => mail.id === target.selectedId &&
        state.accounts.some((account) => account.id === mail.accountId) &&
        !excludedFromInbox({ ...target, accountFilter: accountExists ? target.accountFilter : "all" }, mail));
      const opensReader = target.opened && !!mail;
      if (opensReader && mail) markRead(mail);
      if (restoreFocus && opensReader !== opened) {
        readerFocusPending.current = opensReader;
        listFocusPending.current = !opensReader;
      }
      setSearching(!!target.query);
      return { ...target, accountFilter: accountExists ? target.accountFilter : "all",
        savedViewId: accountExists ? target.savedViewId : undefined, selectedId: mail ? target.selectedId : null, opened: opensReader };
    });
  };
  useEffect(() => {
    const native = !!window.desktop?.onNavigation &&
      ["win32", "linux"].includes(window.desktop.platform);
    const unsubscribe = native ? window.desktop?.onNavigation((direction) =>
      interaction.mouseHistory && travel(direction === "back" ? -1 : 1)) : undefined;
    const mouse = (event: MouseEvent) => {
      if (event.button !== 3 && event.button !== 4) return;
      event.preventDefault();
      const element = event.target instanceof Element ? event.target : null;
      const guarded = element?.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"]), [role="dialog"], [role="menu"], [data-update-command], .update-notice, .credential-fallback-notice');
      const composeTarget = element?.closest(".compose-dialog") && !element.closest('select, [role="menu"]');
      if (interaction.mouseHistory && !native && (!guarded || composeTarget) && event.type === "mouseup") travel(event.button === 3 ? -1 : 1);
    };
    window.addEventListener("mousedown", mouse, true);
    window.addEventListener("mouseup", mouse, true);
    window.addEventListener("auxclick", mouse, true);
    return () => {
      unsubscribe?.();
      window.removeEventListener("mousedown", mouse, true);
      window.removeEventListener("mouseup", mouse, true);
      window.removeEventListener("auxclick", mouse, true);
    };
  });
  const [motion, setMotion] = useState<Motion>("forward");
  // Privacy blurs email addresses; re-enabling it hides revealed ones again.
  const [privacy, setPrivacy] = useState(
    () => localStorage.getItem("privacy") === "on",
  );
  const [revealed, setRevealed] = useState<Set<string>>(() => new Set());
  // Clicking an address toggles just that one; the eye hides every revealed one.
  const toggleAddress = useCallback((address: string) =>
    setRevealed((current) => {
      const next = new Set(current);
      if (!next.delete(address)) next.add(address);
      return next;
    }), []);
  const togglePrivacy = () => {
    // Revoke native detail notices before enabling masking in the renderer.
    void window.desktop?.notifications?.configure(notifications, !privacy).catch(() => setNotice("Desktop notification privacy could not be confirmed."));
    localStorage.setItem("privacy", privacy ? "off" : "on");
    if (!privacy) { setRevealed(new Set()); setPrivacyImages(false); }
    setPrivacy(!privacy);
  };
  // Mail images load by default; the toolbar toggle beside Privacy hides them
  // and the choice is saved. While personal information is hidden, images
  // start hidden (their URLs and pixels cannot be redacted) and the same
  // toggle shows them only until privacy is turned on again.
  const [savedImages, setSavedImages] = useState(savedRemoteImages);
  const [privacyImages, setPrivacyImages] = useState(false);
  const remoteImages = privacy ? privacyImages : savedImages;
  const toggleRemoteImages = () => {
    if (privacy) { setPrivacyImages(!privacyImages); return; }
    saveRemoteImages(!savedImages);
    setSavedImages(!savedImages);
  };
  const [maximized, setMaximized] = useState(false);
  useEffect(() => window.desktop?.onWindowState(setMaximized), []);
  const [windowSide, setWindowSide] = useState<"left" | "right">(() =>
    localStorage.getItem("window-controls") === "right" ? "right" : "left",
  );
  const placeWindowControls = (side: "left" | "right") => {
    localStorage.setItem("window-controls", side);
    setWindowSide(side);
  };
  const listRef = useRef<HTMLDivElement>(null);
  const readerRef = useRef<HTMLDivElement>(null);
  const readerFocusPending = useRef(false);
  const listFocusPending = useRef(false);
  // The sidebar stays open or closed between launches.
  const [sidebarOpen, setSidebarOpen] = useState(() => localStorage.getItem("sidebar") !== "closed");
  const [mobileSidebarOpen, setMobileSidebarOpen] = useState(false);
  const toggleSidebar = () => {
    if (!roomy) { setMobileSidebarOpen(value => !value); return; }
    localStorage.setItem("sidebar", sidebarOpen ? "closed" : "open");
    setSidebarOpen(!sidebarOpen);
  };
  // The Filters popover; its button stays lit while a filter or sort differs from its default.
  const [filtersOpen, setFiltersOpen] = useState(false);
  const [appearance, setAppearance] = useState(readAppearance);
  const [themePreview, setThemePreview] = useState<ThemePreview | null>(null);
  const prefersLight = useMedia("(prefers-color-scheme: light)", false);
  const scheme = resolveScheme(appearance.mode, prefersLight);
  useLayoutEffect(() => {
    applyAppearance(appearance, scheme, document.documentElement, themePreview);
    // System caption buttons take the pane surface and text color beneath them.
    if (!systemCaption) return;
    const tokens = window.getComputedStyle(document.documentElement);
    const color = hexColor(tokens.getPropertyValue("--surface"));
    const symbolColor = hexColor(tokens.getPropertyValue("--text"));
    if (color && symbolColor) window.desktop?.setOverlay?.({ color, symbolColor });
  }, [appearance, scheme, themePreview]);
  // Tablets use one reading column; phones also move navigation into a drawer.
  const roomy = useMedia("(min-width: 760px)");
  const splitRoom = useMedia("(min-width: 1200px)");
  const split = appearance.reading === "split" && splitRoom;
  const sidebarShown = roomy ? sidebarOpen : mobileSidebarOpen;
  const fromSidebar = (action: () => unknown) => { action(); setMobileSidebarOpen(false); };
  useEffect(() => {
    if (roomy) { setMobileSidebarOpen(false); return; }
    if (!mobileSidebarOpen) return;
    document.querySelector<HTMLButtonElement>("#sidebar .new-message")?.focus();
    const close = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.preventDefault(); event.stopImmediatePropagation();
      setMobileSidebarOpen(false);
      requestAnimationFrame(() => document.getElementById("sidebar-toggle")?.focus());
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [roomy, mobileSidebarOpen]);
  // A sidebar hidden by the shortcut or Commands must not strand focus inside
  // the inert tree or lose it with an unmounted control; land on Show sidebar.
  const wasSidebarShown = useRef(sidebarShown);
  useEffect(() => {
    const was = wasSidebarShown.current;
    wasSidebarShown.current = sidebarShown;
    if (sidebarShown || !was) return;
    const active = document.activeElement;
    if (!active || !active.isConnected || active === document.body || active.closest("#sidebar"))
      document.getElementById("sidebar-toggle")?.focus();
  }, [sidebarShown]);
  const [textScale, setTextScale] = useState(() => {
    const value = Number(localStorage.getItem("emc2.text-scale"));
    return Number.isFinite(value) && value >= 0.8 && value <= 1.5 ? value : 1;
  });
  const [density, setDensity] = useState<"comfortable" | "compact">(
    () => { try { return localStorage.getItem("emc2.density") === "compact" ? "compact" : "comfortable"; } catch { return "comfortable"; } },
  );
  const storedDensity = useRef(density);
  const [frameInset, setFrameInset] = useState<"inset" | "flush">(
    () => { try { return localStorage.getItem("emc2.frame-inset") === "flush" ? "flush" : "inset"; } catch { return "inset"; } },
  );
  const storedFrameInset = useRef(frameInset);
  // Only draft/send admission owns this flag; background requests use resource scopes.
  const [composeBusy, setComposeBusy] = useState(false);
  const backgroundActions = useBackgroundActions();
  const mailBusy = (mail: MailIdentity) => composeBusy || backgroundActions.blocksMail(mail.accountId) || bulkBatch.has(mail) || mailMutations.has(mail) || pendingReads.current.has(mail.id);
  const mailWorkPending = bulkBatch.pending || mailMutations.pending;
  const accountBusy = (id: string) => backgroundActions.blocked({ kind: "account", accountId: id }) || bulkBatch.hasAccount(id) || mailMutations.hasAccount(id) ||
    (pendingReads.current.size > 0 && state.messages.some(mail => mail.accountId === id && pendingReads.current.has(mail.id)));
  const [syncing, setSyncing] = useState(false);
  const [notifications, setNotifications] = useState(readNotifications);
  const { toasts, push: pushToast, dismiss: dismissToast, consumeUndo } = useToasts(notifications);
  const [lastUndo, setLastUndo] = useState<LocalMailUndo | null>(null);
  const undoLock = useRef(false);
  const setNotice = useCallback((text: string) => { if (text) pushToast(text, "error"); }, [pushToast]);
  const changeInboxPreferences = (change: InboxPreferencesChange) => {
    const current = inboxSaveFailed.current ? inboxPreferences : readInboxPreferences(inboxPreferences);
    const value = { ...current, ...change(current) };
    setInboxPreferences(value);
    inboxSaveFailed.current = !saveInboxPreferences(value);
    if (inboxSaveFailed.current) setNotice("Inbox settings could not be saved on this device. Your changes apply until Emc² closes.");
  };
  const [outboxRefresh, setOutboxRefresh] = useState(0);
  const outboxNotice = useCallback((text: string, kind: "info" | "error" = "info") => pushToast(text, kind), [pushToast]);
  useEffect(() => {
    // Persist explicit changes only; startup must not write device storage.
    if (storedDensity.current === density) return;
    storedDensity.current = density;
    try { localStorage.setItem("emc2.density", density); }
    catch { setNotice("Density could not be saved on this device."); }
  }, [density, setNotice]);
  useEffect(() => {
    if (storedFrameInset.current === frameInset) return;
    storedFrameInset.current = frameInset;
    try { localStorage.setItem("emc2.frame-inset", frameInset); }
    catch { setNotice("The window frame choice could not be saved on this device."); }
  }, [frameInset, setNotice]);
  const arrivals = useRef<number | undefined>(undefined);
  const [notificationTargets, setNotificationTargets] = useState<string[]>([]);
  useEffect(() => {
    void window.desktop?.notifications?.configure(notifications, privacy).then((saved) => {
      if (!saved) setNotice("Desktop notification settings could not be saved on this device.");
    }).catch(() => setNotice("Desktop notification settings are unavailable."));
  }, [notifications, privacy, setNotice]);
  const [loaded, setLoaded] = useState(false);
  const [ready, setReady] = useState(false);
  const swipeNavigation = useSwipe(direction => travel(direction === "right" ? -1 : 1),
    ready && !window.desktop && !roomy && interaction.touchNavigation && !navigationBlocked &&
    !mobileSidebarOpen && !contextMenu && !palette && !composeBusy && !eventDirty);
  const [mailLoadError, setMailLoadError] = useState("");
  const startupLoad = useRef<AbortController | undefined>(undefined);
  const csrf = useRef("");
  const pendingReads = useRef(new Set<string>());
  const [reading, setReading] = useState(new Set<string>());
  const loadRevision = useRef(0);
  const mailCursor = useRef<string | undefined>(undefined);
  const syncLock = useRef(false);
  const sendLock = useRef(false);
  const searchRef = useRef<HTMLInputElement>(null);
  const browserWrites = useRef<BrowserWrites>({ pending: 0, uncertain: false });
  const [, setWriteRevision] = useState(0);
  const api = useCallback(
    async <T,>(url: string, method = "GET", body?: unknown, signal?: AbortSignal): Promise<T> => {
      const writing = !["GET", "HEAD"].includes(method.toUpperCase());
      if (writing) { browserWrites.current.pending++; setWriteRevision(value => value + 1); }
      try {
        const res = await fetch(`/api${url}`, {
          method,
          signal,
          headers: {
            "Content-Type": body instanceof Blob ? "application/octet-stream" : "application/json",
            "X-CSRF-Token": csrf.current,
          },
          body: body instanceof Blob ? body : body === undefined ? undefined : JSON.stringify(body),
        });
        if (res.status === 401 && !window.desktop) window.dispatchEvent(new Event("emc2-browser-locked"));
        const text = await res.text();
        let data: T & { error?: string; state?: string; sendUnknown?: boolean; results?: { status?: string }[] };
        try {
          data = JSON.parse(text) as typeof data;
        } catch {
          throw new ApiError(res.status, res.status === 404 ? "Not found." : `Request failed (${res.status}). Try again.`);
        }
        if (writing && (data?.state === "unknown" || data?.sendUnknown === true ||
          Array.isArray(data?.results) && data.results.some(result => result?.status === "unknown"))) browserWrites.current.uncertain = true;
        if (!res.ok) throw new ApiError(res.status, data.error || "Request failed. Try again.");
        return data;
      } catch (error) {
        // An interrupted write can have succeeded on the host. Never reload or replay it automatically.
        if (writing && (!(error instanceof ApiError) || error.status >= 500)) browserWrites.current.uncertain = true;
        throw error;
      } finally {
        if (writing) { browserWrites.current.pending--; setWriteRevision(value => value + 1); }
      }
    },
    [],
  );
  const work = useWorkspace(api, ready);
  const dueCount = ready && work.loaded && !work.stale && !work.refreshing ? work.workspace.commitments.filter((item) =>
    (accountFilter === "all" || item.accountId === accountFilter) && openCommitment(item) && item.followUpAt !== undefined && item.followUpAt <= work.now).length : undefined;
  const openCompose = (value: Compose | Draft, source?: Mail) => {
    composeGeneration.current++;
    setReplyContext(source);
    const session = new DraftSession(api, value, (progress) => {
      if (draftSession.current === session) {
        setDraftProgress(progress);
        setCompose(session.content);
      }
    });
    draftSession.current = session;
    setCompose(session.content);
    setDraftProgress({ phase: "idle", message: "Draft saves on this device as you type." });
    session.change(session.content);
  };
  const editCompose = (value: Compose) => {
    const session = draftSession.current;
    if (!session || sendLock.current || draftLock.current || updateInstalling) return;
    if (value.accountId !== session.content.accountId) {
      if (session.dirty) return;
      if (session.stored && !confirm("Keep the existing draft and start a copy from the selected account?")) return;
      openCompose(value);
    } else {
      session.change(value);
      setCompose(session.content);
    }
  };
  const runDraftAction = (task: (session: DraftSession) => Promise<void>) => {
    const session = draftSession.current;
    if (!session || composeBusy || sendLock.current || draftAdmissionLock.current || updateInstalling) return;
    draftAdmissionLock.current = true;
    setComposeBusy(true);
    draftTask.current = Promise.resolve(attachmentTask.current).then(() => {
      // Admit the current FileReader completion before freezing draft edits.
      draftLock.current = true;
      return task(session);
    }).catch(() => {
      setNotice("Draft action could not be confirmed. Your text is still open. Check the draft save status before closing.");
    }).finally(() => { draftAdmissionLock.current = false; draftLock.current = false; setComposeBusy(false); });
  };
  const closeCompose = () => runDraftAction(async (session) => {
    await session.flush();
    draftSession.current = null;
    setCompose(null);
  });
  const reload = useMemo(() => coalesceReload(async () => {
    const revision = ++loadRevision.current;
    const signal = startupLoad.current?.signal;
    setMailLoadError("");
    let data: StateResponse;
    try {
      data = await api<StateResponse>(mailCursor.current ? `/state?mailCursor=${encodeURIComponent(mailCursor.current)}` : "/state", "GET", undefined, signal);
    } catch (error) {
      if (!signal?.aborted) {
        // A stale or rejected cursor must not loop: the next reload is a full snapshot.
        mailCursor.current = undefined;
        setMailLoadError("Cached mail could not be loaded. Retry to check your mail.");
        if (error instanceof ApiError && (error.status === 401 || error.status === 403)) {
          csrf.current = ""; mailCursor.current = undefined; arrivals.current = undefined;
          setReady(false); setLoaded(false); setState(empty);
        }
      }
      throw error;
    }
    if (signal?.aborted || revision !== loadRevision.current) return data;
    csrf.current = data.csrf;
    if (data.unreadArrivals !== undefined) {
      if (arrivals.current !== undefined && data.unreadArrivals > arrivals.current) {
        const accepted = (data.mailArrivals || []).filter((arrival) => arrival.sequence > arrivals.current! && arrival.sequence <= data.unreadArrivals!);
        const count = data.unreadArrivals - arrivals.current - accepted.length;
        if (count > 0) pushToast(`${count} new unread ${count === 1 ? "email" : "emails"}.`, "info", `arrival:${data.unreadArrivals}:summary`);
        for (const arrival of accepted) pushToast("1 new unread email.", "info", `arrival:${arrival.sequence}`, arrival.mail);
      }
      arrivals.current = data.unreadArrivals;
    }
    mailCursor.current = data.mailCursor;
    setState((current) => reuseMailState(current, data));
    setComposeDraft((current) => {
      if (!current) return current;
      const signatures = Object.entries(current.signatures).filter(([id]) => data.accounts.some(account => account.id === id));
      return signatures.length === Object.keys(current.signatures).length ? current : { ...current, signatures: Object.fromEntries(signatures) };
    });
    setSyncing(data.syncing || syncLock.current);
    if (signal && startupLoad.current?.signal === signal) startupLoad.current = undefined;
    setLoaded(true);
    setReady(true);
    return data;
  }), [api, pushToast]);
  const sync = useCallback(async () => {
    if (syncLock.current) return;
    syncLock.current = true;
    setSyncing(true);
    try {
      const result = await api<{ errors: string[] }>("/sync", "POST");
      if (result.errors.length) setNotice(result.errors.join("\n"));
    } catch (error) {
      if (!(error instanceof ApiError && error.status >= 500)) setNotice(error instanceof Error ? error.message : "Sync failed.");
    } finally {
      syncLock.current = false;
      try { await reload(); }
      catch (error) {
        setSyncing(false);
        if (!(error instanceof ApiError && error.status >= 500)) setNotice(error instanceof Error ? error.message : "Sync failed.");
      }
    }
  }, [api, reload]);
  const historyImportRunning = state.historyImports?.some(item => item.status === "running") ?? false;
  useEffect(() => {
    if ((!syncing && !historyImportRunning) || window.desktop?.onMailChanged) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      try { await reload(); }
      catch (error) { if (!stopped && syncing && !(error instanceof ApiError && error.status >= 500)) if (!(error instanceof ApiError && error.status >= 500)) setNotice(error instanceof Error ? error.message : "Sync failed."); }
      if (!stopped) timer = setTimeout(() => void poll(), 1000);
    };
    timer = setTimeout(() => void poll(), 1000);
    return () => { stopped = true; clearTimeout(timer); };
  }, [syncing, historyImportRunning, reload]);
  useEffect(() => {
    const params = new URLSearchParams(location.search);
    if (params.get("error")) {
      setNotice(params.get("error")!);
      setSettings(true);
    }
    if (params.has("connected") || params.has("error"))
      history.replaceState({}, "", "/");
    const controller = new AbortController();
    startupLoad.current = controller;
    let complete = false;
    // Status and the full snapshot start together. Bootstrap never supplies mail
    // or a cursor, and a late result cannot overwrite a completed mail read.
    void api<BootstrapResponse>("/bootstrap", "GET", undefined, controller.signal).then((status) => {
      if (controller.signal.aborted || complete || mailCursor.current) return;
      if (!Array.isArray(status.accounts) || !Array.isArray(status.labels) || !Array.isArray(status.rules) || typeof status.csrf !== "string" || "messages" in status || "mailCursor" in status) return;
      csrf.current = status.csrf;
      setState(current => ({ ...current, ...status }));
      setReady(true);
    }).catch(() => { /* Older services and bootstrap failures use the full snapshot. */ });
    void reload()
      .then((data) => {
        complete = true;
        if (!controller.signal.aborted && data.accounts.length && !params.has("connected")) void sync();
      })
      .catch((error) => { complete = true; if (!controller.signal.aborted) setNotice(error.message); });
    return () => { complete = true; controller.abort(); ++loadRevision.current; };
  }, [api, reload, sync]);
  useEffect(() => {
    if (window.desktop) return;
    let disposed = false;
    const refresh = () => {
      if (document.visibilityState === "hidden") return;
      void reload().catch((error: unknown) => {
        if (!disposed && !(error instanceof ApiError && error.status >= 500)) setNotice(error instanceof Error ? error.message : "Inbox refresh failed. Try again.");
      });
    };
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", refresh);
    const timer = window.setInterval(refresh, 15_000);
    return () => {
      disposed = true;
      window.clearInterval(timer);
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [reload, setNotice]);
  useEffect(() => {
    if (window.desktop || !loaded || !state.accounts.length) return;
    const timer = setInterval(() => void sync(), 300000);
    return () => clearInterval(timer);
  }, [loaded, state.accounts.length, sync]);
  useEffect(
    () =>
      window.desktop?.onAccountConnected((error) => {
        if (error) setNotice(error);
        else {
          setConnecting(current => current?.page === "choose" || current?.page === "gmail" || current?.page === "microsoft" ? null : current);
          void reload()
            .catch((error) => setNotice(error.message));
        }
      }),
    [reload],
  );
  useEffect(
    () =>
      window.desktop?.onMailChanged(() => {
        void reload().catch((error) => setNotice(error.message));
      }),
    [reload],
  );
  useEffect(() => window.desktop?.updates?.onDrain(async () => {
    await sendTask.current;
    await draftTask.current;
    await attachmentTask.current;
    await draftSession.current?.flush();
    // Let the send result update the draft/unload guard before native close.
    await new Promise<void>((resolve) => setTimeout(resolve, 0));
  }), []);
  useEffect(() => {
    if (compose || !afterCompose.current) return;
    const next = afterCompose.current;
    afterCompose.current = null;
    if (next.type === "visit") { navigation.visit(next.patch, next.search); setSearching(!!next.patch.query); }
    else if (next.type === "history") travel(next.direction);
    else if (next.type === "new") startCompose();
    else if (next.type === "connect") openAccountSetup();
    else if (next.type === "commands") setPalette(true);
    else if (next.type === "filters") setFiltersOpen(true);
    else if (next.type === "shortcuts") setShortcuts(true);
  });
  const showSearch = () => {
    if (toolbarBlocked) return;
    setSearching(true);
    requestAnimationFrame(() => searchRef.current?.focus());
  };
  const closeSearch = () => {
    if (toolbarBlocked) return;
    setSearching(false);
    if (!settings && !nonMailView && query) navigation.visit({ query: "", opened: false });
  };
  const switchView = (next: View) => {
    if (next !== view)
      setMotion(
        viewOrder.indexOf(next) > viewOrder.indexOf(view) ? "forward" : "back",
      );
    navigate({ page: "mail", view: next, folder: "", opened: false, selectedId: null });
  };
  const switchTab = (next: InboxTab) => {
    const order = inboxTabs.map(({ id }) => id);
    if (view === "inbox" && next !== tab)
      setMotion(order.indexOf(next) > order.indexOf(tab) ? "forward" : "back");
    navigate({ view: "inbox", tab: next, opened: false, selectedId: null });
  };
  const nextTab = () => {
    const index = inboxTabs.findIndex(({ id }) => id === tab);
    switchTab(inboxTabs[(index + 1) % inboxTabs.length].id);
  };
  const hasListControls = accountFilter !== "all" || labelFilter !== "all" || !!query ||
    readFilter !== "all" || relevanceFilter !== "all" || sort !== "newest";
  const controlsHideMail = labelFilter !== "all" || !!query.trim() ||
    readFilter !== "all" || relevanceFilter !== "all";
  const resetListControls = () => {
    if (navigate({ accountFilter: "all", labelFilter: "all", query: "", readFilter: "all",
      relevanceFilter: "all", sort: "newest", selectedId: null, opened: false })) setSearching(false);
  };
  const allLabels = [...state.labels, ...(state.autoLabels ?? [])];
  const labels = allLabels.filter((label) =>
    accountFilter === "all" || label.accountId === accountFilter);
  const activeLabel = labels.find((label) => labelFilterKey(label) === labelFilter);
  useEffect(() => {
    if (loaded && labelFilter !== "all" && !activeLabel) setLabelFilter("all");
  }, [loaded, labelFilter, activeLabel]);
  const now = Date.now();
  const isSnoozed = (m: Mail) =>
    m.snoozedUntil !== null && m.snoozedUntil > now;
  const known = useMemo(() => correspondents(state.messages), [state.messages]);
  const decisionFor = (mail: Mail): InboxDecision => {
    const summaryDecision = "inboxDecision" in mail ? mail.inboxDecision : undefined;
    const decision = summaryDecision ?? inboxDecision(mail, state.rules);
    const teachId = decision.matchedUserTeachId;
    const tab = protectCorrespondent("inboxTab" in mail ? mail.inboxTab : decision.tab, mail, known, state.rules, !!teachId);
    if (teachId && tab !== "primary" && mail.direction !== "sent" && isCorrespondent(known, mail)) {
      return { tab, source: "teach", detail: teachId };
    }
    return tab === decision.tab ? decision : { tab, source: tab === "primary" ? "correspondent" : "pattern" };
  };
  const decisions = useMemo(() => new Map(state.messages.map((mail) => [mail.id, decisionFor(mail)])),
    [state.messages, state.rules, known]);
  const inboxPlacement = (mail: Mail) => decisions.get(mail.id) ?? decisionFor(mail);
  const tabOf = (mail: Mail) => inboxPlacement(mail).tab;
  const search = useMailSearch(query, state.accounts, state.messages, api, state.draftToken);
  const searchAccount = accountFilter === "all" ? undefined : state.accounts.find((a) => a.id === accountFilter);
  const showSearchDrafts = !!query.trim() && (view === "all" || view === "drafts") &&
    readFilter === "all" && relevanceFilter === "all" && labelFilter === "all";
  const hasSearchDrafts = showSearchDrafts && search.drafts.some(draft => accountFilter === "all" || draft.accountId === accountFilter);
  const draftOpeningAllowed = !navigationBlocked && !contextMenu && !palette;
  const draftOpenGuard = useRef(false);
  useLayoutEffect(() => { draftOpenGuard.current = draftOpeningAllowed; });
  const outboxGeneration = composeGeneration.current;
  const outboxOpenContext = useRef({ allowed: false, scheduled: false, accounts: state.accounts });
  useLayoutEffect(() => { outboxOpenContext.current = { allowed: draftOpeningAllowed && !composeBusy, scheduled: scheduledOpen && !composeBusy && !updateInstalling && !settingsModal && !workModal, accounts: state.accounts }; });
  const openOutboxDraft = (draft: Draft) => {
    const context = outboxOpenContext.current;
    if (context.allowed && outboxGeneration === composeGeneration.current && !draftSession.current &&
      context.accounts.some(account => account.id === draft.accountId)) openCompose(draft);
    else setNotice("Send was cancelled. The restored draft is saved in Drafts; your current view is unchanged.");
  };
  const openScheduledDraft = (draft: Draft) => {
    const context = outboxOpenContext.current;
    if (context.scheduled && outboxGeneration === composeGeneration.current && !draftSession.current &&
      context.accounts.some(account => account.id === draft.accountId)) {
      setScheduledOpen(false); openCompose(draft);
    } else setNotice("The restored draft is saved in Drafts; your current view is unchanged.");
  };
  const openSavedDraft = (draft: Draft) => {
    if (!draftOpenGuard.current || draftSession.current || sendLock.current || draftLock.current || attachmentTask.current) return;
    openCompose(draft);
  };
  // Keep list sorting out of draft keystrokes, selection and unrelated toolbar
  // changes. Expired snoozes still invalidate on the next render.
  const expiredSnooze = state.messages.reduce((latest, mail) => mail.snoozedUntil !== null && mail.snoozedUntil <= now ? Math.max(latest, mail.snoozedUntil) : latest, 0);
  const inboxSource = useMemo(() => accountFilter === "all" && inboxPreferences.excludedAccounts.length
    ? state.messages.filter(mail => !inboxPreferences.excludedAccounts.includes(mail.accountId)) : state.messages,
    [state.messages, accountFilter, inboxPreferences.excludedAccounts]);
  const listSource = view === "inbox" ? inboxSource : state.messages;
  const accountForInboxMail = (mail: Mail) => inboxPreferences.excludedAccounts.includes(mail.accountId) ? mail.accountId : "all";
  const filtered = useMemo(() => waitingView ? [] : filterMail(listSource, navigation.location, activeLabel, Date.now(), undefined, tabOf, search.matches),
    [listSource, waitingView, view, tab, accountFilter, labelFilter, folder, readFilter, relevanceFilter, sort, query, activeLabel, decisions, search.matches, expiredSnooze]);
  const emptyBeforeListControls = !filtered.length && !filterMail(listSource, {
    view, tab, accountFilter, query: "", readFilter: "all", relevanceFilter: "all", sort: "newest",
  }, undefined, now, undefined, tabOf).length;
  const openMessage = opened ? state.messages.find((m) => m.id === selectedId &&
    state.accounts.some((account) => account.id === m.accountId)) : undefined;
  const readerExcluded = !!openMessage && excludedFromInbox(navigation.location, openMessage);
  useEffect(() => {
    if (readerExcluded) navigation.update(current => current.selectedId === selectedId
      ? { ...current, selectedId: null, opened: false } : current);
  }, [readerExcluded, selectedId, navigation]);
  const selected = opened
    ? readerExcluded ? undefined : openMessage
    : filtered.find((m) => m.id === selectedId) || filtered[0];
  const accountOf = (m: Mail) =>
    state.accounts.find((a) => a.id === m.accountId);
  const selectedAccount = selected && accountOf(selected);
  const currentReplySource = compose ? replyContext ? state.messages.find(mail => mail.id === replyContext.id && mail.accountId === compose.accountId &&
    mail.accountId === replyContext.accountId && mail.messageId === compose.inReplyTo) : replySource(state.messages, compose) : undefined;
  const hydratedReply = useMailBody(currentReplySource || undefined, api);
  const [replyHost, setReplyHost] = useState<HTMLElement | null>(null);
  const [replyPoppedOut, setReplyPoppedOut] = useState(false);
  const [poppedScheduleAt, setPoppedScheduleAt] = useState<number>();
  useEffect(() => { if (!compose) { setReplyPoppedOut(false); setPoppedScheduleAt(undefined); } }, [compose]);
  // A reply opens inline under its email in the mail reader, as in Gmail.
  const inlineReply = !!(compose && hydratedReply.mail && !replyPoppedOut && replyHost?.closest(".mail-view"));
  const placeComposer = (panel: ReactNode) => inlineReply && replyHost ? createPortal(panel, replyHost) : panel;
  // Inbox total for the sidebar and unread counts for each category tab.
  const inboxMail = inboxSource.filter((m) => m.direction !== "sent" && !m.archived && !isSnoozed(m) && !m.handled &&
    matchesLabel(m, activeLabel) && (accountFilter === "all" || accountFilter === m.accountId));
  const tabUnread = new Map<InboxTab, number>();
  const attentionCount = inboxMail.filter(mail => needsAttention(mail, tabOf(mail))).length;
  for (const m of inboxMail) if (m.unread) tabUnread.set(tabOf(m), (tabUnread.get(tabOf(m)) ?? 0) + 1);
  const snoozedCount = state.messages.filter(
    (m) => m.direction !== "sent" && !m.archived && isSnoozed(m) && matchesLabel(m, activeLabel),
  ).length;
  const handledCount = state.messages.filter(
    (m) => m.direction !== "sent" && !m.archived && !isSnoozed(m) && m.handled && matchesLabel(m, activeLabel),
  ).length;
  const executeAction = async <T,>(task: () => Promise<T>, success?: string, localUndo?: (result: T) => LocalMailUndo | undefined) => {
    try {
      const result = await task().catch(async (error: unknown) => {
        if (!(error instanceof Error) || !error.message.includes("Wait for the current send to finish.")) throw error;
        await new Promise((resolve) => setTimeout(resolve, 1500));
        return task();
      });
      const undo = localUndo?.(result);
      if (undo) setLastUndo(undo);
      if (success) {
        pushToast(success, "success", undo ? `undo:${undo.token}` : undefined, undefined, undo);
        try { await reload(); }
        catch { setNotice(`${success} Inbox refresh failed. Refresh the inbox separately.`); }
      } else await reload();
    } catch (error) {
      setNotice(error instanceof Error ? error.message : "Action failed.");
    }
  };
  const scopeBusy = (scope: ActionScope) => backgroundActions.blocked(scope) ||
    (exclusiveScope(scope) && (mailWorkPending || pendingReads.current.size > 0)) ||
    (scope.kind === "accounts" && state.accounts.some(account => accountBusy(account.id))) ||
    (scope.kind === "account" && accountBusy(scope.accountId));
  const perform = async (scope: ActionScope, task: () => Promise<unknown>, success?: string) => {
    if (scopeBusy(scope)) return;
    await backgroundActions.run(scope, () => executeAction(task, success));
  };
  const performMail = <T,>(mail: MailIdentity, task: () => Promise<T>, success?: string, localUndo?: (result: T) => LocalMailUndo | undefined) => {
    if (mailBusy(mail)) return;
    return mailMutations.run(mail, () => executeAction(task, success, localUndo));
  };
  const changeMessage = (
    mail: Mail,
    action: "read" | "unread" | "inbox" | "archive" | "snooze" | "unsnooze" | "pin" | "unpin" | "handle" | "unhandle",
    until?: number,
  ) =>
    performMail(mail, () =>
      api<LocalMailActionResponse>(`/messages/${encodeURIComponent(mail.id)}`, "PATCH", {
        action,
        until,
      }),
      action === "archive" ? "Email archived." : action === "unsnooze" ? "Email returned to inbox." :
        action === "pin" ? "Email pinned." : action === "unpin" ? "Email unpinned." :
        action === "snooze" ? "Email snoozed." : action === "handle" ? "Marked handled. It stays in your provider's Inbox." :
        action === "unhandle" ? "Email returned to inbox." : undefined,
      result => result.undo,
    );
  const undoLocalAction = async (receipt: LocalMailUndo) => {
    if (mailBusy(receipt) || syncing || toolbarBlocked || undoLock.current) return;
    undoLock.current = true;
    consumeUndo(receipt.token);
    setLastUndo(current => current?.token === receipt.token ? null : current);
    try {
      await performMail(receipt, async () => {
        try { await api(`/messages/${encodeURIComponent(receipt.id)}/undo`, "POST", { accountId: receipt.accountId, token: receipt.token }); }
        catch (error) { throw new Error(`Undo was not confirmed and was not retried. Refresh mail before acting again. ${error instanceof Error ? error.message : ""}`); }
      }, "Local action undone.");
    } finally { undoLock.current = false; }
  };
  const markRead = (mail: Mail) => {
    if (mail.direction === "sent" || bulkBatch.has(mail) || mailMutations.has(mail)) return;
    void markMailRead(mail, pendingReads.current, async () => {
      setReading(new Set(pendingReads.current));
      const patchRead = () => api(`/messages/${encodeURIComponent(mail.id)}`, "PATCH", { action: "read" });
      await patchRead().catch(async (error: unknown) => {
        if (!(error instanceof Error) || !error.message.includes("Wait for the current send to finish.")) throw error;
        await new Promise((resolve) => setTimeout(resolve, 1500));
        await patchRead();
      });
      // Ignore state snapshots requested before the provider confirmed this read.
      ++loadRevision.current;
      setState((current) => ({ ...current, messages: current.messages.map((message) =>
        message.id === mail.id && message.accountId === mail.accountId && message.remoteId === mail.remoteId
          ? { ...message, unread: false, labelIds: message.labelIds?.filter((id) => id !== "UNREAD") }
          : message) }));
      void reload().catch(() => setNotice("Email marked as read. Inbox refresh failed. Refresh the inbox separately."));
    }).catch((error: unknown) => setNotice(
      error instanceof Error ? `${error.message} Use Mark as read or reopen the email to retry.`
        : "Could not mark this email as read. Use Mark as read or reopen it to retry.",
    )).finally(() => setReading(new Set(pendingReads.current)));
  };
  const trashUnavailable = (mail: Mail) => mail.archived && accountOf(mail)?.provider !== "gmail" && accountOf(mail)?.provider !== "microsoft" && !mail.messageId
    ? "Move to Trash is unavailable for this archived email because its Message-ID is missing. Move it in your provider."
    : undefined;
  const moveUnavailable = (mail: Mail) => mail.direction === "sent" ? "Not available for sent mail"
    : accountOf(mail)?.provider === "gmail" ? "Gmail accounts use labels"
    : accountOf(mail)?.provider === "microsoft" ? "Folders are not available for Outlook accounts yet"
    : mail.archived && !mail.mailbox ? "Open this email's folder, then move it" : undefined;
  // A confirmed move changes the open folder, so its coverage line is checked again.
  const [folderMoves, setFolderMoves] = useState(0);
  const moveToFolder = async (mail: Mail, target: ImapFolder) => {
    if (mailBusy(mail) || syncing || moveUnavailable(mail)) return;
    setFolderDialog(null);
    await performMail(mail, async () => {
      try { await api(`/messages/${encodeURIComponent(mail.id)}/move`, "POST", { path: target.path }); setFolderMoves((count) => count + 1); }
      finally { void reload().catch(() => {}); }
    }, "Email moved.");
  };
  const openFolder = (accountId: string, target: ImapFolder) => {
    setFolderDialog(null);
    const patch: Partial<MailLocation> = target.role === "inbox"
      ? { page: "mail", view: "inbox", accountFilter: accountId, labelFilter: "all", folder: "", selectedId: null, opened: false }
      : { page: "mail", view: "all", accountFilter: accountId, labelFilter: "all", folder: target.path, selectedId: null, opened: false };
    if (compose) leaveCompose({ type: "visit", patch, search: false });
    else navigation.visit(patch);
  };
  const folderAccount = searchAccount && searchAccount.provider !== "gmail" && searchAccount.provider !== "microsoft" ? searchAccount : undefined;
  const folderTitle = folder && (folderAccount ? folderFavorites.of(folderAccount.id).find((item) => item.path === folder)?.name : undefined) || folder;
  const moveToTrash = async (mail: Mail) => {
    if (mailBusy(mail) || syncing || trashUnavailable(mail)) return;
    // Confirmation is complete. Provider work must not hold its modal open.
    setTrashMail(null);
    await performMail(mail, async () => {
      try { await api(`/messages/${encodeURIComponent(mail.id)}`, "PATCH", { action: "trash" }); }
      catch (error) { throw new Error(`${error instanceof Error ? error.message : "Move to Trash could not be confirmed."} Check your provider before trying again.`); }
      ++loadRevision.current;
      setState(current => ({ ...current, messages: current.messages.filter(message =>
        !(message.id === mail.id && message.accountId === mail.accountId && message.remoteId === mail.remoteId)) }));
      navigation.update(current => current.selectedId === mail.id ? { ...current, opened: false } : current);
    }, "Email moved to Trash.");
  };
  const openMail = (mail: Mail, context: Partial<MailLocation> = {}) => {
    if (navigationBlocked || settings) return;
    navigation.update((current) => ({ ...current, ...context, selectedId: mail.id, opened: true }));
    markRead(mail);
  };
  const openReaderMail = (mail: Mail | undefined) => {
    if (!mail || navigationBlocked || contextMenu) return;
    readerFocusPending.current = true;
    openMail(mail);
  };
  const mailDestination = (mail: Mail): Partial<MailLocation> => {
    const view = mail.direction === "sent" ? "sent" : mail.archived ? "archive" : isSnoozed(mail) ? "snoozed" : mail.handled ? "handled" : "inbox";
    return { view, tab: tabOf(mail), accountFilter: view === "inbox" ? accountForInboxMail(mail) : "all",
      folder: "", savedViewId: undefined, labelFilter: "all", query: "", readFilter: "all", relevanceFilter: "all" };
  };
  const jumpTo = (mail: Mail) => openMail(mail, mailDestination(mail));
  const openReminderMail = (id: string) => {
    if (navigationBlocked) return;
    const mail = state.messages.find(item => item.id === id);
    if (!mail || !navigate({ ...mailDestination(mail), selectedId: mail.id, opened: true })) return;
    readerFocusPending.current = true;
    markRead(mail);
  };
  const requestNotificationMail = useCallback((id: string) => {
    // Refresh before resolving the exact accepted ID; never choose the newest snapshot row.
    void reload().then(() => setNotificationTargets((ids) => ids.includes(id) ? ids : [...ids, id]))
      .catch(() => setNotice("Could not open the notified email. Refresh the inbox and try again."));
  }, [reload, setNotice]);
  useEffect(() => window.desktop?.notifications?.onOpen(requestNotificationMail), [requestNotificationMail]);
  const notifyMissedSchedules = useCallback((count: number) => { window.desktop?.notifications?.missed(count); }, []);
  useEffect(() => {
    if (!loaded || composeBusy || syncing || navigationBlocked || contextMenu || palette || !notificationTargets.length) return;
    const id = notificationTargets[0];
    setNotificationTargets((ids) => ids.slice(1));
    const mail = state.messages.find((mail) => mail.id === id && state.accounts.some((account) => account.id === mail.accountId));
    if (!mail) { setNotice("The notified email is no longer available on this device."); return; }
    const destination = mail.archived ? "archive" : isSnoozed(mail) ? "snoozed" : mail.handled ? "handled" : "inbox";
    navigation.visit({ page: "mail", view: destination,
      tab: tabOf(mail), accountFilter: destination === "inbox" ? accountForInboxMail(mail) : "all", labelFilter: "all", query: "", readFilter: "all", relevanceFilter: "all",
      selectedId: mail.id, opened: true });
    setSearching(false);
    readerFocusPending.current = true;
    markRead(mail);
  });
  const openWorkSource = (mail: Mail) => {
    if (navigationBlocked || settings || (accountFilter !== "all" && mail.accountId !== accountFilter) || !state.accounts.some((account) => account.id === mail.accountId)) return;
    if (opened && selectedId === mail.id) {
      readerRef.current?.parentElement?.scrollTo({ top: 0, behavior: "instant" });
      readerRef.current?.querySelector<HTMLElement>(".message")?.focus({ preventScroll: true });
    } else readerFocusPending.current = true;
    openMail(mail);
  };
  const openTracking = (mail: Mail) => {
    if (!navigationBlocked) setQuickSource(mail.id);
  };
  const openMeeting = (mail: Mail) => {
    if (!navigationBlocked) setMeetingMail(mail);
  };
  const closeReader = () => { listFocusPending.current = true; setOpened(false); };
  const forwardMail = async (mail: Mail) => {
    if (forwardRequest.current || draftSession.current || compose || mailBusy(mail) || updateInstalling) return;
    const request = { source: mail, generation: composeGeneration.current, valid: true, context: JSON.stringify(navigation.location) };
    forwardRequest.current = request;
    await mailMutations.run(mail, async () => {
      try {
        const draft = await api<Draft>(`/messages/${encodeURIComponent(mail.id)}/forward`, "POST", {});
        if (request.valid && request.generation === composeGeneration.current && !draftSession.current) openCompose(draft);
        else {
          setNotice("Forward finished in the background. Check Drafts for recovery. No mail was sent.");
          void reload().catch(() => {});
        }
      }
      catch { setNotice("Forward could not be prepared. No mail was sent."); }
      finally { forwardRequest.current = null; }
    });
  };
  const startCompose = (reply?: Mail, all = false) => {
    if (!state.accounts.length) {
      openAccountSetup();
      return;
    }
    if (compose || updateInstalling) return;
    const accountId = reply?.accountId ||
      (accountFilter !== "all" ? accountFilter : state.accounts[0].id);
    openCompose(initialCompose(accountId, state.composePreferences ?? emptyComposePreferences, {
      accountId:
        reply?.accountId ||
        (accountFilter !== "all" ? accountFilter : state.accounts[0].id),
      ...(reply ? replyRecipients(reply, state.accounts.map((account) => account.email), all) : { to: [] }),
      subject: reply
        ? /^re:/i.test(reply.subject)
          ? reply.subject
          : `Re: ${reply.subject}`
        : "",
      body: "",
      inReplyTo: reply?.messageId,
      threadId: reply?.threadId,
      references: reply?.messageId
        ? [
            ...(reply.references || [])
              .filter((v) => v !== reply.messageId)
              .slice(-99),
            reply.messageId,
          ]
        : reply?.references,
    }), reply);
  };
  const archive = (mail: Mail) => {
    if (mailBusy(mail)) return;
    void changeMessage(mail, "archive");
    if (selectedId === mail.id) setOpened(false);
  };
  const neighbours = opened && selected
    ? filterMail(listSource, navigation.location, activeLabel, now, selected.id, tabOf, search.matches) : filtered;
  const neighbourIndex = neighbours.findIndex((mail) => mail.id === selected?.id);
  const previousMail = neighbours[neighbourIndex - 1];
  const nextMail = neighbours[neighbourIndex + 1];
  type MailMenuId = "open" | "read" | "unread" | "inbox" | "pin" | "handle" | "unhandle" | "reply" | "reply-all" | "forward-mail" | "archive" | "move" | "snooze" | "unsnooze" | "trash" | "track" | "meeting" | "teach" | "move-tab";
  const busyReason = composeBusy ? "Another action is in progress" : syncing ? "Mail is syncing" : undefined;
  // Why a mailbox-state action is unavailable; undefined while it can run.
  const mailActionReason = (mail: Mail) =>
    mail.archived ? "Already archived" : mail.direction === "sent" ? "Not available for sent mail" : mailBusy(mail) ? "This email has an action in progress" : busyReason;
  // One list of actions feeds the native menu on the desktop and the drawn menu elsewhere.
  const mailMenuActions = (mail: Mail): (MenuAction & { id: MailMenuId })[] => [
    { id: "open", label: "Open", key: shortcut("open"), run: () => openMail(mail) },
    { id: "read", key: shortcut("read"), label: reading.has(mail.id) ? "Marking as read…" : "Mark as read", disabled: mailBusy(mail) || mail.direction === "sent" || !mail.unread || reading.has(mail.id),
      description: mail.direction === "sent" ? "Sent mail is already read" : reading.has(mail.id) ? "Update in progress" : !mail.unread ? "Already read" : mailBusy(mail) ? "An action is pending for this email" : undefined, run: () => markRead(mail) },
    { id: "unread", key: shortcut("unread"), label: "Mark as unread", disabled: mailBusy(mail) || syncing || mail.direction === "sent" || mail.unread || reading.has(mail.id),
      description: mail.direction === "sent" ? "Not available for sent mail" : mail.unread ? "Already unread" : reading.has(mail.id) ? "Update in progress" : busyReason, run: () => void changeMessage(mail, "unread") },
    { id: "inbox", key: shortcut("inbox"), label: "Move to Inbox", disabled: mailBusy(mail) || syncing || !mail.archived || mail.direction === "sent",
      description: mail.direction === "sent" ? "Not available for sent mail" : !mail.archived ? "Already in Inbox" : busyReason, run: () => void changeMessage(mail, "inbox") },
    { id: "pin", key: shortcut("pin"), label: mail.pinned ? "Unpin email" : "Pin email", disabled: mailBusy(mail), description: mailBusy(mail) ? "An action is pending for this email" : undefined, run: () => void changeMessage(mail, mail.pinned ? "unpin" : "pin") },
    { id: "reply", label: "Reply", key: shortcut("reply"), disabled: composeBusy, description: composeBusy ? "Another action is in progress" : undefined, separator: true, run: () => startCompose(mail) },
    { id: "reply-all", key: shortcut("replyAll"), label: "Reply all", disabled: composeBusy, description: composeBusy ? "Another action is in progress" : undefined, run: () => startCompose(mail, true) },
    { id: "forward-mail", label: "Forward message", key: shortcut("forwardMail"), disabled: mailBusy(mail) || !!forwardRequest.current, run: () => void forwardMail(mail) },
    { id: "archive", label: "Archive", key: shortcut("done"), disabled: mailBusy(mail) || syncing || mail.archived || mail.direction === "sent", description: mailActionReason(mail), separator: true, run: () => archive(mail) },
    { id: "move", label: "Move to folder…", disabled: mailBusy(mail) || syncing || !!moveUnavailable(mail), description: moveUnavailable(mail) ?? (mailBusy(mail) ? "An action is pending for this email" : busyReason), run: () => setFolderDialog({ mode: "move", mail }) },
    mail.handled
      ? { id: "unhandle" as const, label: "Return to inbox (undo Handled)", disabled: mailBusy(mail), description: mailBusy(mail) ? "An action is pending for this email" : undefined, run: () => void changeMessage(mail, "unhandle") }
      : { id: "handle" as const, label: "Mark handled", disabled: mailBusy(mail) || mail.archived || mail.direction === "sent", description: mailActionReason(mail) ?? "Leaves the Inbox in this app only", run: () => void changeMessage(mail, "handle") },
    { id: "snooze", label: "Snooze", key: shortcut("snooze"), disabled: mailBusy(mail) || syncing || mail.archived || mail.direction === "sent", description: mailActionReason(mail), run: () => showSnooze(mail) },
    ...(isSnoozed(mail) ? [{ id: "unsnooze" as const, label: "Return to inbox", disabled: mailBusy(mail) || syncing, description: busyReason, run: () => void changeMessage(mail, "unsnooze") }] : []),
    { id: "trash", label: "Move to Trash", disabled: mailBusy(mail) || syncing || !!trashUnavailable(mail), description: trashUnavailable(mail) ?? (mailBusy(mail) ? "An action is pending for this email" : busyReason), run: () => setTrashMail(mail) },
    { id: "track", label: "Track work", disabled: composeBusy || navigationBlocked, description: composeBusy ? "Another action is in progress" : navigationBlocked ? "Not available right now" : undefined, run: () => openTracking(mail) },
    { id: "meeting", label: "Schedule meeting", disabled: composeBusy || navigationBlocked, description: composeBusy ? "Another action is in progress" : navigationBlocked ? "Not available right now" : undefined, run: () => openMeeting(mail) },
    { id: "move-tab", label: "Move to tab", disabled: mailBusy(mail) || syncing || mail.archived || !!mail.handled || mail.direction === "sent",
      description: mail.handled ? "Return this email to the Inbox first" : mailActionReason(mail), separator: true, run: () => setMoveTabMail(mail) },
    { id: "teach", label: "Teach sorting", key: shortcut("teach"), disabled: composeBusy || syncing, description: busyReason, run: () => setTeach(mail) },
  ];
  const showMailMenu = (event: ReactMouseEvent<HTMLElement> | ReactKeyboardEvent<HTMLElement>, mail: Mail, select = true) => {
    if (compose) return;
    if (select) setSelectedId(mail.id);
    const request = mailMenuRequest(event, mail.id);
    const native = window.desktop?.mailMenu;
    if (!native) { setContextMenu(request); return; }
    const actions = mailMenuActions(mail);
    void native(actions.map(({ id, label, key, disabled, separator }) => ({ id, label, enabled: !disabled, accelerator: key, separator })),
      { x: Math.round(request.x), y: Math.round(request.y) })
      .then((chosen) => actions.find((action) => action.id === chosen)?.run());
  };
  const mailMenuKey = (event: ReactKeyboardEvent<HTMLElement>, mail: Mail, select = true) => {
    if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
      event.stopPropagation();
      showMailMenu(event, mail, select);
    }
  };
  // Where F6 lands in each window region; null skips a hidden region or one
  // with nothing safe to focus.
  const usable = (element: HTMLElement | null | undefined) =>
    element && !element.closest("[inert]") ? element : null;
  const regionTarget = (region: Region): HTMLElement | null => {
    if (region === "sidebar")
      return usable(document.querySelector<HTMLElement>('#sidebar:not([inert]) button[aria-current="page"]')) ??
        usable(document.querySelector<HTMLElement>('#sidebar:not([inert]) button:not(:disabled), #sidebar:not([inert]) a[href]'));
    if (region === "search")
      return usable(searchRef.current && !searchRef.current.disabled ? searchRef.current : null);
    if (region === "list") {
      if (contactsView) return usable(document.querySelector<HTMLElement>('.contacts-page input[type="search"], .contacts-page section button:not(:disabled)'));
      const list = usable(listRef.current);
      if (!list) return null;
      return usable(selected ? document.getElementById(`mail-${selected.id}`) : null) ??
        usable(list.querySelector<HTMLElement>(".message")) ??
        usable(list.querySelector<HTMLElement>(".row:not(:disabled)")) ??
        list;
    }
    if (!opened) return null;
    const pane = usable(document.querySelector<HTMLElement>(".reader-pane"));
    return pane
      ? usable(pane.querySelector<HTMLElement>(".message")) ?? usable(pane.querySelector<HTMLElement>(".reader-scroll")) ?? pane
      : null;
  };
  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      const prefix = gmailPrefix.current;
      gmailPrefix.current = { key: "", at: 0 };
      if (settingsModal || workModal || quickSource || meetingMail || updateInstalling || contextMenu || event.defaultPrevented || event.isComposing ||
        event.repeat && !["ArrowUp", "ArrowDown"].includes(event.key)) return;
      // Keys from styled mail are retargeted to its shadow host; the original
      // target keeps links and privacy controls inside the mail interactive.
      const target = event.composedPath?.()[0] ?? event.target;
      if (event.key.toLowerCase() === "k" && !event.altKey && !event.shiftKey &&
        (interactionPlatform() === "darwin" ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey)) {
        if (!toolbarBlocked && !settings) { event.preventDefault(); setFiltersOpen(false); if (compose) leaveCompose({ type: "commands" }); else setPalette((value) => !value); }
        return;
      }
      if (palette) return;
      // F6/Shift+F6 cycles the visible window regions; dialogs, the composer
      // and fields other than the search box keep their own key scope.
      if (event.key === "F6" && !event.ctrlKey && !event.metaKey && !event.altKey) {
        if (navigationBlocked || (target instanceof HTMLElement && (target.closest('[role="dialog"]') ||
          (target !== searchRef.current && target.closest('input, textarea, select, [role="combobox"], [contenteditable]:not([contenteditable="false"])'))))) return;
        const next = nextRegion(regionOrder.filter((region) => regionTarget(region) !== null),
          regionOf(document.activeElement), event.shiftKey ? -1 : 1);
        if (!next) return;
        event.preventDefault();
        const element = regionTarget(next)!;
        element.focus({ preventScroll: true });
        if (element.matches(".row, .message")) element.scrollIntoView?.({ block: "nearest" });
        return;
      }
      if (settings && target instanceof HTMLElement && target.closest("[data-interaction-settings]") &&
        event.key === "Escape" && !event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey &&
        !compose && !teach && !snooze && !trashMail && !shortcuts && !labelMail && !connecting) {
        event.preventDefault(); setSettings(false); return;
      }
      const sizeStep = textSizeShortcut(event);
      if (sizeStep !== null && !(target instanceof HTMLElement && target.closest("[data-interaction-settings]"))) {
        event.preventDefault();
        setTextScale((current) => {
          const next = sizeStep === 0 ? 1 : Math.min(1.5, Math.max(0.8, Math.round((current + sizeStep * 0.1) * 10) / 10));
          try { localStorage.setItem("emc2.text-scale", String(next)); } catch { /* Session choice still applies. */ }
          return next;
        });
        return;
      }
      const sequence = prefix.key && Date.now() - prefix.at < 1500 ? prefix.key : "";
      const action = interactionActions.find(({ id }) => matches(event, id, interaction, interactionPlatform(), !!compose, sequence))?.id;
      const element = target instanceof HTMLElement ? target : null;
      const editing = element?.closest('input, textarea, select, [role="combobox"], [contenteditable]:not([contenteditable="false"]), [data-interaction-settings]');
      const dialog = element?.closest('dialog, [role="dialog"]');
      const sequenceScope = !toolbarBlocked && !editing && !element?.closest('[role="menu"]') &&
        (!dialog || compose && dialog.matches('.compose-dialog, [data-dialog-panel~="compose-dialog"]') || settings && dialog.matches('.settings-dialog, [data-dialog-panel~="settings-dialog"]'));
      // Invalid sequences never fall through to mutations, while editors keep their keys.
      if (sequence && !action && sequenceScope && event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) { event.preventDefault(); return; }
      const prefixKey = event.key.toLowerCase();
      const allowedSequences = settings ? ["search", "privacy", "back", "forward", "settings"] :
        compose ? ["search", "privacy", "back", "forward", "settings", "help", "compose", "sidebar"] : null;
      if (!action && sequenceScope && !event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey &&
        !event.getModifierState?.("AltGraph") && interactionActions.some(({ id }) =>
          (!allowedSequences || allowedSequences.includes(id)) && interaction.shortcuts[id].prefix === prefixKey)) {
        event.preventDefault(); gmailPrefix.current = { key: prefixKey, at: Date.now() }; return;
      }
      if (settings && !toolbarBlocked && !(target instanceof HTMLElement && target.closest("[data-interaction-settings]"))) {
        if (action === "search") {
          event.preventDefault();
          navigate({ page: "mail", view: "all", readFilter: "all", relevanceFilter: "all", labelFilter: "all", query: "", selectedId: null, opened: false });
          setSearching(true);
          settingsSearchPending.current = true;
          return;
        }
        if (action === "privacy") { event.preventDefault(); togglePrivacy(); return; }
      }
      if (compose && !toolbarBlocked && action === "search") { event.preventDefault(); showSearch(); return; }
      if (compose && !toolbarBlocked && action === "privacy") { event.preventDefault(); togglePrivacy(); return; }
      if (target instanceof HTMLElement && (target.isContentEditable ||
        ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName) || target.closest('[role="combobox"]'))) return;
      if (target instanceof HTMLElement && target.tagName === "BUTTON" && target.getAttribute("role") === "combobox") return;
      if (event.key === "Escape" && !event.ctrlKey && !event.metaKey && !event.altKey) {
        if (compose) return;
        if (snooze) { closeSnooze(); return; }
        if (trashMail) { setTrashMail(null); return; }
        setOpened(false); setTeach(null); setSnooze(null); setShortcuts(false);
        setLabelMail(null); if (settings) setSettings(false);
        return;
      }
      if (compose) {
        if (action === "back" || action === "forward") { event.preventDefault(); travel(action === "back" ? -1 : 1); }
        else if (action === "settings") { event.preventDefault(); setSettings(value => !value); }
        else if (action === "help") { event.preventDefault(); leaveCompose({ type: "shortcuts" }); }
        else if (action === "compose") { event.preventDefault(); leaveCompose({ type: "new" }); }
        else if (action === "sidebar") { event.preventDefault(); toggleSidebar(); }
        return;
      }
      if (toolbarBlocked || teach || snooze || trashMail || shortcuts || labelMail || connecting) return;
      if (action === "back" || action === "forward") {
        event.preventDefault(); travel(action === "back" ? -1 : 1); return;
      }
      if (settings && action !== "settings") return;
      if (!navigationBlocked && !settings && !(target instanceof HTMLElement && target.closest('[role="dialog"], [role="menu"]'))) {
        const destinations = { goInbox: "inbox", goSent: "sent", goDrafts: "drafts", goAll: "all", goPinned: "all", goSnoozed: "snoozed" } as const;
        if (action && action in destinations) {
          event.preventDefault();
          navigate({ page: "mail", view: destinations[action as keyof typeof destinations], accountFilter: "all",
            query: action === "goPinned" ? "is:pinned" : "", readFilter: "all", relevanceFilter: "all", labelFilter: "all", opened: false, selectedId: null });
          return;
        }
        if (action === "returnToList" && opened) { event.preventDefault(); closeReader(); return; }
      }
      if (action === "sidebar" && !(target instanceof HTMLElement && target.closest('[role="dialog"], [role="menu"]'))) { event.preventDefault(); toggleSidebar(); return; }
      if (target instanceof HTMLElement && target.closest("#sidebar")) return;
      const draftControl = target instanceof HTMLElement && !!target.closest(".draft-list, .draft-tab-bar");
      const inbox = !draftControl && !settings && !nonMailView && view !== "drafts";
      const mailActions = !draftControl && (inbox || !settings && inlineWorkView && opened && !composeBusy);
      if (inbox && ["PageDown", "PageUp"].includes(event.key) &&
        !event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey) {
        event.preventDefault();
        const next = event.key === "PageDown" ? nextMail : previousMail;
        if (next) { if (opened) openReaderMail(next); else setSelectedId(next.id); }
        return;
      }
      if (inbox && !opened && ["ArrowDown", "ArrowUp"].includes(event.key) &&
        !event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey &&
        (!(target instanceof HTMLElement) || !target.closest("button, a, [role=button]") || target.closest(".row"))) {
        event.preventDefault();
        const next = event.key === "ArrowDown" ? nextMail : previousMail;
        if (next) setSelectedId(next.id);
        return;
      }
      if (action === "search") { event.preventDefault(); showSearch(); }
      else if (action === "settings") setSettings((value) => !value);
      else if (action === "help") setShortcuts(true);
      else if (action === "compose") startCompose();
      else if (action === "privacy") togglePrivacy();
      else if (inbox && action === "density") setDensity((value) => value === "comfortable" ? "compact" : "comfortable");
      else if (inbox && action === "important") switchView("inbox");
      else if (inbox && action === "other") nextTab();
      else if (target instanceof HTMLElement && target.closest(".row-actions") &&
        ["next", "previous", "open", "done", "reply", "replyAll", "forwardMail", "read", "unread", "inbox", "pin", "snooze", "teach"].includes(action ?? "")) return;
      else if (inbox && (action === "next" || action === "previous")) {
        event.preventDefault();
        const next = action === "next" ? nextMail : previousMail;
        if (next) { if (opened) openReaderMail(next); else setSelectedId(next.id); }
      } else if (inbox && action === "open" && selected &&
        (!(target instanceof HTMLElement) || !target.closest("button, a, [role=button]") || target.closest(".row"))) {
        event.preventDefault(); openMail(selected);
      } else if (mailActions && action === "done" && selected && !mailBusy(selected)) archive(selected);
      else if (mailActions && ["pin", "read", "unread", "inbox", "replyAll"].includes(action ?? "") && selected) {
        const id = action === "replyAll" ? "reply-all" : action;
        const command = mailMenuActions(selected).find(command => command.id === id);
        if (command && !command.disabled) { event.preventDefault(); command.run(); }
      }
      else if (mailActions && action === "forwardMail" && selected) void forwardMail(selected);
      else if (mailActions && action === "reply" && selected) startCompose(selected);
      else if (mailActions && action === "snooze" && selected) showSnooze(selected);
      else if (mailActions && action === "teach" && selected) setTeach(selected);
      else if (inbox && !event.ctrlKey && !event.metaKey && !event.altKey &&
        !(target instanceof HTMLElement && target.closest('input, textarea, select, [contenteditable]:not([contenteditable="false"])'))) {
        if (event.key === "Tab" && target === document.body) {
          event.preventDefault(); nextTab();
        } else if (!event.shiftKey && /^[0-9]$/.test(event.key)) {
          const account = state.accounts[Number(event.key) - 1];
          const nextAccount = event.key === "0" ? "all" : account?.id;
          if (nextAccount && nextAccount !== accountFilter) navigate({ accountFilter: nextAccount, labelFilter: "all", selectedId: null, opened: false });
        }
      }
    };
    const resetSequence = () => { gmailPrefix.current = { key: "", at: 0 }; };
    window.addEventListener("keydown", handler);
    window.addEventListener("blur", resetSequence);
    document.addEventListener("focusin", resetSequence);
    return () => {
      window.removeEventListener("keydown", handler);
      window.removeEventListener("blur", resetSequence);
      document.removeEventListener("focusin", resetSequence);
    };
  });
  useEffect(() => {
    const handle = (e: BeforeUnloadEvent) => {
      if (sendLock.current || draftAdmissionLock.current || attachmentTask.current || draftSession.current?.dirty || compose?.sendUnknown || eventDirty)
        e.preventDefault();
    };
    window.addEventListener("beforeunload", handle);
    return () => window.removeEventListener("beforeunload", handle);
  }, [compose, eventDirty]);
  const privacyWords = state.privacyWords ?? emptyPrivacyWords;
  // Owner names learned from every cached message, before the owner's own lists apply.
  // Mail updates rarely change learned names; reusing equal lists keeps the
  // privacy context, and every redacted span, from re-rendering on each update.
  const learnedNamesRef = useRef<string[]>([]), workNamesRef = useRef<string[]>([]);
  const learnedNames = useMemo(() => learnedNamesRef.current = sameNames(learnedNamesRef.current, learnedOwnerNames(state.accounts, state.messages)),
    [state.accounts, state.messages]);
  const workNames = useMemo(() => workNamesRef.current = sameNames(workNamesRef.current, workOwnerNames(state.accounts, state.messages)),
    [state.accounts, state.messages]);
  const ambientPrivateNames = useMemo(() => applyPrivacyWords([...collectPrivateNames(state.accounts), ...learnedNames], privacyWords),
    [state.accounts, learnedNames, privacyWords]);
  const workPrivateNames = useMemo(() => applyPrivacyWords([...ambientPrivateNames, ...workNames], privacyWords),
    [ambientPrivateNames, workNames, privacyWords]);

  // Pick the entrance once per pane so re-renders never restart its animation.
  // Beside the reader, the list keeps its pane while mail opens and closes.
  const paneKey = opened && selected && !split
    ? `mail:${selected.id}`
    : `list:${view}:${tab}:${accountFilter}:${labelFilter}:${readFilter}:${relevanceFilter}:${sort}`;
  const pane = useRef({ key: paneKey, motion });
  if (pane.current.key !== paneKey)
    pane.current = {
      key: paneKey,
      motion: paneKey.startsWith("mail:")
        ? "open"
        : pane.current.key.startsWith("mail:")
          ? "close"
          : motion,
    };
  const readerKey = opened && selected ? selected.id : null;
  // The light reading surface is a per-message preference: it resets when the
  // open email changes and only exists in the dark scheme. Keying it to the
  // message id resets it in the same render, so the next email never flashes.
  const [paperFor, setPaperFor] = useState<string | null>(null);
  const paper = scheme === "dark" && readerKey !== null && paperFor === readerKey;
  useLayoutEffect(() => {
    if (!opened) {
      if (listFocusPending.current) {
        listFocusPending.current = false;
        document.getElementById(`mail-${selected?.id}`)?.focus({ preventScroll: true });
      }
      return;
    }
    if (inlineWorkView) {
      readerRef.current?.parentElement?.scrollTo({ top: 0, behavior: "instant" });
      if (readerFocusPending.current) {
        readerFocusPending.current = false;
        readerRef.current?.querySelector<HTMLElement>(".message")?.focus({ preventScroll: true });
      }
      return;
    }
    const region = split ? readerRef.current : listRef.current;
    region?.scrollTo({ top: 0, behavior: "instant" });
    if (readerFocusPending.current) {
      readerFocusPending.current = false;
      region?.querySelector<HTMLElement>(".message")?.focus({ preventScroll: true });
    }
  }, [readerKey, opened, split, view]);
  useEffect(closeContextMenu, [paneKey, readerKey, settings, closeContextMenu]);
  const menuMail = contextMenu && state.messages.find((mail) => mail.id === contextMenu.mailId);
  const quickMail = quickSource ? state.messages.find((mail) => mail.id === quickSource && state.accounts.some((account) => account.id === mail.accountId)) : undefined;
  const privacyContext = useMemo(() => ({ on: privacy, revealed, toggle: toggleAddress,
    accounts: state.accounts, names: ambientPrivateNames, visible: privacyWords.visible }),
  [privacy, revealed, toggleAddress, state.accounts, ambientPrivateNames, privacyWords.visible]);
  useEffect(() => {
    if (contextMenu && !menuMail) closeContextMenu();
  }, [contextMenu, menuMail, closeContextMenu]);
  const filtersActive = readFilter !== "all" || relevanceFilter !== "all" ||
    sort !== "newest" || labelFilter !== "all";
  // The header in each window corner carries the window controls. macOS draws its
  // own lights over the top-left header, which only reserves room for them.
  const corner = (pane: "sidebar" | "main"): Corner => {
    const left = sidebarShown ? "sidebar" : "main";
    if (window.desktop?.platform === "darwin") return pane === left ? "reserve" : null;
    // The system caption buttons sit over the top-right corner.
    if (systemCaption) return pane === "main" ? "caption" : null;
    if (!drawsWindowControls) return null;
    return windowSide === "left" ? (pane === left ? "left" : null) : (pane === "main" ? "right" : null);
  };
  const sidebarToggle = (roomy || !sidebarShown) && (
    <button data-compose-access
      className="icon"
      id="sidebar-toggle"
      aria-label={sidebarShown ? "Hide sidebar" : "Show sidebar"}
      aria-expanded={sidebarShown}
      aria-controls="sidebar"
      title={`${sidebarShown ? "Hide" : "Show"} sidebar (${shortcut("sidebar")})`}
      onClick={toggleSidebar}
    >
      <SidebarIcon color="currentColor" size={16} />
    </button>
  );
  const privacyButton = (
    <button
      className={privacy ? "icon on" : "icon"}
      aria-label={privacy ? "Show personal information" : "Hide personal information"}
      aria-pressed={privacy}
      data-compose-access
      title={privacy ? `Personal information hidden (${shortcut("privacy")})` : `Hide personal information (${shortcut("privacy")})`}
      onClick={togglePrivacy}
    >
      {privacy ? <EyeOff color="currentColor" size={15} /> : <Eye color="currentColor" size={15} />}
    </button>
  );
  const imagesButton = (
    <button
      type="button"
      className={remoteImages ? "icon" : "icon on"}
      aria-label={remoteImages ? "Hide images" : "Show images"}
      aria-pressed={!remoteImages}
      data-compose-access
      title={remoteImages ? "Hide images in mail. Loading remote images can tell senders you opened their email." : privacy ? "Images hidden while personal information is hidden. Show images until privacy is turned on again" : "Images hidden. Show images in mail"}
      onClick={toggleRemoteImages}
    >
      {remoteImages ? <ImageIcon color="currentColor" size={15} /> : <ImageOff color="currentColor" size={15} />}
    </button>
  );
  const fullReader = opened && !split;
  const reminders = state.replyReminders ?? [];
  const reminderNow = useReminderClock(state.replyReminders);
  const reminderPreferences = state.replyReminderPreferences ?? replyReminderDefaults;
  const reminderDueCount = reminders.filter(item => !item.reply && item.dueAt <= reminderNow).length;
  const selectedReminder = selected ? reminderFor(selected, reminders) : undefined;
  const editingReminder = reminderEditor?.item && (reminders.find(item => item.id === reminderEditor.item!.id) ?? reminderEditor.item);
  const showInboxCategories = view === "inbox" && !query && !(fullReader && appearance.readerToolbar === "actions");
  const combinedReaderToolbar = fullReader && appearance.readerToolbar !== "separate";
  const actions = selected && (
    <MailActions
      mail={selected}
      opened={opened}
      reading={reading.has(selected.id)}
      busy={composeBusy}
      mutationBusy={mailBusy(selected)}
      syncing={syncing}
      snoozed={isSnoozed(selected)}
      trashUnavailable={trashUnavailable(selected)}
      shortcut={shortcut}
      paper={paper}
      onTogglePaper={scheme === "dark" ? () => setPaperFor(paper ? null : readerKey) : undefined}
      onTrash={() => setTrashMail(selected)}
      onRead={() => markRead(selected)}
      onUnread={() => void changeMessage(selected, "unread")}
      onInbox={() => void changeMessage(selected, "inbox")}
      onReply={() => startCompose(selected)}
      onArchive={() => archive(selected)}
      onSnooze={(event) => showSnooze(selected, event)}
      onRemind={selected.direction === "sent" ? () => setReminderEditor({ mail: selected, item: selectedReminder }) : undefined}
      reminderLabel={selectedReminder ? selectedReminder.reply ? "View cleared reminder" : "Edit no-reply reminder" : undefined}
      onUnsnooze={() => void changeMessage(selected, "unsnooze")}
      onPin={() => void changeMessage(selected, selected.pinned ? "unpin" : "pin")}
      onHandle={() => void changeMessage(selected, "handle")}
      onUnhandle={() => void changeMessage(selected, "unhandle")}
      onTrack={() => openTracking(selected)}
      onSchedule={() => openMeeting(selected)}
      onMoveTab={() => setMoveTabMail(selected)}
      onClose={closeReader}
      onPrevious={inlineWorkView ? undefined : () => openReaderMail(previousMail)}
      onNext={inlineWorkView ? undefined : () => openReaderMail(nextMail)}
      previousDisabled={navigationBlocked || !!contextMenu || !previousMail}
      nextDisabled={navigationBlocked || !!contextMenu || !nextMail}
    />
  );
  const reader = opened && selected && (
    <Reader
      state={state}
      mail={selected}
      onOpenDraft={openCompose}
      onReviewingUnsubscribe={setReviewingUnsubscribe}
      provider={selectedAccount?.provider}
      labels={state.labels}
      busy={composeBusy || syncing || !!compose}
      isMutationPending={mail => mailBusy(mail) || syncing}
      api={api}
      onOpen={inlineWorkView ? openWorkSource : jumpTo}
      onChanged={reload}
      onReply={() => startCompose(selected)}
      onReplyAll={() => startCompose(selected, true)}
      onForward={() => void forwardMail(selected)}
      onPin={() => void changeMessage(selected, selected.pinned ? "unpin" : "pin")}
      replyHostId={compose && !replyPoppedOut ? hydratedReply.mail?.id : undefined}
      onReplyHost={setReplyHost}
      paper={paper}
      onLabels={() => setLabelMail(selected)}
      decisionFor={inboxPlacement}
      onCorrectPlacement={() => setMoveTabMail(selected)}
      onRemoveAutoLabel={labelId => void performMail(selected, () => api(
        `/messages/${encodeURIComponent(selected.id)}/auto-label-exception`, "POST",
        { accountId: selected.accountId, labelId }), "Auto Label removed from this email.")}
      onUnsnooze={() => void changeMessage(selected, "unsnooze")}
      onUnhandle={() => void changeMessage(selected, "unhandle")}
      onChangeTime={(event) => showSnooze(selected, event)}
      onMenu={(event, mail) => showMailMenu(event, mail, false)}
      onMenuKey={(event, mail) => mailMenuKey(event, mail, false)}
    />
  );
  const readerSplit = split && !!reader;
  const historyControls = (
    <nav className="mail-navigation" aria-label="Mail history">
      <button data-compose-access type="button" aria-label="Back" title="Back" disabled={toolbarBlocked || !!contextMenu || (!!compose && composeBusy) || !(navigation.canBack || compose)} onClick={() => travel(-1)}>
        <ArrowLeft size={15} />
      </button>
      <button data-compose-access type="button" aria-label="Forward" title="Forward" disabled={toolbarBlocked || !!contextMenu || (!!compose && composeBusy) || !navigation.canForward} onClick={() => travel(1)}>
        <ArrowRight size={15} />
      </button>
    </nav>
  );
  const updateAppearance = (value: typeof appearance) => {
    if (!saveAppearance(value)) {
      setNotice("Appearance could not be saved on this device.");
      return false;
    }
    setAppearance(value);
    return true;
  };
  const paletteActions = {
    important: () => switchView("inbox"), search: showSearch, compose: () => startCompose(),
    settings: () => setSettings(true), privacy: togglePrivacy, help: () => setShortcuts(true),
    density: () => setDensity((value) => value === "comfortable" ? "compact" : "comfortable"),
    sidebar: toggleSidebar,
  };
  const findPinned = (scope: PinnedScope) => {
    navigate({ page: "mail", ...(scope === "all" || contactsView || waitingView ? { view: "all" as const } : {}), query: "is:pinned", selectedId: null, opened: false });
    setSearching(true);
    setFiltersOpen(false);
  };
  const paletteViews = ["attention", "actions", "calendar", "projects", "agents", "contacts", "sent", "waiting", "all"] as const;
  type PaletteId =
    | keyof typeof paletteActions
    | `view-${(typeof paletteViews)[number]}`
    | "drafts" | "archive-view" | "snoozed-view" | "pinned-view" | "pinned-all" | "sync"
    | `mail-${MailMenuId}`;
  // Extra search words keyed by command id, so an alias on a missing id fails to compile.
  const commandAliases: Partial<Record<PaletteId, string[]>> = {
    search: ["find"],
    compose: ["new", "write"],
    settings: ["preferences"],
    privacy: ["redact", "hide"],
    sidebar: ["navigation", "collapse"],
    help: ["keys"],
    sync: ["refresh"],
    "archive-view": ["archived"],
    "snoozed-view": ["later"],
    "mail-archive": ["done"],
    "mail-snooze": ["later"],
    "mail-trash": ["delete"],
    "mail-reply": ["answer"],
    "mail-teach": ["learn"],
  };
  // Actions on the selected email stay listed, disabled, when nothing is selected.
  const placeholderMailCommands: { id: Exclude<MailMenuId, "unsnooze">; label: string; key?: string }[] = [
    { id: "open", label: "Open", key: shortcut("open") },
    { id: "read", key: shortcut("read"), label: "Mark as read" },
    { id: "unread", key: shortcut("unread"), label: "Mark as unread" },
    { id: "inbox", key: shortcut("inbox"), label: "Move to Inbox" },
    { id: "pin", key: shortcut("pin"), label: "Pin email" },
    { id: "reply", label: "Reply", key: shortcut("reply") },
    { id: "reply-all", key: shortcut("replyAll"), label: "Reply all" },
    { id: "forward-mail", label: "Forward message", key: shortcut("forwardMail") },
    { id: "archive", label: "Archive", key: shortcut("done") },
    { id: "move", label: "Move to folder…" },
    { id: "snooze", label: "Snooze", key: shortcut("snooze") },
    { id: "trash", label: "Move to Trash" },
    { id: "track", label: "Track work" },
    { id: "meeting", label: "Schedule meeting" },
    { id: "move-tab", label: "Move to tab" },
    { id: "teach", label: "Teach sorting", key: shortcut("teach") },
  ];
  const mailCommands = selected && !contactsView
    ? mailMenuActions(selected).map(({ id, label, key, disabled, description, run }) => ({
        id: `mail-${id}`, label, group: "mail" as const, shortcut: key, disabled,
        disabledReason: description, aliases: commandAliases[`mail-${id}`], run }))
    : placeholderMailCommands.map(({ id, label, key }) => ({
        id: `mail-${id}`, label, group: "mail" as const, shortcut: key, disabled: true,
        disabledReason: "Select an email first", aliases: commandAliases[`mail-${id}`], run: () => undefined }));
  const inboxSettingsOpen = settings && settingsSection === "inbox";
  const isSavedViewAvailable = (definition: SavedViewDefinition) =>
    (definition.accountFilter === "all" || state.accounts.some(account => account.id === definition.accountFilter)) &&
      (definition.labelFilter === "all" || allLabels.some(label => labelFilterKey(label) === definition.labelFilter &&
        (definition.accountFilter === "all" || definition.accountFilter === label.accountId)));
  const savedViews = useSavedViews({ api, active: ready && (palette || inboxSettingsOpen || inboxPreferences.pinned.length > 0 || startupView.kind === "saved"),
    refresh: palette || inboxSettingsOpen, location: navigation.location, privacy, edit: savedViewEdit, setEdit: setSavedViewEdit,
    available: isSavedViewAvailable,
    onOpen: ({ id, definition }) => {
      setSearching(!!definition.query);
      navigate({ ...definition, folder: "", savedViewId: id, page: "mail", selectedId: null, opened: false });
    },
    onError: setNotice,
  });
  useEffect(() => {
    if (startupResolved.current || !loaded || startupView.kind !== "saved" || savedViews.status === "loading") return;
    startupResolved.current = true;
    const saved = savedViews.status === "ready" && savedViews.views.find(view => view.id === startupView.id);
    if (saved && isSavedViewAvailable(saved.definition)) {
      if (navigation.initialize({ ...saved.definition, savedViewId: saved.id })) setSearching(!!saved.definition.query);
    } else if (navigation.initialize({ view: "inbox" })) {
      setNotice(savedViews.status === "error" ? "Opened Inbox because saved views could not be loaded." : saved
        ? "Opened Inbox because the startup view’s account or label is no longer available."
        : "Opened Inbox because the saved startup view no longer exists.");
    }
  }, [loaded, startupView, savedViews.status, savedViews.views, isSavedViewAvailable, navigation, setNotice]);
  const pinnedViews = inboxPreferences.pinned.flatMap(id => {
    const choice = savedViews.choices.find(view => view.id === id);
    return choice ? [choice] : savedViews.status === "ready" ? [{ id, label: "Unavailable saved view", available: false }] : [];
  });
  const activePin = pinnedViews.find(choice => choice.available && choice.id === navigation.location.savedViewId)?.id;
  const commands: PaletteCommand[] = [
    ...savedViews.commands,
    { id: "undo-local", label: "Undo last action", group: "navigation", disabled: !lastUndo || composeBusy || syncing || toolbarBlocked || (!!lastUndo && mailBusy(lastUndo)),
      disabledReason: !lastUndo ? "No local action to undo" : mailBusy(lastUndo) || syncing || toolbarBlocked ? "Another action is in progress for this email" : undefined,
      run: () => { if (lastUndo) void undoLocalAction(lastUndo); } },
    ...interactionActions.flatMap(({ id, label }) => id in paletteActions ? [{ id, label, group: "navigation" as const,
      shortcut: shortcut(id), aliases: commandAliases[id as keyof typeof paletteActions],
      run: paletteActions[id as keyof typeof paletteActions] }] : []),
    ...paletteViews.map((next) => ({ id: `view-${next}`, label: `Open ${viewNames[next]}`, group: "navigation" as const,
      aliases: commandAliases[`view-${next}`], run: () => navigate({ page: "mail", view: next, opened: false }) })),
    { id: "scheduled", label: "Open Scheduled", group: "navigation", disabled: navigationBlocked, run: () => setScheduledOpen(true) },
    { id: "drafts", label: "Open Drafts", group: "navigation", disabled: !state.accounts.length,
      disabledReason: !state.accounts.length ? "Add an account first" : undefined, run: () => switchView("drafts") },
    { id: "archive-view", label: "Show Archive", group: "navigation", aliases: commandAliases["archive-view"], run: () => switchView("archive") },
    { id: "handled-view", label: "Show Handled", group: "navigation", run: () => switchView("handled") },
    { id: "auto-labels", label: "Manage Auto Labels", group: "navigation", run: () => navigate({ page: "settings", settingsSection: "sorting" }) },
    { id: "snoozed-view", label: "Show Snoozed", group: "navigation", aliases: commandAliases["snoozed-view"], run: () => switchView("snoozed") },
    { id: "pinned-view", label: "Find pinned mail in this view", group: "navigation", run: () => findPinned("view") },
    { id: "pinned-all", label: "Find pinned mail in All cached", group: "navigation", run: () => findPinned("all") },
    { id: "sync", label: "Sync mail", group: "navigation", aliases: commandAliases.sync,
      disabled: syncing || !state.accounts.length,
      disabledReason: !state.accounts.length ? "Add an account first" : syncing ? "Already syncing" : undefined,
      run: () => void sync() },
    ...(!settings ? mailCommands : []),
  ];
  return (
    <NotificationProvider push={pushToast}><MailSearchApiContext.Provider value={api}><RemoteImagesContext.Provider value={remoteImages}><PrivacyContext.Provider
      value={privacyContext}
    >
      <div
        className={`app${window.desktop ? " desktop" : ""}${privacy ? " private" : ""}${frameInset === "flush" ? " frame-flush" : ""}`}
        data-platform={window.desktop?.platform}
        data-view={settings ? "settings" : view}
        style={{ "--text-scale": textScale, "--radius-window": window.desktop?.windowRadius === undefined ? undefined : `${window.desktop.windowRadius}px` } as React.CSSProperties}
      >
        <ToastStack outbox={<OutboxNotices api={api} refreshKey={outboxRefresh} enabled={loaded} onScheduled={() => setScheduledOpen(true)} onMissed={notifyMissedSchedules} blocked={composeBusy || updateInstalling || scheduledOpen || !!compose || settingsModal || workModal} onEdit={openOutboxDraft} onNotice={outboxNotice} onChanged={() => { void reload().catch(() => {}); }} />}
          notice={<RustBackupNotice visible={ready && !navigationBlocked && !palette && !contextMenu} onOpenBackup={() => navigate({ page: "settings", settingsSection: "about" })} />}
          toasts={toasts} onDismiss={dismissToast} position={notifications.position} preferences={notifications} onOpen={requestNotificationMail} onUndo={receipt => void undoLocalAction(receipt)} undoDisabled={composeBusy || syncing || toolbarBlocked} undoPending={mailBusy} />
        {scheduledOpen && <Dialog title="Scheduled" onClose={() => setScheduledOpen(false)}>
          <p className="dialog-copy">Emc² must be running and online. Sleep, restart and missed offline schedules require review. Unknown outcomes are never retried automatically.</p>
          <OutboxNotices api={api} scheduledOnly enabled={loaded} blocked={composeBusy || updateInstalling}
            onEdit={openScheduledDraft} onNotice={outboxNotice} onChanged={() => { setOutboxRefresh(current => current + 1); void reload().catch(() => {}); }} />
        </Dialog>}

        <BrowserUpdateNotice
          blocked={scheduledOpen || !loaded || composeBusy || backgroundActions.pending || syncing || navigationBlocked || nonMailView || view === "drafts" || eventDirty || composeSaving || !!palette || !!contextMenu || !!pendingReads.current.size || sendLock.current || syncLock.current || mailWorkPending || (!!composeDraft && JSON.stringify(composeDraft) !== JSON.stringify(state.composePreferences ?? emptyComposePreferences))}
          writes={browserWrites}
          onReload={() => { rememberBrowserUpdateLocation(navigation.location); window.location.reload(); }}
        />
        {palette && !updateInstalling && <CommandPalette commands={commands} onClose={() => setPalette(false)} />}
        {savedViews.dialog}
        <div className="frame" inert={settings || updateInstalling || palette || scheduledOpen || savedViews.editing || !!reminderEditor}>
          {!roomy && mobileSidebarOpen && <button type="button" className="mobile-sidebar-backdrop" aria-label="Close navigation" onClick={() => { setMobileSidebarOpen(false); requestAnimationFrame(() => document.getElementById("sidebar-toggle")?.focus()); }} />}
          <Sidebar
            open={sidebarShown}
            corner={corner("sidebar")}
            maximized={maximized}
            settings={false}
            mail={{
              view,
              onView: (next) => fromSidebar(() => switchView(next)),
              pinned: pinnedViews,
              activePin,
              onPinned: (id) => fromSidebar(() => savedViews.open(id)),
              onMovePinned: (id, direction) => changeInboxPreferences(({ pinned }) => ({ pinned: movePinnedView(pinned, id, direction) })),
              onUnpin: (id) => changeInboxPreferences(({ pinned }) => ({ pinned: pinned.filter(pinnedId => pinnedId !== id) })),
              inboxCount: loaded ? inboxMail.length : undefined,
              snoozedCount: loaded ? snoozedCount : undefined,
              waitingDueCount: loaded ? reminderDueCount : undefined,
              handledCount: loaded ? handledCount : undefined,
              attentionCount: loaded ? attentionCount : undefined,
              dueCount,
              accounts: state.accounts,
              accountFilter,
              onAccount: (id) => fromSidebar(() => navigate({ page: "mail", accountFilter: id, labelFilter: "all", selectedId: null, opened: false })),
              privacy,
              blocked: toolbarBlocked || (!!compose && composeBusy),
              busy: composeBusy,
              onAddAccount: () => fromSidebar(() => compose ? leaveCompose({ type: "connect" }) : openAccountSetup()),
              onCompose: () => fromSidebar(() => compose ? leaveCompose({ type: "new" }) : startCompose()),
              onDrafts: () => fromSidebar(() => switchView("drafts")),
              draftCount: state.draftCount,
              onSettings: () => fromSidebar(() => setSettings(true)),
              onAccountSettings: (id) => fromSidebar(() => {
                setAccountSettingsTarget(id);
                setHistorySettingsTarget(false);
                navigate({ page: "settings", settingsSection: "accounts" });
              }),
              shortcut,
              syncing,
              lastSync: state.lastSync,
              onSync: () => void sync(),
              folders: folderAccount ? {
                accountId: folderAccount.id,
                favorites: folderFavorites.of(folderAccount.id),
                active: folder,
                onOpen: (path) => fromSidebar(() => navigate({ page: "mail", view: "all", labelFilter: "all", folder: path, selectedId: null, opened: false })),
                onBrowse: () => fromSidebar(() => setFolderDialog({ mode: "browse", accountId: folderAccount.id })),
              } : undefined,
            }}
            sections={{
              onClose: () => setSettings(false),
            }}
          />
          <div className="app-main" ref={swipeNavigation} inert={!roomy && mobileSidebarOpen}>
            <PaneHeader className="app-toolbar" corner={corner("main")} maximized={maximized} lead={sidebarToggle}>
              <div className="app-context" aria-label="Current view">
                <strong>{settings ? "Settings" : folder ? <Redact text={folderTitle} /> : viewNames[view]}</strong>
              </div>
              <SearchToolbar inputRef={searchRef} scopeKey={JSON.stringify([page, view, accountFilter, labelFilter, readFilter, relevanceFilter, opened])} query={settings || nonMailView ? "" : query}
                onSaveView={!settings && !nonMailView && !compose && savedViews.canSave ? savedViews.startSave : undefined}
                label="Search cached mail and saved drafts"
                optionsOpen={searchOptions} onOptions={() => { setSearching(true); setSearchOptions(value => !value); }}
                invalid={!settings && !nonMailView && !!search.error} disabled={toolbarBlocked} commandsDisabled={toolbarBlocked || (!!compose && composeBusy)} shortcut={shortcut("search")} onFocus={() => setSearching(true)}
                onChange={(value) => {
                  setSearching(true);
                  if (toolbarBlocked) return;
                  const entering = !!value.trim() && (!query.trim() || settings || nonMailView);
                  navigation.visit({ page: "mail", ...(entering ? { view: "all", accountFilter: "all", readFilter: "all", relevanceFilter: "all", labelFilter: "all" } : {}), query: value, opened: false, selectedId: null }, true);
                }} onClear={closeSearch} onCommands={() => compose ? leaveCompose({ type: "commands" }) : setPalette(true)} />
              <div className="pane-tools">
                {!settings && view !== "drafts" && !nonMailView && <MailFilters
                  open={filtersOpen}
                  active={filtersActive}
                  location={navigation.location}
                  labels={labels}
                  accounts={state.accounts}
                  blocked={toolbarBlocked || (!!compose && composeBusy)}
                  showReset={hasListControls}
                  labelName={(name) => privacy ? redactPrivateText(name, [...ambientPrivateNames, ...collectPrivateNames(state.accounts, opened ? selected || {} : {})]) : name}
                  onOpen={(open) => open && compose ? leaveCompose({ type: "filters" }) : setFiltersOpen(open)}
                  onChange={(patch) => navigate({ ...patch, selectedId: null, opened: false })}
                  onFindPinned={findPinned}
                  onReset={resetListControls}
                />}
                {privacyButton}
                {imagesButton}
              </div>
              {!settings && historyControls}
              <div className="update-spacer" aria-hidden="true" />
            </PaneHeader>
            <div className="app-viewport">
            {(mailWorkPending || backgroundActions.pending) && <div className="bulk-progress" role="status">{bulkBatch.pending ? "Applying message actions…" : mailMutations.pending ? "Updating email…" : "Finishing action…"} You can keep using the app.</div>}
            {folder && folderAccount && !settings && <FolderStatus api={api} accountId={folderAccount.id} path={folder} revision={folderMoves} blocked={toolbarBlocked || syncing} reload={reload} />}
            <div hidden={!searching || settings || nonMailView}>
              <Notice text={!settings && !nonMailView ? search.error || "" : ""} />
              <span id="mail-search-help" className="visually-hidden" role="status" aria-live="polite" aria-atomic="true">{search.error || (search.pending ? "Searching cached mail and saved drafts…" : `${filtered.length} mail results${search.typos ? " with close spellings, no exact match" : ""}${showSearchDrafts ? `, ${search.drafts.filter(draft => accountFilter === "all" || draft.accountId === accountFilter).length} saved drafts` : ""}. ${mailSearchScope(navigation.location, state.accounts, activeLabel, privacy, showSearchDrafts, ambientPrivateNames)}`)}</span>
              {searchOptions && <div className="search-help" id="search-options">
              <p>Use from:, to:, subject:, body:, account:, is:unread, is:pinned, has:attachment, filename:, before:YYYY-MM-DD or after:YYYY-MM-DD. Words match anywhere in sender, recipients, subject or text. When nothing matches exactly, unquoted words of 4 or more letters allow one typo. Searches imported mail and saved drafts on this device, including Sent, Archive and Snoozed. Provider history may be incomplete.</p></div>}
            </div>
            <ProviderSearch api={api} query={query} account={searchAccount}
              accountName={searchAccount ? accountLabel(searchAccount, state.accounts.indexOf(searchAccount), privacy, state.accounts) : ""}
              choices={state.accounts.map((account, index) => ({ account, label: accountLabel(account, index, privacy, state.accounts) }))}
              blocked={toolbarBlocked || composeBusy} visible={loaded && state.accounts.length > 0 && !settings && !nonMailView && view !== "drafts" && !search.error && !search.pending} reload={reload} />
        {contactsView ? (
          <div className="contacts-pane" inert={!!compose}><ContactsPage key={accountFilter} api={api} accounts={state.accounts} accountFilter={accountFilter} busy={composeBusy} /></div>
        ) : waitingView ? (
          <main className="work-pane" inert={!!compose} ref={listRef} tabIndex={-1}>
            {mailLoadError && <p role="status">{mailLoadError} Reminder evidence may be out of date.</p>}
            <WaitingView reminders={reminders.filter(item => accountFilter === "all" || item.source.accountId === accountFilter)}
              messages={state.messages} accounts={state.accounts} loaded={loaded} now={reminderNow}
              onEdit={item => setReminderEditor({ item })}
              onOpen={openReminderMail} />
          </main>
        ) : view === "drafts" ? (
          <main className="drafts-pane" inert={!!compose}>
            <h1 className="pane-title visually-hidden">Drafts</h1>
            <DraftList accounts={state.accounts} api={api} accountFilter={accountFilter} query={query}
              refreshKey={state.draftToken ?? state.draftCount} active={draftOpeningAllowed} onOpen={openSavedDraft} search={query.trim() ? search : undefined}
              onDeleted={() => { void reload().catch(() => setNotice("Draft deleted, but refreshing the saved count failed. Refresh to check it.")); }}
              onAccount={(id) => navigate({ accountFilter: id, labelFilter: "all", selectedId: null, opened: false })} />
          </main>
        ) : workView ? (
          <main className="work-pane" inert={!!compose}>
            {!loaded ? <div className="empty" role="status"><p>Loading cached mail</p>{mailLoadError && <><p>{mailLoadError}</p><button type="button" className="link" onClick={() => { void reload().catch(error => setNotice(error.message)); }}>Retry loading mail</button></>}</div> : <Workbench key={`${view}:${accountFilter}:${trackingSession}`} work={work} initialSource={trackingSource} initialItem={trackingItem} initialDraft={trackingDraft} onSourceConsumed={() => { setTrackingSource(undefined); setTrackingItem(undefined); setTrackingDraft(undefined); }} onModalChange={setWorkModal} onEventDirtyChange={setEventDirty} mode={view as "actions" | "calendar" | "projects" | "agents"} state={state} api={api} accountFilter={accountFilter} onOpen={inlineWorkView ? openWorkSource : jumpTo} onMailChanged={reload} onNotice={setNotice} onManageAssistants={() => navigate({ page: "settings", settingsSection: "mcp" })} onOpenDraft={openCompose}
              renderHead={(tools) => <PaneHeader className="main-head work-action-head" corner={null} maximized={maximized}><h1 className="pane-title visually-hidden">{viewNames[view]}</h1><div className="head-tools">{tools}</div></PaneHeader>}
              readerOpened={opened} fullReading={!splitRoom} onCloseReader={closeReader}
              reader={selected && opened ? <div ref={readerRef} className="today-mail">{actions}{reader}</div> : undefined} />}
          </main>
        ) : (
          <div className={`mail-view${fullReader ? " full-reading" : ""}`} data-reader-toolbar={appearance.readerToolbar} inert={!!compose && !inlineReply}>
              <h1 className="pane-title visually-hidden">{folder ? privacy ? redactPrivateText(folderTitle, ambientPrivateNames) : folderTitle : viewNames[view]}</h1>
              {(view === "sent" || view === "all") && <PaneHeader className="main-head mail-view-head" corner={null} maximized={maximized}>
                {fullReader ? null : <div className="rail-select" ref={setRailSelect} />}
                <span className="view-summary">{loaded ? `${filtered.length} cached ${filtered.length === 1 ? "message" : "messages"}${query.trim() && search.typos ? " · No exact match, showing close spellings" : ""}` : "Loading cached mail"}</span>
                {!fullReader && <div className="rail-actions" ref={setRailActions} />}
                {(view === "sent" || view === "all") && !folder && <div className="head-note"><button type="button" title={accountFilter === "all" ? "Fetch up to 50 Sent messages per account" : "Fetch up to 50 Sent messages"} disabled={composeBusy || !state.accounts.length || scopeBusy(accountFilter === "all" ? { kind: "accounts" } : { kind: "account", accountId: accountFilter })} onClick={() => {
                  const ids = accountFilter === "all" ? state.accounts.map(account => account.id) : [accountFilter];
                  void perform(accountFilter === "all" ? { kind: "accounts" } : { kind: "account", accountId: accountFilter }, async () => {
                    let failed = false;
                    for (const id of ids) {
                      try { const coverage = await api<SentCoverage>(`/accounts/${encodeURIComponent(id)}/sent/sync`, "POST", { bound: 50 }); if (coverage.error) failed = true; }
                      catch { failed = true; }
                    }
                    if (failed) {
                      try { await reload(); }
                      catch { throw new Error("Some Sent imports failed, and the cached mail could not be refreshed."); }
                      throw new Error("Some Sent imports failed. Existing cached mail remains available.");
                    }
                  }, "Sent cache refreshed.");
                }}>Fetch Sent</button>
                <button type="button" className="button" disabled={toolbarBlocked || !state.accounts.length} onClick={() => {
                  const target = state.accounts.find(account => account.id === accountFilter) ?? state.accounts[0];
                  setAccountSettingsTarget(target?.id);
                  setHistorySettingsTarget(true);
                  navigate({ page: "settings", settingsSection: "accounts" });
                }}>History import</button></div>}
              </PaneHeader>}
              {((!fullReader && view !== "sent" && view !== "all") || showInboxCategories || combinedReaderToolbar) && <div className="mail-category-bar">
                {fullReader || view === "sent" || view === "all" ? null : <div className="rail-select" ref={setRailSelect} />}
                {showInboxCategories &&
                  <InboxTabs tab={tab} unread={tabUnread} onTab={switchTab} compact={!splitRoom} />}
                {!fullReader && view !== "sent" && view !== "all" && <div className="rail-actions" ref={setRailActions} />}
                {combinedReaderToolbar && actions}
              </div>}
          <main className={readerSplit ? "workspace split" : "workspace"} data-reader-open={readerSplit && reader ? "" : undefined}>
            <section className="list-pane" inert={inlineReply && !fullReader}>
              {!settings && <CredentialFallbackNotice mode={window.desktop?.credentialFallback} />}
              {fullReader && !combinedReaderToolbar && <div className="reader-actions-guard" inert={inlineReply}>{actions}</div>}
              <div
                ref={listRef}
                className={`list ${density}`}
                aria-label={`${viewNames[view]} mail`}
                tabIndex={-1}
              >
              <div key={paneKey} className={`pane ${pane.current.motion}`}>
                <BulkMailSelection batch={bulkBatch} active={!fullReader} messages={fullReader ? [] : filtered} accounts={state.accounts}
                  railSelect={railSelect} railActions={railActions}
                  scope={JSON.stringify([page, view, tab, accountFilter, labelFilter, query, readFilter, relevanceFilter, sort, fullReader])}
                  completion={view === "inbox" ? "done" : "archive"}
                  selectedId={selected?.id} onSelect={setSelectedId} api={api} reload={reload}
                  toggleLabel={shortcut("selectMail")}
                  selectionShortcut={event => matches(event, "selectMail", interaction, interactionPlatform()) ? "toggle" :
                    interactionActions.some(({ id }) => matches(event, id, interaction, interactionPlatform())) ? null : "range"}
                  disabled={!loaded || search.pending || composeBusy || settings || !!compose || updateInstalling || !!contextMenu || palette || !!teach || !!moveTabMail || !!snooze || !!trashMail || shortcuts || !!labelMail || !!connecting}
                  unavailable={mail => backgroundActions.blocksMail(mail.accountId) || mailMutations.has(mail) || pendingReads.current.has(mail.id)}
                  syncing={syncing} onBlockingChange={setBulkBlocking}>
                {reader && !split ? reader : filtered.length ? (
                  <MailList
                    messages={filtered}
                    listRef={listRef}
                    focusSelection={!navigationBlocked && !contextMenu}
                    selectedId={selected?.id}
                    density={density}
                    narrow={readerSplit || !splitRoom}
                    sort={sort}
                    opening={interaction.opening}
                    mailGestures={ready && !window.desktop && !roomy && interaction.mailGestures}
                    onSwipe={(mail, direction) => {
                      if (navigationBlocked || mobileSidebarOpen || contextMenu || palette || composeBusy || syncing || eventDirty) return;
                      const action = mailMenuActions(mail).find(item => item.id === (direction === "left" ? "archive" : mail.unread ? "read" : "unread"));
                      if (action && !action.disabled) action.run();
                    }}
                    accounts={state.accounts}
                    autoLabels={state.autoLabels}
                    showAccount={accountFilter === "all" && state.accounts.length > 1}
                    actions={(mail) => mailMenuActions(mail).map((action) => action.id === "snooze"
                      ? { ...action, run: (event: ReactMouseEvent<HTMLButtonElement>) => showSnooze(mail, event) }
                      : action)}
                    onOpen={openMail}
                    onSelect={setSelectedId}
                    onMenu={showMailMenu}
                    onMenuKey={mailMenuKey}
                  />
                ) : hasSearchDrafts ? null : (
                  <ListEmpty
                    searching={!!query.trim()}
                    searchPending={search.pending}
                    includesDrafts={showSearchDrafts}
                    loaded={loaded}
                    loadError={mailLoadError}
                    onRetry={() => { void reload().catch(error => setNotice(error.message)); }}
                    hasAccounts={state.accounts.length > 0}
                    filtered={hasListControls && (controlsHideMail || !emptyBeforeListControls)}
                    title={view === "attention" ? "Nothing needs attention" : view === "sent" ? "No cached Sent mail" : view === "all" ? "No cached mail" : view === "snoozed" ? "No snoozed mail" : view === "handled" ? "No emails handled yet" : view === "archive" ? "No archived mail" : `Nothing in ${tabName(tab)}`}
                    body={view === "attention" ? "Unread, important and pinned Primary mail appears here." : view === "handled" ? "Mark an email handled when it no longer needs you. It leaves the Inbox only in Emc² and can return anytime." : undefined}
                    clearName={view === "inbox" ? tabName(tab) : undefined}
                    viewName={viewNames[view]}
                    syncing={syncing}
                    onConnect={openAccountSetup}
                    onWiden={query.trim() && (view !== "all" || labelFilter !== "all" || readFilter !== "all" || relevanceFilter !== "all") ? () => navigate(widenMailSearch()) : undefined}
                    widenLabel={accountFilter === "all" ? "Search all cached mail across all accounts" : "Search all cached mail in this account"}
                    onReset={resetListControls}
                    onSync={() => void sync()}
                  />
                )}
                </BulkMailSelection>
                {hasSearchDrafts && !opened && <DraftList accounts={state.accounts} api={api} accountFilter={accountFilter} query={query}
                  refreshKey={state.draftToken ?? state.draftCount} active={draftOpeningAllowed} onOpen={openSavedDraft} search={search} onDeleted={() => { void reload().catch(() => setNotice("Draft deleted, but refreshing the saved count failed. Refresh to check it.")); }} />}
              </div>
              </div>
            </section>
            {readerSplit && (
              <section className="reader-pane" aria-label="Reading pane" inert={bulkBlocking}>
                <PaneHeader className="reader-head" corner={null} maximized={maximized}>
                  {opened && <div className="reader-actions-guard" inert={inlineReply}>{actions}</div>}
                </PaneHeader>
                <div ref={readerRef} className="reader-scroll" tabIndex={-1}>
                  <div key={selected && opened ? selected.id : "empty"} className="pane open">
                    {reader || <ReaderEmpty selected={!!selected} openKey={shortcut("open")} loading={!loaded} />}
                  </div>
                </div>
              </section>
            )}
          </main>
          </div>
        )}
            </div>
          </div>
        </div>
        {settings && <Dialog title="Settings" className="settings-dialog" closeLabel="Close settings" initialFocus="close" onClose={() => setSettings(false)} actions={historyControls}>
          <div className="settings-pane" inert={toolbarBlocked}>
            <CredentialFallbackNotice mode={window.desktop?.credentialFallback} />
            <SettingsPage
              onReminderPreferences={value => perform({ kind: "settings", section: "reply-reminders" }, async () => {
                const saved = await api<typeof value>("/reply-reminders/preferences", "PUT", value);
                setState(current => ({ ...current, replyReminderPreferences: saved }));
              }, "Reminder defaults saved.")}
              inbox={{ value: inboxPreferences, onChange: changeInboxPreferences, savedViews: savedViews.choices, savedViewsStatus: savedViews.status }}
              notifications={notifications}
              onNotifications={(value) => {
                setNotifications(value);
                if (!saveNotifications(value)) setNotice("Notification settings could not be saved on this device. Your selection applies until the app closes.");
              }}
              onNotificationPreview={() => {
                const sample = { id: "sample", sender: "Sample sender", subject: "Sample subject", preview: "A short sample email preview." };
                pushToast("", "info", `arrival:preview:${Date.now()}`, sample);
                const bridge = window.desktop?.notifications;
                if (bridge) void bridge.configure(notifications, privacy).then((saved) => {
                  if (saved) bridge.preview(); else setNotice("Notification settings could not be saved.");
                }).catch(() => setNotice("Notification preview is unavailable."));
              }}
              state={state}
              busy={composeBusy}
              scopeBusy={scopeBusy}
              accountBusy={accountBusy}
              mailWorkPending={mailWorkPending}
              perform={perform}
              api={api}
              onMailSettingsChanged={reload}
              onViewAutoLabel={label => navigate({ page: "mail", view: "all", accountFilter: label.accountId, labelFilter: labelFilterKey(label), query: "", readFilter: "all", relevanceFilter: "all", opened: false, selectedId: null })}
              onConnectAccount={openAccountSetup}
              onNotice={(text) => pushToast(text, "info")}
              onCopied={(text) => pushToast(text, "success")}
              onError={setNotice}
              composeDraft={composeDraft}
              composeSaving={composeSaving}
              onComposeDraft={setComposeDraft}
              onComposePreferences={async (value) => {
                if (scopeBusy({ kind: "settings", section: "compose" })) throw new Error("Wait for the conflicting settings action to finish.");
                if (composeSaveLock.current) throw new Error("Compose preferences are already saving.");
                composeSaveLock.current = true;
                setComposeSaving(true);
                try {
                  const saved = await backgroundActions.run({ kind: "settings", section: "compose" }, () => api<ComposePreferences>("/compose-preferences", "PUT", value));
                  setState((current) => ({ ...current, composePreferences: saved }));
                  setComposeDraft((current) => current === value ? undefined : current);
                  pushToast("Templates and signatures saved.", "success");
                } catch (error) {
                  setNotice("Could not save templates and signatures. Your edits are kept. Try again.");
                  throw error;
                } finally {
                  composeSaveLock.current = false;
                  setComposeSaving(false);
                }
              }}
              windowSide={windowSide}
              onWindowSide={placeWindowControls}
              onWindowControls={(controls) => {
                if (compose || sendLock.current) setNotice("Send or discard your draft before switching window controls.");
                else window.desktop?.setWindowControls?.(controls);
              }}
              interaction={interaction}
              onInteraction={(value) => {
                setInteraction(value);
                if (!saveInteraction(value)) setNotice("Interaction settings could not be saved on this device.");
              }}
              accountTarget={accountSettingsTarget}
              historyTarget={historySettingsTarget}
              onHistoryAction={async (accountId, folder, action) => {
                try { await api<HistoryImportActionResponse>(`/accounts/${encodeURIComponent(accountId)}/history-import/${folder}/${action}`, "POST"); }
                finally { await reload(); }
              }}
              section={settingsSection}
              onSection={setSettingsSection}
              assistants={<Workbench mode="assistants" state={state} api={api} work={work} accountFilter={accountFilter}
                onOpen={jumpTo} onMailChanged={reload} onNotice={setNotice} onModalChange={setWorkModal} renderHead={(tools) => <div className="settings-group-label"><h2>Your assistants</h2>{tools}</div>} />}
              density={density}
              onDensity={setDensity}
              frameInset={frameInset}
              onFrameInset={setFrameInset}
              appearance={appearance}
              scheme={themePreview?.scheme ?? scheme}
              onAppearance={updateAppearance}
              onThemePreview={setThemePreview}
              onModalChange={setSettingsModal}
            />
          </div>
        </Dialog>}
        {/* Native title-bar hit testing needs this no-drag region after the draggable pane headers. */}
        {/* The drawn-lights slot is 86px: header padding-right 12 + lights 52
            (3x12 with 8px gaps) + traffic margin-left 12 + toolbar gap 10. */}
        <div className="app-update-control" inert={settings} style={{ right: systemCaption ? 154 : drawsWindowControls && windowSide === "right" ? 86 : 12 }}>
          <UpdateNotice bridge={window.desktop?.updates} onInstalling={setUpdateInstalling} />
        </div>
        {contextMenu && menuMail && (
          <ContextMenu
            x={contextMenu.x}
            y={contextMenu.y}
            anchor={contextMenu.anchor}
            onClose={closeContextMenu}
            actions={mailMenuActions(menuMail)}
          />
        )}
        {labelMail && (
          <MailPrivacy mail={labelMail}>
          <Dialog title="Gmail labels" onClose={() => { if (!composeBusy) setLabelMail(null); }}>
            <LabelForm
              key={labelMail.id}
              mail={labelMail}
              labels={customLabels(labelMail, state.labels)}
              busy={mailBusy(labelMail) || syncing}
              onSave={(labelIds) => {
                const target = labelMail;
                if (mailBusy(target)) return;
                setLabelMail(null);
                void performMail(target, () => api(`/messages/${encodeURIComponent(target.id)}`, "PATCH", { action: "labels", labelIds }), "Labels updated.");
              }}
            />
          </Dialog>
          </MailPrivacy>
        )}
        {connecting && (
          <AccountSetupDialog
            setup={connecting}
            api={api}
            googleConfigured={state.googleConfigured}
            googleSignInOnDesktopOnly={state.googleSignInOnDesktopOnly}
            microsoftConfigured={state.microsoftConfigured}
            busy={composeBusy || (connecting.page === "credentials" && scopeBusy({ kind: "connect" }))}
            onStep={setConnecting}
            onClose={() => setConnecting(null)}
            restoreFocusTo={accountSetupOpener.current}
            onConnect={async (input) => {
              const generation = connectionGeneration.current;
              if (scopeBusy({ kind: "connect" })) throw new Error("A connection check is already in progress.");
              try {
                await backgroundActions.run({ kind: "connect" }, () => api("/accounts/imap", "POST", input));
              } catch (error) {
                if (generation !== connectionGeneration.current) setNotice(error instanceof Error ? error.message : "Connection failed. Open Connect account to try again.");
                throw error;
              }
              if (generation === connectionGeneration.current) setConnecting(null);
              pushToast("Account connected. Syncing your inbox.", "success");
              try {
                await reload();
                void sync();
              } catch {
                setNotice("Account connected, but refreshing the inbox failed. Reload the app to sync.");
              }
            }}
          />
        )}
        {quickSource && <Dialog title="Track work" className="quick-track-dialog" onClose={() => { if (!work.pending) setQuickSource(null); }}>
          {quickMail ? <QuickTrack key={quickSource}
            mail={quickMail} work={work} privateNames={workPrivateNames} messages={state.messages}
            onDone={() => { setQuickSource(null); pushToast("Work tracked.", "success"); }}
            onEdit={(item, draft) => {
              setTrackingSource(quickSource); setTrackingItem(item); setTrackingDraft(draft); setTrackingSession((value) => value + 1); setQuickSource(null);
              navigation.visit({ view: "actions", opened: false });
            }} /> : <p role="alert">Source unavailable in cache. Existing saved work remains in Today.</p>}
        </Dialog>}
        {meetingMail && <MeetingDialog key={meetingMail.id} mail={meetingMail} state={state} api={api} onClose={() => setMeetingMail(null)} onDirtyChange={setEventDirty}
          onSaved={() => { setMeetingMail(null); pushToast("Meeting added to your Emc² calendar. No invitation was sent.", "success"); }} />}
        {compose && placeComposer(
          <ComposePanel
            reminderPreferences={reminderPreferences}
            inline={inlineReply}
            onPopOut={at => { setPoppedScheduleAt(at); setReplyPoppedOut(true); }}
            initialScheduleAt={poppedScheduleAt}
            onAttachmentTask={(task) => { attachmentTask.current = task; const clear = () => { if (attachmentTask.current === task) attachmentTask.current = undefined; }; void task.then(clear, clear); }}
            draft={compose}
            source={hydratedReply.mail}
            api={api}
            setDraft={editCompose}
            accounts={state.accounts}
            preferences={state.composePreferences ?? emptyComposePreferences}
            onUndoDelay={seconds => runDraftAction(async session => {
              await session.flush();
              const current = await api<ComposePreferences>("/compose-preferences");
              const saved = await api<ComposePreferences>("/compose-preferences", "PUT", { ...current, undoSendSeconds: seconds });
              setState(currentState => ({ ...currentState, composePreferences: saved }));
            })}
            busy={composeBusy || updateInstalling}
            progress={draftProgress}
            onClose={closeCompose}
            onDiscard={() => runDraftAction(async (session) => {
              await session.discard();
              draftSession.current = null;
              setCompose(null);
            })}
            onRetry={() => runDraftAction(async (session) => {
              await session.retry();
              setCompose(session.content);
            })}
            onSaveCopy={() => {
              if (composeBusy || sendLock.current || draftAdmissionLock.current || attachmentTask.current || updateInstalling) return;
              if (confirm("Save a separate copy? The previous saved draft may still exist. Neither copy will be sent automatically.")) openCompose(draftSession.current?.content || compose);
            }}
            onSend={scheduleAt => {
              const session = draftSession.current;
              if (!session || composeBusy || draftAdmissionLock.current || sendLock.current || attachmentTask.current || updateInstalling) return;
              const snapshot = { ...session.content, to: session.content.to.map(value => value.trim()).filter(Boolean), cc: session.content.cc?.map((value) => value.trim()).filter(Boolean), bcc: session.content.bcc?.map(value => value.trim()).filter(Boolean) };
              if (snapshot.replyReminderAt !== undefined && snapshot.replyReminderAt <= Math.max(Date.now(), scheduleAt || 0)) {
                setNotice("Choose a reminder time after sending.");
                return;
              }
              sendTask.current = sendCompose(snapshot, {
                lock: sendLock,
                prepare: async () => {
                  session.change(snapshot);
                  setCompose(session.content);
                  await session.flush();
                },
                send: async (draft) => {
                  try { const result = await api<{ queued: boolean }>("/send", "POST", {
                    payload: { ...draft, ...(draft.invitation && session.stored ? { calendarDraft: { id: session.stored.id, revision: session.stored.revision } } : {}) },
                    sourceDraftId: session.stored!.id, sourceRevision: session.stored!.revision,
                    ...(scheduleAt === undefined ? {} : { scheduleAt }),
                  }); return { ...result, scheduled: scheduleAt !== undefined }; } catch (error) {
                    // A lost queue response must not leave a locked pending draft
                    // trapped in the composer or create a second attempt.
                    try {
                      const entries = await api<OutboxStatus[]>("/outbox");
                      if (entries.some(entry => entry.sourceDraftId === session.stored?.id && entry.sourceRevision === session.stored?.revision))
                        return { queued: true, scheduled: scheduleAt !== undefined };
                    } catch { /* Retain conservative uncertainty until review is available. */ }
                    throw error;
                  }
                },
                uncertain: () => {
                  session.change({ ...session.content, sendUnknown: true });
                  void session.flush().catch(() => {});
                },
                complete: () => session.discard(),
                reload,
                setDraft: (value) => {
                  if (value === null) { draftSession.current = null; setOutboxRefresh(current => current + 1); }
                  setCompose(value);
                },
                setBusy: setComposeBusy,
                setNotice: (text) => pushToast(text, text === "Email sent." ? "success" : (text.startsWith("Email queued") || text.startsWith("Email scheduled")) ? "info" : "error"),
                confirm: (message) => confirm(message),
              });
            }}
          />
        )}
        {teach && (
          <TeachDialog
            api={api}
            mail={teach}
            busy={composeBusy || scopeBusy({ kind: "settings", section: "sorting" })}
            onClose={() => setTeach(null)}
            onSave={(input) => {
              if (composeBusy || scopeBusy({ kind: "settings", section: "sorting" })) return;
              setTeach(null);
              void perform({ kind: "settings", section: "sorting" }, () => api("/rules", "POST", input), "Sorting updated for this sender.");
            }}
          />
        )}
        {moveTabMail && <MoveToTabDialog
          mail={moveTabMail}
          current={tabOf(moveTabMail)}
          busy={mailBusy(moveTabMail) || syncing}
          onClose={() => setMoveTabMail(null)}
          onMove={(next, future) => {
            if (mailBusy(moveTabMail) || syncing) return;
            setMoveTabMail(null);
            void performMail(moveTabMail, () => api(`/messages/${encodeURIComponent(moveTabMail.id)}/inbox-tab`, "POST",
              { accountId: moveTabMail.accountId, tab: next, future }),
            next ? `Moved to ${tabName(next)}.` : "Email follows sorting rules again.");
          }}
        />}
        {reminderEditor && (editingReminder || reminderEditor.mail) && <ReplyReminderDialog
          item={editingReminder} mail={reminderEditor.mail} messages={state.messages} preferences={reminderPreferences} now={reminderNow}
          account={state.accounts.find(account => account.id === (editingReminder?.source.accountId ?? reminderEditor.mail?.accountId))}
          api={api} onClose={() => setReminderEditor(undefined)}
          onChanged={() => reload().catch(() => setNotice("Reminder updated, but the list could not be refreshed."))} />}
        {snooze && (
          <SnoozeMenu
            {...snooze}
            busy={mailBusy(snooze.mail)}
            onClose={closeSnooze}
            onSnooze={(until) => {
              const target = snooze.mail;
              if (mailBusy(target)) return;
              setSnooze(null);
              void performMail(target, async () => {
                const result = await api<LocalMailActionResponse>(`/messages/${encodeURIComponent(target.id)}`, "PATCH", { action: "snooze", until });
                navigation.update(current => current.selectedId === target.id ? { ...current, opened: false } : current);
                return result;
              }, `Email snoozed until ${new Date(until).toLocaleString()}.`, result => result.undo);
            }}
            onUnsnooze={() => {
              const target = snooze.mail;
              if (mailBusy(target)) return;
              setSnooze(null);
              void changeMessage(target, "unsnooze");
            }}
          />
        )}
        {trashMail && (
          <TrashDialog
            busy={mailBusy(trashMail)}
            syncing={syncing}
            onConfirm={() => void moveToTrash(trashMail)}
            onClose={() => setTrashMail(null)}
          />
        )}
        {folderDialog && (() => {
          const accountId = folderDialog.mode === "move" ? folderDialog.mail.accountId : folderDialog.accountId;
          const picker = <FolderPicker api={api} accountId={accountId} mode={folderDialog.mode}
            current={folderDialog.mode === "move" ? folderDialog.mail.mailbox?.path ?? "INBOX" : folder || undefined}
            favorites={folderFavorites.of(accountId)} busy={folderDialog.mode === "move" && (mailBusy(folderDialog.mail) || syncing)}
            onPick={(target) => folderDialog.mode === "move" ? void moveToFolder(folderDialog.mail, target) : openFolder(accountId, target)}
            onFavorite={folderDialog.mode === "browse" ? (target) => folderFavorites.toggle(accountId, target) : undefined} />;
          return <Dialog title={folderDialog.mode === "move" ? "Move to folder" : "Folders"} onClose={() => setFolderDialog(null)}>
            {folderDialog.mode === "move" ? <MailPrivacy mail={folderDialog.mail}>{picker}</MailPrivacy> : picker}
          </Dialog>;
        })()}
        {shortcuts && <ShortcutsDialog shortcut={shortcut} onClose={() => setShortcuts(false)} />}
      </div>
    </PrivacyContext.Provider></RemoteImagesContext.Provider></MailSearchApiContext.Provider></NotificationProvider>
  );
}
