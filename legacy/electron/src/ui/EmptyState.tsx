import type { ReactNode } from "react";

/** One quiet empty-state treatment for mail-adjacent workspace and settings panes. */
export function EmptyState({ title, body, icon, children, compact = false }: {
  title: ReactNode;
  body?: ReactNode;
  icon?: ReactNode;
  children?: ReactNode;
  compact?: boolean;
}) {
  return (
    <div className={compact ? "empty-state compact" : "empty-state"}>
      {icon && <div className="empty-state-icon" aria-hidden="true">{icon}</div>}
      <p className="empty-state-title">{title}</p>
      {body && <p className="empty-state-body">{body}</p>}
      {children && <div className="empty-state-actions">{children}</div>}
    </div>
  );
}
