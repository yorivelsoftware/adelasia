import {
  Activity,
  Archive,
  BookOpen,
  CalendarDays,
  ChevronDown,
  ChevronRight,
  ClipboardList,
  FileText,
  GitFork,
  Image,
  MapPin,
  Quote,
  Search,
  UsersRound,
  X,
} from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { api } from "./api";
import type { Entity, Kind } from "./model";

export const icons = {
  person: UsersRound,
  family: GitFork,
  event: CalendarDays,
  place: MapPin,
  source: BookOpen,
  citation: Quote,
  repository: Archive,
  media: Image,
  note: FileText,
  task: ClipboardList,
};
export const sessionIcons = {
  tree: GitFork,
  statistics: Activity,
  map: MapPin,
};

export function useEntity(id: string, version = 0) {
  const [record, setRecord] = useState<Entity | null>(null);
  useEffect(() => {
    let current = true;
    if (id)
      void api
        .get(id)
        .then((value) => {
          if (current) setRecord(value);
        })
        .catch(() => {
          if (current) setRecord(null);
        });
    return () => {
      current = false;
    };
  }, [id, version]);
  return record?.id === id ? record : null;
}

export function EntityTitle({ entity }: { entity: Entity }) {
  const { t } = useTranslation();
  if (entity.title) return <>{entity.title}</>;
  if (entity.kind === "event" && entity.data.eventType)
    return <>{t(entity.data.eventType)}</>;
  if (entity.kind === "media" && entity.data.fileName)
    return <>{entity.data.fileName}</>;
  if (entity.kind === "note" && entity.data.text)
    return <>{entity.data.text.split("\n")[0]}</>;
  if (entity.kind === "citation" && entity.data.page)
    return <>{entity.data.page}</>;
  return <>{t("unnamed")}</>;
}

export function Modal({
  title,
  children,
  onClose,
  wide = false,
  sheet = false,
}: {
  title: string;
  children: ReactNode;
  onClose: () => void;
  wide?: boolean;
  sheet?: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const { t } = useTranslation();
  useEffect(() => {
    const element = ref.current;
    element?.showModal();
    return () => element?.close();
  }, []);
  return (
    <dialog
      ref={ref}
      aria-label={title}
      className={
        sheet ? "modal modal-sheet" : wide ? "modal modal-wide" : "modal"
      }
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <div className="modal-head">
        <h2>{title}</h2>
        <button
          type="button"
          className="icon-btn"
          onClick={onClose}
          aria-label={t("close")}
        >
          <X size={18} />
        </button>
      </div>
      {children}
    </dialog>
  );
}

export function Field({
  label,
  children,
}: {
  label: string;
  children: ReactNode;
}) {
  return (
    <label className="field">
      <span>{label}</span>
      {children}
    </label>
  );
}

export function RecordLink({
  kinds,
  value,
  onChange,
  exclude = "",
}: {
  kinds: Kind[];
  value: string;
  onChange: (id: string) => void;
  exclude?: string;
}) {
  const { t } = useTranslation();
  const linked = useEntity(value);
  const [open, setOpen] = useState(false);
  return (
    <div className="record-link">
      <button
        type="button"
        className="btn picker-btn"
        onClick={() => setOpen(true)}
      >
        <span>
          {linked ? <EntityTitle entity={linked} /> : t("selectLink")}
        </span>
        <ChevronDown size={16} />
      </button>
      {value && (
        <button
          type="button"
          className="icon-btn"
          aria-label={t("remove")}
          onClick={() => onChange("")}
        >
          <X size={16} />
        </button>
      )}
      {open && (
        <LinkPicker
          kinds={kinds}
          exclude={exclude}
          onClose={() => setOpen(false)}
          onPick={(id) => {
            onChange(id);
            setOpen(false);
          }}
        />
      )}
    </div>
  );
}

export function LinkPicker({
  kinds,
  exclude,
  onPick,
  onClose,
}: {
  kinds: Kind[];
  exclude: string;
  onPick: (id: string) => void;
  onClose: () => void;
}) {
  const { t } = useTranslation();
  const [kind, setKind] = useState(kinds[0]);
  const [search, setSearch] = useState("");
  const [rows, setRows] = useState<Entity[]>([]);
  const [total, setTotal] = useState(0);
  const [offset, setOffset] = useState(0);
  const [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    const timeout = window.setTimeout(() => {
      void api
        .list(kind, { search, offset, limit: 30 })
        .then((result) => {
          if (current) {
            setRows(result.rows);
            setTotal(result.total);
            setError("");
          }
        })
        .catch((failure: unknown) => {
          if (current) setError(String(failure));
        });
    }, 100);
    return () => {
      current = false;
      window.clearTimeout(timeout);
    };
  }, [kind, search, offset]);
  return (
    <Modal title={t("selectLink")} onClose={onClose}>
      <div className="modal-body stack">
        {kinds.length > 1 && (
          <Field label={t("filter")}>
            <select
              value={kind}
              onChange={(event) => {
                setKind(event.target.value as Kind);
                setOffset(0);
              }}
            >
              {kinds.map((item) => (
                <option value={item} key={item}>
                  {t(item)}
                </option>
              ))}
            </select>
          </Field>
        )}
        <label className="search-field">
          <Search size={16} />
          <input
            aria-label={t("search", { section: t(kind) })}
            placeholder={t("search", { section: t(kind) })}
            value={search}
            onChange={(event) => {
              setSearch(event.target.value);
              setOffset(0);
            }}
            autoFocus
          />
        </label>
        {error && (
          <p role="alert" className="error">
            {error}
          </p>
        )}
        <div className="picker-results">
          {rows
            .filter((row) => row.id !== exclude)
            .map((row) => (
              <button
                type="button"
                key={row.id}
                className="linked-row"
                onClick={() => onPick(row.id)}
              >
                <EntityTitle entity={row} />
                <ChevronRight size={16} />
              </button>
            ))}
          {rows.length === 0 && <p className="muted">{t("noMatch")}</p>}
        </div>
        {total > 30 && (
          <div className="panel-actions">
            <button
              type="button"
              className="btn"
              disabled={offset === 0}
              onClick={() => setOffset(offset - 30)}
            >
              {t("previous")}
            </button>
            <button
              type="button"
              className="btn"
              disabled={offset + 30 >= total}
              onClick={() => setOffset(offset + 30)}
            >
              {t("next")}
            </button>
          </div>
        )}
      </div>
    </Modal>
  );
}
