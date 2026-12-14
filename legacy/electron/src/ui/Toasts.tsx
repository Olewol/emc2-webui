import type { LocalMailUndo } from "../../shared/local-mail-undo";
import { createContext, useCallback, useContext, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { notificationDefaults, type NotificationPreferences } from "../notifications";
import { mailNotice, type NotificationMail } from "../../shared/notifications";
import { PrivacyContext, Redact } from "./Privacy";
import { Bell, Check, ChevronRight, Close, Info, Mail } from "./icons";
import { createPortal } from "react-dom";
import { notificationSound } from "./notification-sound";
import { useSwipe } from "./useSwipe";

export type Toast = { id: number; text: string; kind: "info" | "success" | "error"; eventId?: string; duration?: number; mail?: NotificationMail; undo?: LocalMailUndo };

export const NotificationContext = createContext<((text: string, kind?: Toast["kind"]) => void) | null>(null);
export const NotificationHostContext = createContext<((host: HTMLElement) => () => void) | null>(null);
export const NotificationTargetContext = createContext<HTMLElement | null>(null);

export function NotificationProvider({ push, children }: { push: NonNullable<React.ContextType<typeof NotificationContext>>; children: ReactNode }) {
  const [hosts, setHosts] = useState<HTMLElement[]>([]);
  const register = useCallback((host: HTMLElement) => {
    setHosts(current => [...current, host]);
    return () => setHosts(current => current.filter(value => value !== host));
  }, []);
  return <NotificationContext.Provider value={push}><NotificationHostContext.Provider value={register}>
    <NotificationTargetContext.Provider value={[...hosts].sort((a, b) => a.compareDocumentPosition(b) & 4 ? -1 : 1).at(-1) ?? null}>{children}</NotificationTargetContext.Provider>
  </NotificationHostContext.Provider></NotificationContext.Provider>;
}

// Keep field descriptions accessible while routing page feedback to one stack.
export function Notice({ text, kind = "error", id }: { text?: string; kind?: Toast["kind"]; id?: string }) {
  const push = useContext(NotificationContext);
  useEffect(() => { if (text) push?.(text, kind); }, [push, text, kind]);
  if (!text) return null;
  if (push) return id ? <span id={id} className="visually-hidden"><Redact text={text} /></span> : null;
  return <p id={id} role={kind === "error" ? "alert" : "status"}><Redact text={text} /></p>;
}

// Publish every attempt, even when an identical validation error was dismissed.
export function useFeedbackState(kind: Toast["kind"] = "error") {
  const push = useContext(NotificationContext);
  const [text, setText] = useState("");
  const set = useCallback((value: string) => {
    setText(value);
    if (value) push?.(value, kind);
  }, [push, kind]);
  return [text, set] as const;
}

export function useToasts(preferences: NotificationPreferences = notificationDefaults) {
  const currentPreferences = useRef(preferences);
  currentPreferences.current = preferences;
  const [toasts, setToasts] = useState<Toast[]>([]);
  const audio = useRef<ReturnType<typeof notificationSound> | undefined>(undefined);
  const sounded = useRef(0);
  useEffect(() => {
    if (window.desktop) return;
    const sound = notificationSound(window);
    audio.current = sound;
    return () => { audio.current = undefined; sound.close(); };
  }, []);
  useEffect(() => {
    const newest = toasts.at(-1)?.id ?? 0;
    if (newest <= sounded.current) return;
    sounded.current = newest;
    if (currentPreferences.current.sound === "system") audio.current?.play();
  }, [toasts]);
  const nextId = useRef(0);
  const push = useCallback((text: string, kind: Toast["kind"] = "info", eventId?: string, mail?: NotificationMail, undo?: LocalMailUndo) => {
    const value = currentPreferences.current;
    if (kind === "success" && !value.confirmations) return;
    if (kind === "info" && eventId?.startsWith("arrival:") && !value.newMail) return;
    const id = ++nextId.current;
    setToasts((current) => current.some((toast) => toast.kind === kind &&
      (eventId ? toast.eventId === eventId : !toast.eventId && toast.text === text))
      // Keep queued and mounted notices on the duration chosen when they arrived.
      ? current : [...current, { id, text, kind, eventId, duration: value.duration, mail, undo }]);
  }, []);
  const dismiss = useCallback((id: number) => setToasts((current) => current.filter((toast) => toast.id !== id)), []);
  const consumeUndo = useCallback((token: string) => setToasts(current => current.filter(toast => toast.undo?.token !== token)), []);
  return { toasts, push, dismiss, consumeUndo };
}

// Matches the slot collapse in mail-features.css so neighbours finish moving first.
const exitMs = 200;

function ToastItem({ toast, leaving, elapsed, onDismiss, preferences, onOpen, onUndo, undoDisabled, undoPending }: { toast: Toast; leaving: boolean; elapsed: Map<number, number>; onDismiss: (id: number) => void; preferences: NotificationPreferences; onOpen?: (id: string) => void; onUndo?: (receipt: LocalMailUndo) => void; undoPending?: (receipt: LocalMailUndo) => boolean; undoDisabled?: boolean }) {
  const { on: privacy } = useContext(PrivacyContext);
  const swipe = useSwipe(() => onDismiss(toast.id), !leaving);
  const isMail = toast.kind === "info" && (Boolean(toast.mail) || toast.eventId?.startsWith("arrival:"));
  const Icon = toast.kind === "error" ? Info : toast.kind === "success" ? Check : isMail ? Mail : Bell;
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const remaining = useRef(elapsed.get(toast.id) ?? toast.duration ?? 6000);
  useEffect(() => {
    if (leaving || toast.kind === "error" || toast.duration === 0 || hovered || focused) return;
    const started = Date.now();
    const timer = setTimeout(() => onDismiss(toast.id), remaining.current);
    return () => { clearTimeout(timer); remaining.current = Math.max(0, remaining.current - (Date.now() - started)); elapsed.set(toast.id, remaining.current); };
  }, [toast.id, toast.kind, toast.duration, leaving, hovered, focused, onDismiss, elapsed]);
  const mail = toast.mail;
  const text = mail ? mailNotice(mail, preferences, privacy) : toast.text;
  const lines = text.split("\n").filter(Boolean);
  const countOnly = isMail && /^\d+ new unread emails?\.$/.test(text);
  const mailTitle = countOnly ? text.slice(0, -1) : privacy || !lines.length ? "1 new unread email" : lines.length === 1 ? lines[0] : lines.slice(0, 2).join(" · ");
  const mailDetail = !countOnly && lines.length > 2 ? lines.slice(2).join(" ") : "";
  const live = toast.kind === "error" ? "alert" : "status";
  return <div className={leaving ? "toast-slot leaving" : "toast-slot"} inert={leaving}><div>
    <div ref={swipe} className={`toast toast-${toast.kind}${isMail ? " toast-mail" : ""}`} onMouseEnter={() => setHovered(true)} onMouseLeave={() => setHovered(false)}
      onFocus={() => setFocused(true)} onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) setFocused(false); }}>
      <span className="toast-icon" aria-hidden="true"><Icon size={17} /></span>
      <div className="toast-body" role={live} aria-atomic="true">
        <strong className={toast.kind === "success" ? "visually-hidden" : "toast-title"}>{isMail ? mailTitle : toast.kind === "error" ? "Needs attention" : toast.kind === "success" ? "Done" : "Update"}</strong>
        {isMail ? mailDetail && <div className="toast-text">{mailDetail}</div> : <div className="toast-text"><Redact text={text} /></div>}
      </div>
      {(toast.undo && onUndo) || (mail && preferences.openMail && onOpen) ? <div className="toast-actions">
        {toast.undo && onUndo && <button type="button" className="toast-open" disabled={undoDisabled || !!(toast.undo && undoPending?.(toast.undo))} onClick={() => { onUndo(toast.undo!); onDismiss(toast.id); }}>Undo</button>}
        {mail && preferences.openMail && onOpen && <button type="button" className="toast-open" onClick={() => { if (mail.id !== "sample") onOpen(mail.id); onDismiss(toast.id); }}>Open<ChevronRight size={13} /></button>}
      </div> : null}
      <button type="button" className="toast-dismiss" aria-label="Dismiss notification" title="Dismiss notification" onClick={() => onDismiss(toast.id)}><Close size={14} /></button>
    </div>
  </div></div>;
}

