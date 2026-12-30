import {
  ArrowDownUp,
  ChevronLeft,
  ChevronRight,
  ListFilter,
  Plus,
  Search,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { api } from "./api";
import { PAGE_SIZE } from "./config";
import { sectionLabels } from "./i18n";
import { initials, type Entity, type Kind } from "./model";
import { EntityTitle, icons } from "./ui";

export function Records({
  kind,
  revision,
  selected,
  onSelect,
  onOpen,
  onCreate,
}: {
  kind: Kind;
  revision: number;
  selected: string;
  onSelect: (entity: Entity) => void;
  onOpen?: (entity: Entity) => void;
  onCreate: () => void;
}) {
  const { t } = useTranslation();
  const [search, setSearch] = useState("");
  const [sort, setSort] = useState("asc");
  const [filter, setFilter] = useState("all");
  const [offset, setOffset] = useState(0);
  const [result, setResult] = useState({ total: 0, rows: [] as Entity[] });
  const [ready, setReady] = useState(false);
  const [error, setError] = useState("");
  const searchRef = useRef<HTMLInputElement>(null);
  const section = t(sectionLabels[kind]);
  const Icon = icons[kind];

  useEffect(() => {
    let current = true;
    const timeout = window.setTimeout(
      () => {
        void api
          .list(kind, { search, sort, filter, offset, limit: PAGE_SIZE })
          .then((data) => {
            if (!current) return;
            const last =
              Math.max(0, Math.ceil(data.total / PAGE_SIZE) - 1) * PAGE_SIZE;
            if (offset > last) setOffset(last);
            setError("");
            setReady(true);
            setResult(data);
          })
          .catch((failure: unknown) => {
            if (current) {
              setReady(true);
              setError(String(failure));
            }
          });
      },
      search ? 120 : 0,
    );
    return () => {
      current = false;
      window.clearTimeout(timeout);
    };
  }, [kind, search, sort, filter, offset, revision]);

  useEffect(() => {
    function focus(event: KeyboardEvent) {
      if (
        (event.metaKey || event.ctrlKey) &&
        event.key.toLowerCase() === "f" &&
        !document.querySelector("dialog[open]")
      ) {
        event.preventDefault();
        searchRef.current?.focus();
      }
    }
    window.addEventListener("keydown", focus);
    return () => window.removeEventListener("keydown", focus);
  }, []);

  return (
    <section className="workspace-body" aria-label={section}>
      <div className="section-header">
        <div>
          <p className="eyebrow">{t("records")}</p>
          <h1>{section}</h1>
          {ready && (
            <p className="muted">{t("recordCount", { count: result.total })}</p>
          )}
        </div>
        <div className="panel-actions">
          <button type="button" className="btn btn-primary" onClick={onCreate}>
            <Plus size={18} />
            {kind === "media"
              ? t("attach")
              : `${t("create")} ${t(kind).toLocaleLowerCase()}`}
          </button>
        </div>
      </div>
      <div className="list-panel">
        <div className="list-controls">
          <label className="search-field">
            <Search size={17} />
            <input
              ref={searchRef}
              value={search}
              aria-label={t("search", { section })}
              placeholder={t("search", { section })}
              onChange={(event) => {
                setSearch(event.target.value);
                setOffset(0);
              }}
            />
            {search && (
              <button
                type="button"
                className="icon-btn"
                aria-label={t("remove")}
                onClick={() => {
                  setSearch("");
                  setOffset(0);
                  searchRef.current?.focus();
                }}
              >
                <X size={15} />
              </button>
            )}
          </label>
          <label className="select-control">
            <ArrowDownUp size={15} />
            <select
              aria-label={t("sort")}
              value={sort}
              onChange={(event) => {
                setSort(event.target.value);
                setOffset(0);
              }}
            >
              <option value="asc">{t("ascending")}</option>
              <option value="desc">{t("descending")}</option>
              {kind === "event" && <option value="date">{t("byDate")}</option>}
            </select>
          </label>
          <label className="select-control">
            <ListFilter size={16} />
            <select
              aria-label={t("filter")}
              value={filter}
              onChange={(event) => {
                setFilter(event.target.value);
                setOffset(0);
              }}
            >
              <option value="all">{t("all")}</option>
              {kind === "person" ? (
                <>
                  <option value="living">{t("living")}</option>
                  <option value="other">{t("other")}</option>
                </>
              ) : (
                <>
                  <option value="linked">{t("linked")}</option>
                  <option value="unlinked">{t("unlinked")}</option>
                </>
              )}
            </select>
          </label>
        </div>
        {error && (
          <p className="error list-message" role="alert">
            {error}
          </p>
        )}
        {!ready && (
          <p className="muted list-message" role="status">
            {t("loading")}
          </p>
        )}
        {ready && !error && result.rows.length === 0 && (
          <div className="empty-list">
            <div className="small-emblem">
              <Icon size={22} />
            </div>
            <p>{t(search || filter !== "all" ? "noMatch" : "emptyList")}</p>
          </div>
        )}
        {result.rows.length > 0 && (
          <>
            <div className="table-heading" aria-hidden="true">
              <span>{t(kind === "person" ? "name" : "title")}</span>
              <span>
                {t(kind === "person" || kind === "task" ? "status" : "info")}
              </span>
            </div>
            <ul className="record-list">
              {result.rows.map((entity) => (
                <li key={entity.id}>
                  <button
                    type="button"
                    className="record-row"
                    aria-pressed={selected === entity.id}
                    onClick={() => onSelect(entity)}
                    onDoubleClick={onOpen ? () => onOpen(entity) : undefined}
                  >
                    <div className="row-primary">
                      <div className="row-icon" aria-hidden="true">
                        {entity.kind === "person" ? (
                          initials(entity.title)
                        ) : (
                          <Icon size={17} />
                        )}
                      </div>
                      <span>
                        <EntityTitle entity={entity} />
                      </span>
                    </div>
                    <span className="row-secondary">
                      {summaryText(entity, t)}
                    </span>
                    <ChevronRight className="row-arrow" size={16} />
                  </button>
                </li>
              ))}
            </ul>
            <div className="list-footer">
              <span>
                {t("page", {
                  start: offset + 1,
                  end: offset + result.rows.length,
                  total: result.total,
                })}
              </span>
              <div className="panel-actions">
                <button
                  type="button"
                  className="icon-btn"
                  aria-label={t("previous")}
                  onClick={() => setOffset(offset - PAGE_SIZE)}
                  disabled={offset === 0}
                >
                  <ChevronLeft size={17} />
                </button>
                <button
                  type="button"
                  className="icon-btn"
                  aria-label={t("next")}
                  onClick={() => setOffset(offset + PAGE_SIZE)}
                  disabled={offset + PAGE_SIZE >= result.total}
                >
                  <ChevronRight size={17} />
                </button>
              </div>
            </div>
          </>
        )}
      </div>
    </section>
  );
}

function summaryText(entity: Entity, t: (key: string) => string): string {
  const data = entity.data;
  if (entity.kind === "person") return t(data.living ? "living" : "other");
  if (entity.kind === "task") return t(data.done ? "complete" : "pending");
  if (entity.kind === "family")
    return String(data.members.length) + " " + t("members").toLocaleLowerCase();
  return data.date || data.author || data.fileName || data.page || "—";
}
