import { useContext, useEffect, useRef, useState } from "react";
import { version } from "../../../../package.json";
import { Bell, ChevronRight, Close } from "../ui/icons";
import { NotificationTargetContext } from "../ui/Toasts";

const dismissalKey = "emc2.rust-backup-notice.0.3.0.dismissed";

export function RustBackupNotice({ visible, onOpenBackup }: { visible: boolean; onOpenBackup: () => boolean }) {
  const [dismissed, setDismissed] = useState(() => {
    try { return localStorage.getItem(dismissalKey) === "yes"; } catch { return false; }
  });
  const shortcut = useRef<HTMLButtonElement>(null);
  const restoreShortcutFocus = useRef(false);
  const dialogHost = useContext(NotificationTargetContext);
  useEffect(() => {
    if (!visible || dialogHost || !restoreShortcutFocus.current) return;
    restoreShortcutFocus.current = false;
    const document = shortcut.current?.ownerDocument;
    if (document && (!document.activeElement || document.activeElement === document.body)) {
      shortcut.current?.focus();
    }
  }, [visible, dialogHost]);
  if (!visible || version !== "0.3.0" || window.desktop?.mailService !== "node" || !window.desktop.workspaceBackup || dismissed) return null;
  const dismiss = () => {
    try { localStorage.setItem(dismissalKey, "yes"); } catch { /* Dismiss for this session. */ }
    setDismissed(true);
  };
  return <div className="toast-slot"><div><div className="toast toast-info">
    <span className="toast-icon" aria-hidden="true"><Bell size={17} /></span>
    <div className="toast-body" role="status" aria-atomic="true">
      <strong className="toast-title">Back up before Rust</strong>
      <div className="toast-text">The next update moves to Rust.</div>
    </div>
    <div className="toast-actions">
      <button ref={shortcut} type="button" className="toast-open" onClick={() => { restoreShortcutFocus.current = onOpenBackup(); }}>Open backup settings<ChevronRight size={13} /></button>
    </div>
    <button type="button" className="toast-dismiss" aria-label="Dismiss Rust backup reminder" title="Dismiss Rust backup reminder" onClick={dismiss}><Close size={14} /></button>
  </div></div></div>;
}
