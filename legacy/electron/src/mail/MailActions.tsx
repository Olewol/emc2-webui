import { useEffect, useId, useRef, useState, type ComponentType, type MouseEvent } from "react";
import type { RendererMail as Mail } from "../../shared/types";
import { Archive, ArrowLeft, Bell, CalendarPlus, Check, ChevronDown, ChevronUp, CircleCheck, Clock, Close, Inbox, Mail as MailUnread, More, Pin, Reply, Sort, Sun, TaskSquare, Trash } from "../ui/icons";

type Icon = ComponentType<{ color?: string; size?: number }>;

// Keep the accessible name when compact layouts hide the visible label.
export function Tool({ label, text = label, title, Icon, className, disabled, busy, pressed, onClick }: {
  label: string;
  text?: string;
  title?: string;
  Icon: Icon;
  className?: string;
  disabled?: boolean;
  busy?: boolean;
  pressed?: boolean;
  onClick: (event: MouseEvent<HTMLButtonElement>) => void;
}) {
  return (
    <button type="button" className={className ? `tool ${className}` : "tool"} aria-label={label} title={title ?? label}
      disabled={disabled} aria-busy={busy} aria-pressed={pressed} onClick={onClick}>
      {/* The glyphs are drawn on a 24-unit grid, so size 20 renders the
          strokes at about 16px inside the 32px cells. */}
      <Icon color="currentColor" size={20} />
      <span className="tool-label">{text}</span>
    </button>
  );
}

/**
 * The toolbar for the selected or opened email, grouped as Mail groups it:
 * Archive, Trash and Snooze (Return to inbox for snoozed mail), then Reply and
 * Mark as read. Opened mail adds a close control at the right.
 *
 * Reply stays with the primary actions; the remaining secondary actions sit in
 * one "More email actions" group. Compact reader toolbars present that group
 * as a menu behind its toggle, and labelled toolbars show it inline. The
 * buttons stay mounted either way, so names and shortcuts do not change.
 */
