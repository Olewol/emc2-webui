import type { ActionScope, ScopedPerform } from "../background-actions";
import { Notice, useFeedbackState } from "../ui/Toasts";
import { accountStatus } from "../account-status";
import { WorkspaceBackup } from "./WorkspaceBackup";
import { notificationDefaults, type NotificationPreferences } from "../notifications";
import { NotificationSettings } from "./NotificationSettings";
import { AccountNotificationSettings } from "./AccountNotificationSettings";
import { replyReminderDefaults, type ReplyReminderPreferences } from "../../shared/reply-reminders";
import { ReplyReminderSettings } from "../mail/ReplyReminders";
import { Fragment, useContext, useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { jevProviders, type Account, type RendererState as State } from "../../shared/types";
import { inboxAutopilotDefaults } from "../../shared/inbox-autopilot";
import { emptyComposePreferences, type ComposePreferences } from "../../shared/mail-features";
import { ComposeSettings } from "./ComposeSettings";
import { startMicrosoftSignIn, type Api, type Perform } from "../api";
import type { Appearance, Scheme } from "../appearance";
import type { ThemePreview } from "../themes";
import type { InteractionPreferences } from "../interaction";
import { accountLabel } from "../mail-ui";
import { redactPrivateText } from "../privacy";
import { ProviderIcon } from "../mail/Avatar";
import { relevanceNames, tabName } from "../mail/format";
import { AboutVersion } from "./AboutVersion";
import { aboutStorageSentence } from "../shell/CredentialFallbackNotice";
import { PrivacyContext, Redact } from "../ui/Privacy";
import { Segmented } from "../ui/Segmented";
import { drawsWindowControls } from "../ui/TrafficLights";
import { ArrowRight, AtSign, Sort } from "../ui/icons";
import { EmptyState } from "../ui/EmptyState";
import { AppearanceSettings } from "./AppearanceSettings";
import { BrandingSection } from "./BrandingSection";
import { PrivacySettings } from "./PrivacySettings";
import { ConfigurationForm, MicrosoftConfigurationForm } from "./ConnectionForm";
import { InteractionSettings } from "./InteractionSettings";
import { InboxSettings, type InboxSettingsProps } from "./InboxSettings";
import { InboxAutopilotSettings } from "./InboxAutopilotSettings";
import { PhoneAccessSettings } from "./PhoneAccessSettings";
import { McpSection } from "./McpSection";
import { AutoLabelSettings } from "./AutoLabelSettings";
import type { AutoLabel } from "../../shared/auto-labels";
import { HistoryImportSettings } from "./HistoryImportSettings";
import type { HistoryFolder, HistoryImportAction } from "../../shared/history-import";
import { settingsGroup, settingsGroupNames, settingsSections, type SettingsSection } from "./sections";

export function SettingsPage({
  state,
  busy,
  scopeBusy = () => false,
  accountBusy = () => false,
  mailWorkPending = false,
  perform,
  api,
  onMailSettingsChanged = async () => {},
  onViewAutoLabel,
  onConnectAccount,
  onNotice,
  onCopied = onNotice,
  onError = onNotice,
  windowSide,
  onWindowSide,
  onWindowControls,
  interaction,
  onInteraction,
  section,
  onSection,
  assistants,
  accountTarget,
  historyTarget,
  onHistoryAction,
  density,
  onDensity,
  frameInset,
  onFrameInset,
  appearance,
  scheme,
  onAppearance,
  onComposePreferences,
  onReminderPreferences,
  composeDraft,
  composeSaving = false,
  onComposeDraft,
  onThemePreview,
  onModalChange,
  notifications = notificationDefaults,
  onNotifications,
  onNotificationPreview,
  inbox,
}: {
  notifications?: NotificationPreferences;
  onNotifications?: (value: NotificationPreferences) => void;
  onNotificationPreview?: () => void;
  inbox?: InboxSettingsProps;
  state: State;
  busy: boolean;
  accountBusy?: (accountId: string) => boolean;
  mailWorkPending?: boolean;
  perform: ScopedPerform;
  scopeBusy?: (scope: ActionScope) => boolean;
  api: Api;
  onMailSettingsChanged?: () => Promise<unknown>;
  onViewAutoLabel?: (label: AutoLabel) => void;
  onConnectAccount: () => void;
  onNotice: (text: string) => void;
  onCopied?: (text: string) => void;
  onError?: (text: string) => void;
  windowSide: "left" | "right";
  onWindowSide: (side: "left" | "right") => void;
  onWindowControls?: (controls: "mac" | "windows") => void;
  interaction: InteractionPreferences;
  onInteraction: (value: InteractionPreferences) => void;
  section: SettingsSection;
  onSection?: (section: SettingsSection) => void;
  assistants?: ReactNode;
  accountTarget?: string;
  historyTarget?: boolean;
  onHistoryAction?: (accountId: string, folder: HistoryFolder, action: HistoryImportAction) => Promise<void>;
  density?: "comfortable" | "compact";
  onDensity?: (value: "comfortable" | "compact") => void;
  frameInset?: "inset" | "flush";
  onFrameInset?: (value: "inset" | "flush") => void;
  appearance: Appearance;
  scheme: Scheme;
  onAppearance: (value: Appearance) => boolean;
  onComposePreferences?: (value: ComposePreferences) => Promise<void>;
  onReminderPreferences?: (value: ReplyReminderPreferences) => Promise<unknown>;
  composeDraft?: ComposePreferences;
  composeSaving?: boolean;
  onComposeDraft?: (value: ComposePreferences) => void;
  onThemePreview?: (preview: ThemePreview | null) => void;
  onModalChange?: (open: boolean) => void;
}) {
  const { on: privacy, names } = useContext(PrivacyContext);
  const [renaming, setRenaming] = useState<string | null>(null);
  const renameTarget = useRef(renaming);
  useLayoutEffect(() => { renameTarget.current = renaming; }, [renaming]);
  const [renameError, setRenameError] = useFeedbackState();
  const scrollPane = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => { scrollPane.current?.scrollTo({ top: 0, behavior: "instant" }); }, [section]);
  useLayoutEffect(() => {
    if (section !== "accounts" || !accountTarget) return;
    let cancelled = false;
    // Let the enclosing dialog establish its focus and return target first.
    queueMicrotask(() => {
      if (cancelled) return;
      const target = document.getElementById(`settings-${historyTarget ? "history" : "account"}-${accountTarget}`);
      target?.focus();
      target?.scrollIntoView?.({ block: "nearest" });
    });
    return () => { cancelled = true; };
  }, [section, accountTarget, historyTarget]);
  const settingsScope = (section: Extract<ActionScope, { kind: "settings" }>["section"]): ActionScope => ({ kind: "settings", section });
  const pending = (section: Extract<ActionScope, { kind: "settings" }>["section"]) => busy || scopeBusy(settingsScope(section));
  const inSection = (section: Extract<ActionScope, { kind: "settings" }>["section"]): Perform =>
    (task, success) => perform(settingsScope(section), task, success);
  const current = settingsSections.find((item) => item.id === section)!;
  const [sectionQuery, setSectionQuery] = useState("");
  const query = sectionQuery.trim().toLowerCase();
  const matchesSection = ({ label, description }: (typeof settingsSections)[number]) =>
    !query || `${label} ${description}`.toLowerCase().includes(query);
  return (
    <main className="settings">
      {onSection && <label className="settings-mobile-navigation">
        <span>Settings section</span>
        <select aria-label="Settings section" value={section} onChange={event => onSection(event.target.value as SettingsSection)}>
          {settingsSections.map(({ id, label }) => <option key={id} value={id}>{label}</option>)}
        </select>
      </label>}
      {onSection && <nav className="settings-navigation" aria-label="Settings sections">
        <label className="settings-filter">
          <span className="visually-hidden">Filter settings</span>
          <input type="search" placeholder="Filter settings" value={sectionQuery} onChange={(event) => setSectionQuery(event.target.value)} />
        </label>
        {settingsGroupNames.map((group) => {
          const items = settingsSections.filter(({ id }) => settingsGroup(id) === group).filter(matchesSection);
          if (!items.length) return null;
          return <div className="settings-navigation-group" key={group} role="group" aria-label={group}>
            <span className="settings-rail-label" aria-hidden="true">{group}</span>
            {items.map(({ id, label, description, Icon }) => <button key={id} type="button" title={description}
              aria-current={section === id ? "page" : undefined} onClick={() => onSection(id)}>
              <Icon color="currentColor" size={15} />{label}
            </button>)}
          </div>;
        })}
        {query && !settingsSections.some(matchesSection) && <p className="settings-navigation-empty">No matching settings.</p>}
      </nav>}
      <div className="settings-column" ref={scrollPane}>
        <header className="settings-section-heading"><h1>{current.label}</h1><p>{current.description}</p></header>
        {section === "phone-access" && <PhoneAccessSettings api={api} desktop={!!window.desktop} onCopied={onCopied} />}
        {section === "inbox" && inbox && <InboxSettings {...inbox} accounts={state.accounts} privacy={privacy} />}
        {section === "interaction" && <section>
          <InteractionSettings value={interaction} onChange={onInteraction} />
        </section>}
        {section === "notifications" && <section>
          <AccountNotificationSettings accounts={state.accounts} messages={state.messages} api={api} />
          <NotificationSettings value={notifications} onChange={(value) => onNotifications?.(value)} onPreview={() => onNotificationPreview?.()} />
        </section>}
        {section === "accounts" && <section>
          <h2>Connected</h2>
          {state.accounts.length ? (
            <div className="settings-group">{state.accounts.map((a, index) => (
              <Fragment key={a.id}><div className="account-row" id={`settings-account-${a.id}`} tabIndex={-1} role="group" aria-label={accountLabel(a, index, privacy, state.accounts)}>
                <ProviderIcon provider={a.provider} email={a.email} />
                <strong>
                  {accountLabel(a, index, privacy, state.accounts)}
                </strong>
                <span className={a.error || a.syncFailure || a.syncWarning ? "attention" : undefined} title={accountStatus(a)}>
                  {accountStatus(a)}
                </span>
                <button type="button" className="link" disabled={busy || scopeBusy({ kind: "account", accountId: a.id })} onClick={() => { setRenaming(a.id); setRenameError(""); }}>Rename</button>
                {a.provider === "microsoft" && state.microsoftConfigured && (a.syncFailure?.kind === "auth" || (!a.syncFailure && !!a.error)) ? (
                  state.googleSignInOnDesktopOnly ? (
                    <span className="note">Reconnect with Microsoft on the desktop.</span>
                  ) : (
                    <button
                      type="button"
                      className="link"
                      disabled={busy || accountBusy(a.id)}
                      onClick={() => void startMicrosoftSignIn(api, { accountId: a.id }).catch((error) => onNotice(error instanceof Error ? error.message : "Microsoft sign-in could not start. Try again."))}
                    >
                      Reconnect with Microsoft
                    </button>
                  )
                ) : (
                  <button
                    className="link"
                    disabled={busy || accountBusy(a.id) || !!a.syncStatus}
                    onClick={() => void perform({ kind: "account", accountId: a.id }, async () => {
                      const result = await api<{ status: "queued" | "running" }>(`/accounts/${encodeURIComponent(a.id)}/reconnect`, "POST");
                      onNotice(result.status === "running" ? "Connection retry running. Check this account's status for the result." : "Connection retry queued. Check this account's status for the result.");
                    })}
                  >
                    Retry connection
                  </button>
                )}
                <button
                  className="link"
                  disabled={busy || accountBusy(a.id)}
                  title={accountBusy(a.id) ? "Wait for this account's mail actions to finish" : undefined}
                  onClick={() => {
                    if (busy || accountBusy(a.id)) return;
                    if (
                      confirm(
                        `Disconnect ${privacy ? redactPrivateText(a.email, names) : a.email}? This permanently deletes its local drafts, including messages that may already have been sent, and removes its local mail cache. Your provider mailbox stays intact.`,
                      )
                    )
                      void perform(
                        { kind: "account", accountId: a.id }, () => api(`/accounts/${a.id}`, "DELETE"),
                        "Account disconnected.",
                      );
                  }}
                >
                  Disconnect
                </button>
              </div>
              {renaming === a.id && <AccountNameForm key={a.id} account={a} busy={busy || scopeBusy({ kind: "account", accountId: a.id })} error={renameError}
                onCancel={() => { setRenaming(null); setRenameError(""); }}
                onSave={async (name) => {
                  setRenameError("");
                  let saved = false;
                  await perform({ kind: "account", accountId: a.id }, async () => {
                    try { await api(`/accounts/${encodeURIComponent(a.id)}`, "PATCH", { name }); saved = true; }
                    catch {
                      if (renameTarget.current === a.id) setRenameError("Could not rename account. Try again.");
                      throw new Error("Could not rename account. Try again.");
                    }
                  }, "Account name saved.");
                  if (saved) setRenaming(current => current === a.id ? null : current);
                }} />}
              {onHistoryAction && <HistoryImportSettings account={a} label={accountLabel(a, index, privacy, state.accounts)}
                progress={state.historyImports?.filter(item => item.accountId === a.id) ?? []} onAction={onHistoryAction} />}
              </Fragment>
            ))}</div>
          ) : (
            <EmptyState compact icon={<AtSign size={17} />} title="No accounts connected." body="Connect an account below to sync mail into Emc²." />
          )}
          <button className="button" type="button" disabled={busy} onClick={onConnectAccount}>Connect account</button>
        </section>}
        {section === "compose" && onComposePreferences && <section>
          <ComposeSettings accounts={state.accounts} value={state.composePreferences ?? emptyComposePreferences}
            draft={composeDraft} onDraftChange={onComposeDraft} onSave={onComposePreferences} busy={pending("compose") || composeSaving} />
        </section>}
        {section === "reply-reminders" && onReminderPreferences && <section>
          <ReplyReminderSettings value={state.replyReminderPreferences ?? replyReminderDefaults}
            onSave={onReminderPreferences} busy={pending("reply-reminders")} />
        </section>}
        {section === "sorting" && <section>
          <AutoLabelSettings labels={state.autoLabels ?? []} runs={state.autoLabelRuns ?? []} accounts={state.accounts} ai={state.jevConfigured}
            api={api} onChanged={onMailSettingsChanged} onView={onViewAutoLabel} />
          <details className="settings-help"><summary>Sorting details</summary><p className="note">
            {state.jevConfigured
              ? `AI sorting is configured for Jev through ${jevProviders[state.jevProvider].name}. Sender, subject and preview text of new mail are sent to that provider.`
              : "Local sorting is on. Optional AI sorting keys are under Google and connections."}{" "}
            Sender rules take priority. Use Teach on any email to correct it.
          </p></details>
          <InboxAutopilotSettings value={state.inboxAutopilot ?? inboxAutopilotDefaults} busy={pending("sorting")}
            onSave={(value) => void perform(settingsScope("sorting"), () => api("/inbox-autopilot", "PUT", value), "Inbox autopilot saved.")} />
          {state.rules.length ? (
            <div className="settings-group">{state.rules.map((rule) => (
              <div className="rule-row" key={rule.id}>
                <div>
                  <p>
                    <Redact text={rule.instruction} />
                  </p>
                  <span>
                    {rule.tab ? `Routed to ${tabName(rule.tab)}` : rule.category === "important" ? "Pinned to Primary" : "Sorted by type"} ·{" "}
                    {rule.agentId && <>Set by an assistant ·{" "}</>}
                    <Redact text={rule.sender} /> ·{" "}
                    {relevanceNames[rule.relevance].toLowerCase()} relevance
                  </span>
                </div>
                <button
                  className="link"
                  disabled={pending("sorting")}
                  onClick={() =>
                    void perform(
                      settingsScope("sorting"), () => api(`/rules/${rule.id}`, "DELETE"),
                      "Rule removed. Local sorting reapplied.",
                    )
                  }
                >
                  Remove
                </button>
              </div>
            ))}</div>
          ) : (
            <EmptyState compact icon={<Sort size={17} />} title="No sender rules yet." body={<>Press <kbd>m</kbd> on any email to teach Emc² how to sort that sender.</>} />
          )}
        </section>}
        {section === "connection" && <section>{state.googleSignInOnDesktopOnly
          ? <p className="note">Google sign-in, Microsoft sign-in and sorting keys are available on the desktop.</p>
          : <>
          <details className="settings-group settings-details">
            <summary>Google setup and sorting keys</summary>
            <p className="note">
              {state.googleConfigured ? "Google sign-in setup is saved. Connect an account under Accounts."
                : "Google sign-in needs an OAuth client from Google Cloud. Gmail with an app password connects under Accounts without this setup, if Google permits it."}
            </p>
            <p className="note">
              Sorting keys are optional. Jev uses the selected decision model provider.
              AI sorting sends sender, subject and preview text to that provider.
              Without a key, sorting stays local.
            </p>
            {!state.googleConfigured && (
              <div className="setup">
                <ol>
                  <li>
                    In Google Cloud, enable the Gmail API and configure an OAuth
                    consent screen.
                  </li>
                  <li>
                    Create a Web application OAuth client. Add your email as a
                    test user.
                  </li>
                  <li>
                    Register this redirect URI:{" "}
                    <code>
                      {
                        new URL(
                          window.desktop?.oauthUrl || "/api/oauth/google",
                          location.origin,
                        ).href
                      }
                      /callback
                    </code>
                  </li>
                  <li>
                    Save the client ID and secret below, then use Continue with
                    Google.
                  </li>
                </ol>
                <a
                  className="action"
                  href="https://console.cloud.google.com/apis/credentials"
                  target="_blank"
                  rel="noreferrer"
                >
                  Open Google Cloud <ArrowRight color="currentColor" size={11} />
                </a>
                <p className="muted">
                  Access requested: read mail, update labels and send mail.
                  Credentials stay on this computer.
                </p>
              </div>
            )}
            <ConfigurationForm
              api={api}
              perform={inSection("connection")}
              busy={pending("connection") || mailWorkPending}
              googleConfigured={state.googleConfigured}
              googleClientId={state.googleClientId}
              jevConfigured={state.jevConfigured}
              jevProvider={state.jevProvider}
            />
          </details>
          <details className="settings-group settings-details">
            <summary>Microsoft setup (Outlook and Microsoft 365)</summary>
            <p className="note">
              {state.microsoftConfigured
                ? "Microsoft sign-in setup is saved. Connect an account under Accounts."
                : "Microsoft sign-in needs an app registration in Microsoft Entra for personal Outlook and Microsoft 365 accounts."}
            </p>
            {!state.microsoftConfigured && (
              <div className="setup">
                <ol>
                  <li>
                    In Microsoft Entra, register an app supporting personal Microsoft accounts, Microsoft 365 work or school accounts, or both.
                  </li>
                  <li>
                    Add delegated Microsoft Graph permissions: <code>offline_access</code>, <code>openid</code>, <code>User.Read</code>, <code>Mail.ReadWrite</code>, and <code>Mail.Send</code>.
                  </li>
                  <li>
                    Register this redirect URI:{" "}
                    <code>
                      {
                        new URL(
                          "/api/oauth/microsoft/callback",
                          new URL(window.desktop?.oauthUrl || "/", location.origin),
                        ).href
                      }
                    </code>
                  </li>
                  <li>
                    Save the application (client) ID below (and tenant if restricting to one organization), then open Connect account under Accounts and choose Continue with Microsoft.
                  </li>
                </ol>
                <a
                  className="action"
                  href="https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade"
                  target="_blank"
                  rel="noreferrer"
                >
                  Open Microsoft Entra <ArrowRight color="currentColor" size={11} />
                </a>
                <p className="muted">
                  Access requested: read mail, update read state, archive, and send mail.
                  Credentials stay on this computer. Organization tenant or administrator consent policies apply to Microsoft 365 accounts.
                </p>
              </div>
            )}
            <MicrosoftConfigurationForm
              api={api}
              perform={inSection("connection")}
              busy={pending("connection") || mailWorkPending}
              microsoftConfigured={state.microsoftConfigured}
              microsoftClientId={state.microsoftClientId}
              microsoftTenantId={state.microsoftTenantId}
            />
          </details>
        </>}
        </section>}
        {section === "appearance" && <section>
          <AppearanceSettings density={density} onDensity={onDensity} frameInset={frameInset} onFrameInset={onFrameInset} value={appearance} scheme={scheme} onChange={onAppearance} onPreview={onThemePreview} onModalChange={onModalChange} />
          {window.desktop && window.desktop.platform !== "darwin" ? (
            <>
              <h2>Window controls</h2>
              <div className="settings-group">
                <div className="settings-row">
                  <span id="controls-label">Style</span>
                  <Segmented labelledBy="controls-label" value={window.desktop.windowControls ?? "mac"}
                    choices={[{ id: "mac", label: "macOS" }, { id: "windows", label: "Windows" }] as const}
                    onChange={(controls) => onWindowControls?.(controls)} />
                </div>
                {drawsWindowControls && (
                  <label className="settings-row">
                    <span>Show on the right</span>
                    <input
                      type="checkbox"
                      role="switch"
                      checked={windowSide === "right"}
                      onChange={(e) =>
                        onWindowSide(e.target.checked ? "right" : "left")
                      }
                    />
                  </label>
                )}
              </div>

            </>
          ) : window.desktop?.platform === "darwin" ? (
            <p className="note">
              macOS draws the window controls, so they stay in the top-left
              corner.
            </p>
          ) : null}
        </section>}
        {section === "privacy" && <PrivacySettings state={state} api={api} perform={inSection("privacy")} busy={pending("privacy")} />}
        {section === "branding" && <BrandingSection
          api={api}
          perform={inSection("branding")}
          busy={pending("branding")}
          onNotice={onNotice}
        />}
        {section === "mcp" && <>{assistants}<details className="settings-group settings-details settings-agent-advanced"><summary>Connection controls</summary><McpSection api={api} perform={inSection("mcp")} busy={pending("mcp")} onCopied={onCopied} onError={onError} /></details></>}
        {section === "about" && <WorkspaceBackup api={api} perform={inSection("backup")} busy={pending("backup") || mailWorkPending} />}
        {section === "about" && <section>
          <dl className="settings-facts settings-group">
            <AboutVersion />
            <div><dt>Storage</dt><dd>{aboutStorageSentence(window.desktop?.credentialFallback)}.</dd></div>
            <div><dt>Sync</dt><dd>IMAP watches for changes. Gmail checks every 15 seconds, with periodic full sync for recovery.</dd></div>
            <div><dt>Closing</dt><dd>Closing the desktop window keeps it running in the tray. Use Quit in the tray menu to exit.</dd></div>
            <div><dt>Notifications</dt><dd>New unread mail can show a desktop notification when enabled and allowed by the system.</dd></div>
            <div><dt>Archive</dt><dd>Moves mail out of your provider's inbox.</dd></div>
            <div><dt>Snooze</dt><dd>Local to this client.</dd></div>
            <div><dt>Disconnect</dt><dd>Permanently deletes all local drafts for that account, including messages that may already have been sent, and removes its local account and cache. Your provider mailbox stays intact.</dd></div>
          </dl>
        </section>}
      </div>
    </main>
  );
}

function AccountNameForm({ account, busy, error, onSave, onCancel }: {
  account: Account; busy: boolean; error: string;
  onSave: (name: string) => Promise<void>; onCancel: () => void;
}) {
  const { on: privacy } = useContext(PrivacyContext);
  const [name, setName] = useState(account.name || "");
  const [focused, setFocused] = useState(false);
  const inputId = useId();
  return <form className="account-name-form" onSubmit={(event) => { event.preventDefault(); if (!busy) void onSave(name.trim().slice(0, 80)); }}>
    <label htmlFor={inputId}>Account name</label>
    <input id={inputId} maxLength={80} value={privacy && !focused ? "" : name} disabled={busy}
      placeholder={privacy && !focused ? "Focus to edit" : "Use email address"}
      onFocus={() => setFocused(true)} onBlur={() => setFocused(false)} onChange={(event) => setName(event.target.value)}
      aria-describedby={error ? `${inputId}-error` : undefined} />
    <button type="submit" className="button" disabled={busy}>Save</button>
    <button type="button" className="button" disabled={busy} onClick={onCancel}>Cancel</button>
    {error && <Notice text={error} id={`${inputId}-error`} />}
  </form>;
}
