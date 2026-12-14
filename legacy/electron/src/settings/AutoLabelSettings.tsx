import { useContext, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { autoLabelOrder, autoLabelPreviewLimit, type AutoLabel, type AutoLabelDefinition, type AutoLabelPreview, type AutoLabelRun } from "../../shared/auto-labels";
import { inboxTabs } from "../../shared/inbox-tabs";
import type { Account } from "../../shared/types";
import type { Api } from "../api";
import { accountLabel } from "../mail-ui";
import { readerDate, tabName } from "../mail/format";
import { ContextMenu, mailMenuRequest } from "../ui/ContextMenu";
import { More } from "../ui/icons";
import { PrivateField } from "../ui/PrivateField";
import { PrivacyContext, Redact } from "../ui/Privacy";
import { Notice, useFeedbackState } from "../ui/Toasts";

/** Create, edit and preview local labels for one account at a time. */
export function AutoLabelSettings({ labels, runs, accounts, ai, api, onChanged, onView }: {
  labels: AutoLabel[];
  runs: AutoLabelRun[];
  accounts: Account[];
  ai: boolean;
  api: Api;
  onChanged: () => Promise<unknown>;
  onView?: (label: AutoLabel) => void;
}) {
  const { on: privacy } = useContext(PrivacyContext);
  const [editor, setEditor] = useState<{ definition: AutoLabelDefinition; previous?: AutoLabel }>();
  const [preview, setPreview] = useState<AutoLabelPreview>();
  const [applyPreview, setApplyPreview] = useState(false);
  const [bulk, setBulk] = useState<{ label: AutoLabel; preview: AutoLabelPreview }>();
  const [menu, setMenu] = useState<ReturnType<typeof mailMenuRequest>>();
  const [busy, setBusy] = useState<"preview" | "save" | "remove" | "control" | "undo">();
  const [error, setError] = useFeedbackState();
  const request = useRef<AbortController>(undefined);
  useEffect(() => () => request.current?.abort(), []);

  const clearPreview = () => {
    setPreview(undefined);
    setApplyPreview(false);
    setError("");
  };
  const definitionOf = ({ accountId, name, match, tab, except }: AutoLabel): AutoLabelDefinition => ({ accountId, name, match, tab, except });
  const open = (previous?: AutoLabel) => {
    clearPreview();
    setBulk(undefined);
    const definition: AutoLabelDefinition = previous ? definitionOf(previous) : {
      accountId: accounts[0]?.id ?? "", name: "", match: { kind: "filter", query: "" } as const, tab: null,
    };
    setEditor({ definition, previous });
  };
  const change = (patch: Partial<AutoLabelDefinition>) => {
    clearPreview();
    setEditor(current => current && ({ ...current, definition: { ...current.definition, ...patch } }));
  };
  const perform = async (action: NonNullable<typeof busy>, operation: (signal: AbortSignal) => Promise<void>) => {
    if (request.current) return;
    const controller = new AbortController();
    request.current = controller;
    setBusy(action);
    setError("");
    try { await operation(controller.signal); }
    catch (failure) {
      if (!controller.signal.aborted) setError(failure instanceof Error ? failure.message : "Auto Label action failed.");
    } finally {
      request.current = undefined;
      if (!controller.signal.aborted) setBusy(undefined);
    }
  };
  const refresh = async () => {
    try { await onChanged(); }
    catch { setError("Change saved. Refresh the inbox to see it."); }
  };
  const definition = editor?.definition;
  const match = definition?.match;
  const ready = !!definition?.accountId && !!definition.name.trim() &&
    (match?.kind === "filter" ? !!match.query.trim() : !!match?.prompt.trim() && ai);
  const ordered = accounts.flatMap(account => labels.filter(label => label.accountId === account.id).sort(autoLabelOrder));
  const labelName = (labelId: string) => {
    const index = labels.findIndex(label => label.id === labelId);
    return index < 0 ? "Removed Auto Label" : privacy ? `Auto Label ${index + 1}` : labels[index].name;
  };
  return <><div className="settings-group">
    <div className="rule-row">
      <div><h2>Auto Labels</h2><span>Label new mail automatically. You can also send matches to an Inbox tab.</span></div>
      <button type="button" className="button" disabled={!accounts.length || !!editor || !!busy} onClick={() => open()}>New Auto Label</button>
    </div>
    {ordered.map(label => {
      const owner = accounts.findIndex(account => account.id === label.accountId);
      const displayName = labelName(label.id);
      const siblings = ordered.filter(item => item.accountId === label.accountId);
      const position = siblings.indexOf(label);
      const control = (action: "up" | "down" | "pause" | "resume") => {
        setBulk(undefined);
        void perform("control", async signal => {
          await api(`/auto-labels/${label.id}/control`, "PATCH", { revision: label.revision, action, position }, signal);
          await refresh();
        });
      };
      return <div className="rule-row" key={label.id}>
        <div><p><Redact text={displayName} /></p><span>{owner >= 0 ? `${accountLabel(accounts[owner], owner, privacy, accounts)} · ` : ""}
          Priority {position + 1} · {label.match.kind === "ai" ? "AI rule" : "Filter"}{label.tab && ` · ${tabName(label.tab)}`}{label.except && " · Has exception"}{label.paused && " · Paused"}</span></div>
        {onView && <button type="button" className="link" disabled={!!busy} onClick={() => onView(label)}>View mail</button>}
        <button type="button" className="icon" disabled={!!busy} aria-label={`More actions for ${displayName}`} aria-haspopup="menu"
          aria-expanded={menu?.mailId === label.id} onClick={event => setMenu(mailMenuRequest(event, label.id))}><More size={18} /></button>
        {menu?.mailId === label.id && createPortal(<ContextMenu x={menu.x} y={menu.y} anchor={menu.anchor}
          label={`Actions for ${displayName}`} onClose={() => setMenu(undefined)} actions={[
            { id: "edit", label: "Edit", run: () => open(label) },
            { id: "pause", label: label.paused ? "Resume" : "Pause", disabled: !!editor, run: () => control(label.paused ? "resume" : "pause") },
            { id: "up", label: "Move up", disabled: !!editor || position === 0, run: () => control("up") },
            { id: "down", label: "Move down", disabled: !!editor || position === siblings.length - 1, run: () => control("down") },
            { id: "preview", label: "Preview cached mail", disabled: !!editor || label.paused || (label.match.kind === "ai" && !ai), run: () => {
              setBulk(undefined);
              void perform("preview", async signal => {
                const preview = await api<AutoLabelPreview>("/auto-labels/preview", "POST", {
                  definition: definitionOf(label), edit: { id: label.id, revision: label.revision }, bulk: true,
                }, signal);
                setBulk({ label, preview });
              });
            } },
            { id: "remove", label: "Remove", run: () => void perform("remove", async signal => {
              await api(`/auto-labels/${label.id}`, "DELETE", { revision: label.revision }, signal);
              setBulk(undefined);
              if (editor?.previous?.id === label.id) { setEditor(undefined); clearPreview(); }
              await refresh();
            }) },
          ]} />, menu.anchor.closest('[role="dialog"]') ?? document.body)}
      </div>;
    })}
    {ordered.length > 0 && <p className="note">Rules higher in an account’s order route first. Pausing stops future matches and keeps existing labels.</p>}
    {editor && definition && match && <form className="settings-form" aria-label="Auto Label editor" onSubmit={event => {
      event.preventDefault();
      if (!preview || !ready) return;
      void perform("save", async signal => {
        try { await api("/auto-labels", "POST", { token: preview.token, applyPreview }, signal); }
        catch (failure) { setPreview(undefined); throw failure; }
        setEditor(undefined);
        clearPreview();
        await refresh();
      });
    }}>
      <label>Account
        <select value={definition.accountId} disabled={!!busy || !!editor.previous} onChange={event => change({ accountId: event.target.value })}>
          {accounts.map((account, index) => <option key={account.id} value={account.id}>{accountLabel(account, index, privacy, accounts)}</option>)}
        </select>
      </label>
      <PrivateField label="Label name" maxLength={60} value={definition.name} required disabled={!!busy} onChange={name => change({ name })} />
      <label>Match using
        <select value={match.kind} disabled={!!busy} onChange={event => change({
          match: event.target.value === "ai" ? { kind: "ai", prompt: "" } : { kind: "filter", query: "" },
        })}>
          <option value="filter">Mail search filter</option>
          <option value="ai">Plain-language AI rule</option>
        </select>
      </label>
      {match.kind === "filter" ? <>
        <PrivateField label="Search filter" maxLength={500} value={match.query} required disabled={!!busy} onChange={query => change({ match: { kind: "filter", query } })} />
        <p className="note">Use the same filters as search, such as <code>from:github.com subject:failed</code>.</p>
      </> : <>
        <PrivateField label="What should match?" value={match.prompt} required multiline disabled={!!busy} onChange={prompt => change({ match: { kind: "ai", prompt } })} />
        <p className="note">{ai ? "Preview and future matches send the sender, subject and a short preview to your configured AI sorter." : "Connect an AI sorter in Google and connections to use plain-language rules."}</p>
      </>}
      <PrivateField label="Except when (optional search filter)" maxLength={500} value={definition.except ?? ""} disabled={!!busy}
        onChange={except => change({ except: except.trim() ? except : undefined })} />
      <p className="note">For example, use <code>from:person@example.com</code> to keep that sender out of this rule.</p>
      <label>Move matches to
        <select value={definition.tab ?? ""} disabled={!!busy} onChange={event => change({ tab: inboxTabs.find(tab => tab.id === event.target.value)?.id ?? null })}>
          <option value="">Label only</option>
          {inboxTabs.map(tab => <option key={tab.id} value={tab.id}>{tab.label}</option>)}
        </select>
      </label>
      <div className="form-actions">
        <button type="button" className="button" disabled={!ready || !!busy} onClick={() => {
          clearPreview();
          void perform("preview", async signal => setPreview(await api<AutoLabelPreview>("/auto-labels/preview", "POST", {
            definition, ...(editor.previous ? { edit: { id: editor.previous.id, revision: editor.previous.revision } } : {}),
          }, signal)));
        }}>{busy === "preview" ? "Checking recent mail…" : "Preview matches"}</button>
      </div>
      {preview && <div aria-label="Auto Label preview" aria-live="polite">
        <p>{preview.matches.length} of {preview.examined} messages matched. Preview checks up to {autoLabelPreviewLimit} recent Inbox emails.</p>
        {preview.matches.length > 0 && <ul>{preview.matches.map((mail, index) => <li key={mail.id}>
          {privacy ? `Match ${index + 1}` : <Redact text={mail.subject || "(no subject)"} />}
        </li>)}</ul>}
        {preview.matches.length > 0 && <label className="settings-checkbox">
          <input type="checkbox" checked={applyPreview} disabled={!!busy} onChange={event => setApplyPreview(event.target.checked)} />
          Also apply to these preview matches
        </label>}
        {editor.previous && <p className="note">Changing the filter, prompt or exception clears older matches for this label.</p>}
      </div>}
      <div className="form-actions">
        <button type="button" className="link" disabled={!!busy} onClick={() => { setEditor(undefined); clearPreview(); }}>Cancel</button>
        <button className="button" disabled={!ready || !preview || !!busy}>{busy === "save" ? "Saving…" : "Save Auto Label"}</button>
      </div>
    </form>}
    {error && <Notice text={error} />}
  </div>
    {bulk && <section aria-labelledby="cached-mail-preview-heading" aria-live="polite">
      <h2 id="cached-mail-preview-heading">Cached mail preview</h2>
      <p className="note"><Redact text={labelName(bulk.label.id)} /> · {bulk.preview.changes?.length ?? 0} emails will change. Checked {bulk.preview.examined} of up to {autoLabelPreviewLimit} recent Inbox emails for this rule’s account. No other email or provider state will change.</p>
      <div className="settings-group">
        {bulk.preview.changes?.map((mail, index) => <div className="rule-row" key={mail.id}>
          <div><p>{privacy ? `Email ${index + 1}` : <Redact text={mail.subject || "(no subject)"} />}</p></div>
          <span><time dateTime={new Date(mail.date).toISOString()}>{readerDate(mail.date)}</time></span>
        </div>)}
        <div className="settings-row">
          <button type="button" className="button" disabled={!!busy} onClick={() => setBulk(undefined)}>Cancel preview</button>
          <button type="button" className="button" disabled={!!busy || !bulk.preview.changes?.length} onClick={() => void perform("save", async signal => {
            try { await api("/auto-labels", "POST", { token: bulk.preview.token, applyPreview: true }, signal); }
            finally { setBulk(undefined); }
            await refresh();
          })}>Apply to previewed mail</button>
        </div>
      </div>
    </section>}
    {!!runs.length && <>
      <h2 id="auto-label-runs-heading">Recent runs</h2>
      <section className="settings-group" aria-labelledby="auto-label-runs-heading">
        {[...runs].sort((a, b) => b.at - a.at).map(run => {
          const owner = accounts.findIndex(account => account.id === run.accountId);
          return <div className="rule-row" key={run.id}>
            <div><p><Redact text={labelName(run.labelId)} /> · {run.count} {run.count === 1 ? "email" : "emails"}</p>
              <span>{owner >= 0 && `${accountLabel(accounts[owner], owner, privacy, accounts)} · `}<time dateTime={new Date(run.at).toISOString()}>{readerDate(run.at)}</time></span>
            </div>
            {run.undoneAt ? <span>Undone</span> : <button className="button" type="button" disabled={!!busy || !!editor}
              onClick={() => void perform("undo", async signal => {
                setBulk(undefined);
                await api(`/auto-label-runs/${run.id}/undo`, "POST", { accountId: run.accountId }, signal);
                await refresh();
              })}>Undo run</button>}
          </div>;
        })}
      </section>
    </>}
  </>;
}