export function MailActions({
  mail, opened, reading, busy, mutationBusy = busy, syncing, snoozed, trashUnavailable, shortcut, paper,
  onRead, onUnread, onInbox, onReply, onArchive, onTrash, onSnooze, onUnsnooze, onClose,
  onPrevious, onNext, previousDisabled, nextDisabled, onPin, onHandle, onUnhandle, onTrack, onSchedule, onTogglePaper, onMoveTab, onRemind, reminderLabel,
}: {
  mail: Mail;
  opened: boolean;
  reading: boolean;
  busy: boolean;
  mutationBusy?: boolean;
  syncing: boolean;
  snoozed: boolean;
  trashUnavailable?: string;
  shortcut: (action: "done" | "snooze" | "reply" | "read" | "pin") => string;
  onRead: () => void;
  onUnread?: () => void;
  onInbox?: () => void;
  onReply: () => void;
  onArchive: () => void;
  onTrash: () => void;
  onSnooze: (event: MouseEvent<HTMLButtonElement>) => void;
  onUnsnooze: () => void;
  onClose: () => void;
  onPrevious?: () => void;
  onNext?: () => void;
  previousDisabled?: boolean;
  nextDisabled?: boolean;
  onPin?: () => void;
  /* Local: hides mail from the Inbox without changing the provider. */
  onHandle?: () => void;
  onUnhandle?: () => void;
  onTrack?: () => void;
  onSchedule?: () => void;
  onMoveTab?: () => void;
  onRemind?: () => void;
  reminderLabel?: string;
  /* The dark scheme's per-message light reading surface; off in light mode. */
  paper?: boolean;
  onTogglePaper?: () => void;
}) {
  const readLabel = reading ? "Marking as read…" : mail.unread ? "Mark as read" : "Read";
  const [moreOpen, setMoreOpen] = useState(false);
  const more = useRef<HTMLDivElement>(null);
  const moreId = useId();
  useEffect(() => {
    if (!moreOpen) return;
    const dismiss = (event: PointerEvent) => {
      if (event.target instanceof Node && !more.current?.contains(event.target)) setMoreOpen(false);
    };
    document.addEventListener("pointerdown", dismiss, true);
    return () => document.removeEventListener("pointerdown", dismiss, true);
  }, [moreOpen]);
  useEffect(() => setMoreOpen(false), [mail.id]);
  return (
    <div className="mail-actions" role="group" aria-label={opened ? "Opened email actions" : "Selected email actions"}>
      {opened && <Tool label="Back to mail list" text="Back" title="Back to mail list (Esc)" Icon={ArrowLeft} className="reader-back" onClick={onClose} />}
      <div className="tool-group">
        <Tool label="Archive" title={`Archive in your provider (${shortcut("done")})`} Icon={Archive}
          disabled={mutationBusy || syncing || mail.archived || mail.direction === "sent"} onClick={onArchive} />
        {mail.handled ? onUnhandle && <Tool label="Return to inbox" title="Return to inbox (undo Handled)" Icon={Inbox} disabled={mutationBusy} onClick={onUnhandle} />
          : onHandle && <Tool label="Mark handled" text="Handled" title="Mark handled: leaves the Inbox in this app only; the provider mailbox is unchanged" Icon={CircleCheck}
            disabled={mutationBusy || mail.archived || mail.direction === "sent"} onClick={onHandle} />}
        {onInbox && mail.archived && <Tool label="Move to Inbox" Icon={Inbox} disabled={mutationBusy || syncing || mail.direction === "sent"} onClick={onInbox} />}
        <Tool label="Move to Trash" text="Trash" title={trashUnavailable || "Move to Trash"} Icon={Trash}
          disabled={mutationBusy || syncing || !!trashUnavailable} onClick={onTrash} />
        {mail.direction === "sent" && onRemind ? (
          <Tool label={reminderLabel ?? "Remind me if no reply"} text="Reminder" Icon={Bell} disabled={busy} onClick={onRemind} />
        ) : snoozed ? (
          <Tool label="Return to inbox" Icon={Inbox} disabled={mutationBusy || syncing} onClick={onUnsnooze} />
        ) : (
          <Tool label="Snooze" title={`Snooze (${shortcut("snooze")})`} Icon={Clock}
            disabled={mutationBusy || syncing || mail.archived || mail.direction === "sent"} onClick={onSnooze} />
        )}
      </div>
      <div className="tool-group">
        <Tool label="Reply" title={`Reply (${shortcut("reply")})`} Icon={Reply} disabled={busy} onClick={onReply} />
      </div>
      <div className="mail-actions-more" ref={more} data-open={moreOpen || undefined}
        onKeyDown={(event) => {
          if (event.key !== "Escape" || !moreOpen) return;
          event.preventDefault();
          event.stopPropagation();
          setMoreOpen(false);
          more.current?.querySelector<HTMLButtonElement>(".mail-actions-more-toggle")?.focus();
        }}
        onBlur={(event) => { if (!event.currentTarget.contains(event.relatedTarget)) setMoreOpen(false); }}>
      <button type="button" className="tool mail-actions-more-toggle" aria-label="More email actions" title="More email actions"
        aria-expanded={moreOpen} aria-controls={moreId} onClick={() => setMoreOpen(open => !open)}>
        <More color="currentColor" size={20} />
      </button>
      <div className="mail-actions-overflow" id={moreId} role="group" aria-label="More email actions"
        onClick={(event) => {
          if (!moreOpen || !(event.target instanceof Element) || !event.target.closest(".tool")) return;
          // The menu hides its buttons when it closes, so focus returns to the toggle.
          more.current?.querySelector<HTMLButtonElement>(".mail-actions-more-toggle")?.focus();
          setMoreOpen(false);
        }}>
      <div className="tool-group">
        <Tool label={readLabel} text="Read" title={`${readLabel} (${shortcut("read")})`} Icon={Check} disabled={mutationBusy || mail.direction === "sent" || !mail.unread || reading} busy={reading} onClick={onRead} />
        {onUnread && <Tool label="Mark as unread" text="Unread" Icon={MailUnread} disabled={mutationBusy || syncing || mail.direction === "sent" || mail.unread || reading} onClick={onUnread} />}
        {onPin && <Tool label={mail.pinned ? "Unpin email" : "Pin email"} text={mail.pinned ? "Unpin" : "Pin"} title={`${mail.pinned ? "Unpin email" : "Pin email for reference"} (local to this app, ${shortcut("pin")})`} Icon={Pin}
          disabled={mutationBusy} onClick={onPin} />}
      </div>
      {(onTrack || onSchedule) && <div className="tool-group">
        {onTrack && <Tool label="Track work" text="Track" Icon={TaskSquare} disabled={busy} onClick={onTrack} />}
        {onSchedule && <Tool label="Schedule meeting" text="Meeting" Icon={CalendarPlus} disabled={busy} onClick={onSchedule} />}
      </div>}
      {onMoveTab && <div className="tool-group">
        <Tool label="Move to tab" Icon={Sort} disabled={mutationBusy || syncing || mail.archived || !!mail.handled || mail.direction === "sent"} onClick={() => {
          setMoreOpen(false);
          onMoveTab();
        }} />
      </div>}
      {opened && onTogglePaper && <div className="tool-group">
        <Tool label="Light background" title="Read this message on a light background" Icon={Sun} pressed={paper} onClick={onTogglePaper} />
      </div>}
      </div>
      </div>
      <span role="status">{reading ? "Read update pending." : mutationBusy ? "Updating email…" : ""}</span>
      {trashUnavailable && <span id="trash-unavailable">{trashUnavailable}</span>}
      {opened && <div className="tool-group reader-navigation" role="group" aria-label="Reader navigation">
        {onPrevious && <Tool label="Previous email" Icon={ChevronUp} disabled={previousDisabled} onClick={onPrevious} />}
        {onNext && <Tool label="Next email" Icon={ChevronDown} disabled={nextDisabled} onClick={onNext} />}
      </div>}
      {opened && (
        <button type="button" className="tool reader-close-hint" aria-label="Close email" title="Close email (Esc)" onClick={onClose}>
          <kbd>Esc</kbd><Close color="currentColor" size={16} />
        </button>
      )}
    </div>
  );
}
