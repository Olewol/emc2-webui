import { useEffect, useId, useRef, useState, type ReactNode } from "react";

export function SearchPicker<T>({ label, inputId, placeholder, listLabel, empty, options, optionKey, searchText, optionLabel,
  disabled, onPick, onEscape, className, limit, action }: {
  label?: string;
  inputId?: string;
  placeholder: string;
  listLabel: string;
  empty: string;
  options: readonly T[];
  optionKey: (option: T) => string;
  searchText: (option: T) => string;
  optionLabel: (option: T) => ReactNode;
  disabled?: boolean;
  onPick: (option: T) => boolean | void;
  onEscape?: () => void;
  className?: string;
  limit?: number;
  action?: (pick: () => void, hasMatch: boolean) => ReactNode;
}) {
  const id = useId();
  const root = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState("");
  useEffect(() => { if (disabled) setOpen(false); }, [disabled]);
  useEffect(() => {
    if (!open) return;
    const away = (event: MouseEvent) => { if (!root.current?.contains(event.target as Node)) setOpen(false); };
    window.addEventListener("mousedown", away);
    return () => window.removeEventListener("mousedown", away);
  }, [open]);
  const needle = query.trim().toLocaleLowerCase();
  const matches = options.filter(item => !needle || searchText(item).toLocaleLowerCase().includes(needle)).slice(0, limit);
  const optionId = (index: number) => `${id}-${index}`;
  const active = matches.find(item => optionKey(item) === selected) ?? matches[0];
  const pick = (item: T | undefined) => {
    if (disabled || item === undefined || onPick(item) === false) return;
    setOpen(false); setQuery(""); setSelected("");
  };
  return <div className={className} ref={root} data-escape-owner={open || undefined}
    onKeyDown={event => {
      if (event.key !== "Escape" || !open || event.nativeEvent.isComposing) return;
      event.preventDefault(); event.stopPropagation(); setOpen(false); onEscape?.();
    }}>
    <div className="search-picker">
      {label && <label htmlFor={inputId ?? id}>{label}</label>}
        <input id={inputId ?? id} role="combobox" aria-autocomplete="list" aria-haspopup="listbox" aria-expanded={open}
          aria-controls={open ? `${id}-list` : undefined}
          aria-activedescendant={open && active !== undefined ? optionId(matches.indexOf(active)) : undefined}
          placeholder={placeholder} value={query} disabled={disabled} autoComplete="off"
          onFocus={() => setOpen(true)} onClick={() => setOpen(true)}
          onChange={event => { setQuery(event.target.value); setSelected(""); setOpen(true); }}
          onKeyDown={event => {
            if (event.nativeEvent.isComposing) return;
            if (event.key === "Tab") {
              setOpen(false);
            } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
              event.preventDefault(); setOpen(true);
              if (!matches.length) return;
              const index = active === undefined ? 0 : matches.indexOf(active);
              const next = (index + (event.key === "ArrowDown" ? 1 : -1) + matches.length) % matches.length;
              setSelected(optionKey(matches[next]));
              document.getElementById(optionId(next))?.scrollIntoView?.({ block: "nearest" });
            } else if (event.key === "Enter") {
              event.preventDefault();
              if (open) pick(active);
            }
          }} />
      {open && <div className="search-picker-menu">
        <ul id={`${id}-list`} role="listbox" aria-label={listLabel}>
          {matches.map((item, index) => <li key={optionKey(item)} id={optionId(index)} role="option" aria-selected={active === item}
            onMouseDown={event => event.preventDefault()} onMouseMove={() => setSelected(optionKey(item))}
            onClick={() => pick(item)}>{optionLabel(item)}</li>)}
        </ul>
        {!matches.length && <p role="status">{empty}</p>}
      </div>}
    </div>
    {action?.(() => pick(active), active !== undefined)}
  </div>;
}
