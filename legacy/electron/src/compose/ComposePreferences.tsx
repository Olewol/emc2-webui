import { Notice, useFeedbackState } from "../ui/Toasts";
import { changeComposeText } from "../../shared/compose-content";
import { useContext, useRef } from "react";
import type { ComposePreferences, ComposeTemplate } from "../../shared/mail-features";
import { PrivacyContext } from "../ui/Privacy";
import { SearchPicker } from "../ui/SearchPicker";
import type { Compose } from "./ComposePanel";

const signatureSuffix = (signature: string) => signature ? `\n\n-- \n${signature}` : "";

export function initialCompose(accountId: string, preferences: ComposePreferences, overrides: Partial<Compose> = {}): Compose {
  const draft = { accountId, to: [], subject: "", body: "", ...overrides };
  const suffix = signatureSuffix(preferences.signatures[draft.accountId] || "");
  return { ...draft, ...changeComposeText(draft, draft.body + (suffix && !draft.body.endsWith(suffix) ? suffix : "")) };
}

export function changeComposeAccount(draft: Compose, accountId: string, preferences: ComposePreferences): Compose {
  if (accountId === draft.accountId) return draft;
  const previous = signatureSuffix(preferences.signatures[draft.accountId] || "");
  const next = signatureSuffix(preferences.signatures[accountId] || "");
  const body = previous
    ? draft.body.endsWith(previous) ? draft.body.slice(0, -previous.length) + next : draft.body
    : draft.body + (next && !draft.body.endsWith(next) ? next : "");
  return { ...draft, accountId, ...changeComposeText(draft, body), threadId: undefined };
}

export function insertComposeTemplate(draft: Compose, template: ComposeTemplate, preferences: ComposePreferences): Compose {
  const suffix = signatureSuffix(preferences.signatures[draft.accountId] || "");
  const hasSignature = !!suffix && draft.body.endsWith(suffix);
  const body = hasSignature ? draft.body.slice(0, -suffix.length) : draft.body;
  return {
    ...draft,
    subject: draft.subject || template.subject,
    ...changeComposeText(draft, body + (body && template.body ? "\n\n" : "") + template.body + (hasSignature ? suffix : "")),
  };
}

export function ComposePreferenceControls({ draft, preferences, busy, onChange }: {
  draft: Compose;
  preferences: ComposePreferences;
  busy: boolean;
  onChange: (draft: Compose) => void;
}) {
  const { on: privacy } = useContext(PrivacyContext);
  const root = useRef<HTMLDivElement>(null);
  const [error, setError] = useFeedbackState();
  if (!preferences.templates.length) return null;
  const focusEditor = () => root.current?.closest('[role="dialog"]')?.querySelector<HTMLElement>('[aria-label="Message body"]')?.focus();
  return <div ref={root}>
    <SearchPicker className="compose-preference-controls compose-template-picker" label="Template" placeholder="Search templates…"
      listLabel="Templates" empty="No matching templates" options={preferences.templates} disabled={busy}
      optionKey={item => item.id} searchText={item => `${item.name}\n${item.subject}\n${item.body}`}
      optionLabel={item => privacy ? `Template ${preferences.templates.indexOf(item) + 1}` : item.name} onEscape={focusEditor}
      onPick={template => {
        try {
          onChange(insertComposeTemplate(draft, template, preferences));
          setError("");
          focusEditor();
        } catch { setError("Unable to insert this template without changing your message. Your current text is unchanged."); return false; }
      }}
      action={(pick, hasMatch) => <>
        <button className="button" type="button" disabled={busy || !hasMatch} onClick={pick}>Insert template</button>
        {error && <Notice text={error} />}
      </>} />
  </div>;
}