export function ToastStack({ outbox, notice, toasts, onDismiss, position = "bottom-right", preferences = notificationDefaults, onOpen, onUndo, undoDisabled, undoPending }: { outbox?: ReactNode; notice?: ReactNode; onUndo?: (receipt: LocalMailUndo) => void; undoPending?: (receipt: LocalMailUndo) => boolean; undoDisabled?: boolean; preferences?: NotificationPreferences; onOpen?: (id: string) => void; toasts: Toast[]; onDismiss: (id: number) => void; position?: NotificationPreferences["position"] }) {
  const host = useContext(NotificationTargetContext);
  const anchor = useRef<HTMLDivElement>(null);
  const [container] = useState(() => typeof document === "undefined" ? null : document.createElement("div"));
  useLayoutEffect(() => {
    if (!container) return;
    (host ?? anchor.current)?.append(container);
    return () => container.remove();
  }, [host, container]);
  // Dismissed notices stay mounted while they fade and their slot collapses.
  const [leaving, setLeaving] = useState<ReadonlySet<number>>(new Set());
  const timers = useRef(new Map<number, ReturnType<typeof setTimeout>>());
  useEffect(() => { const pending = timers.current; return () => pending.forEach(clearTimeout); }, []);
  const close = useCallback((id: number) => {
    if (timers.current.has(id)) return;
    if (window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) { onDismiss(id); return; }
    setLeaving((current) => new Set(current).add(id));
    timers.current.set(id, setTimeout(() => {
      timers.current.delete(id);
      setLeaving((current) => { const next = new Set(current); next.delete(id); return next; });
      onDismiss(id);
    }, exitMs));
  }, [onDismiss]);
  // Collapsing a notice into overflow keeps the display time it already used.
  const [elapsed] = useState(() => new Map<number, number>());
  useEffect(() => { for (const id of elapsed.keys()) if (!toasts.some((toast) => toast.id === id)) elapsed.delete(id); }, [toasts, elapsed]);
  const [expanded, setExpanded] = useState(false);
  // The newest three stay visible so an arrival is never hidden; older errors stay too.
  const recent = new Set(toasts.slice(-3));
  const visible = expanded ? toasts : toasts.filter((toast) => recent.has(toast) || toast.kind === "error");
  const hidden = expanded ? 0 : toasts.length - visible.length;
  const overflow = expanded ? toasts.length > 3 : hidden > 0;
  useEffect(() => { if (toasts.length <= 3) setExpanded(false); }, [toasts.length]);
  const stack = <section className={`toast-stack toast-stack-${position}`} aria-label="Notifications">
    {outbox}
    {notice}
    {visible.map((toast) => <ToastItem key={toast.id} toast={toast} leaving={leaving.has(toast.id)} elapsed={elapsed} onDismiss={close} preferences={preferences} onOpen={onOpen} onUndo={onUndo} undoDisabled={undoDisabled} undoPending={undoPending} />)}
    {overflow && <div className="toast-overflow" data-expanded={expanded || undefined}>
      <div className="toast-overflow-bar">
        <span role="status">{expanded ? `Showing all ${toasts.length} individual notifications` : `${hidden} more individual ${hidden === 1 ? "notification" : "notifications"}`}</span>
        <button type="button" onClick={() => setExpanded((current) => !current)}>{expanded ? "Collapse" : "Expand"}</button>
        <button type="button" className="toast-dismiss-all" onClick={() => toasts.forEach((toast) => close(toast.id))}>Dismiss all</button>
      </div>
    </div>}
  </section>;
  return container ? <><div ref={anchor} className="notification-host" />{createPortal(stack, container)}</> : stack;
}
