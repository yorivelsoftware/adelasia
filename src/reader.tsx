import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  ArrowLeft,
  ArrowRight,
  BookOpen,
  Pencil,
  Bold,
  Italic,
  Heading2,
  Link2,
  Download,
  List,
  GitFork,
} from "lucide-react";
import { api, choosePath } from "./api";
import type { Article, Entity, Entry } from "./model";
import { Field, Modal } from "./ui";
import crest from "./assets/stemma.svg";
import "./reader.css";

type Props = {
  book: boolean;
  name: string;
  revision: number;
  initialId: string;
  onSelect: (person: Entity) => void;
  onTree: (person: Entity) => void;
  onProfile: (person: Entity) => void;
  onOpen: (id: string) => void;
  onSaved: () => Promise<void>;
};

function Narrative({
  body,
  links,
  visit,
}: {
  body: string;
  links: Map<string, string>;
  visit?: (id: string) => void;
}) {
  // Only render supported inline markup. GEDCOM imports may contain arbitrary text.
  return (
    <>
      {body.split(/\r?\n/).map((line, i) => {
        if (line.startsWith("==") && line.endsWith("=="))
          return <h2 key={i}>{line.replace(/^=+|=+$/g, "").trim()}</h2>;
        if (!line.trim()) return null;
        return (
          <p key={i}>
            {line
              .split(/(\[\[.+?\]\]|'''''[^']+?'''''|'''[^']+?'''|''[^']+?'')/g)
              .map((part, k) => {
                if (k % 2 === 0) return part;
                if (part.startsWith("[[")) {
                  const [name, label = name] = part.slice(2, -2).split("|");
                  const id = links.get(name.trim().toLowerCase());
                  return id && visit ? (
                    <button
                      key={k}
                      className="wiki-link"
                      onClick={() => visit(id)}
                    >
                      {label}
                    </button>
                  ) : (
                    label
                  );
                }
                if (part.startsWith("'''''"))
                  return (
                    <b key={k}>
                      <i>{part.slice(5, -5)}</i>
                    </b>
                  );
                return part.startsWith("'''") ? (
                  <b key={k}>{part.slice(3, -3)}</b>
                ) : (
                  <i key={k}>{part.slice(2, -2)}</i>
                );
              })}
          </p>
        );
      })}
    </>
  );
}

function EditArticle({
  page,
  close,
  saved,
}: {
  page: Article;
  close: () => void;
  saved: () => Promise<void>;
}) {
  const { t } = useTranslation();
  const { person } = page;
  const [body, setBody] = useState(person.data.wikiBody ?? "");
  const [activity, setActivity] = useState(person.data.wikiActivity ?? "");
  const [nationality, setNationality] = useState(
    person.data.wikiNationality ?? "",
  );
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const input = useRef<HTMLTextAreaElement>(null);
  function wrap(left: string, right = left) {
    const area = input.current!;
    const start = area.selectionStart,
      end = area.selectionEnd;
    area.setRangeText(left + body.slice(start, end) + right, start, end);
    setBody(area.value);
    area.focus();
    area.setSelectionRange(start + left.length, end + left.length);
  }
  async function save() {
    setPending(true);
    try {
      await api.save({
        ...person,
        data: {
          ...person.data,
          wikiBody: body,
          wikiActivity: activity,
          wikiNationality: nationality,
        },
      });
      await saved();
      close();
    } catch (err) {
      setError(String(err));
      setPending(false);
    }
  }
  return (
    <Modal
      title={t("editArticle") + " · " + person.title}
      wide
      onClose={() => {
        if (!pending) close();
      }}
    >
      <div className="modal-body stack">
        <div className="wiki-fields">
          <Field label={t("activity")}>
            <input
              value={activity}
              onChange={(e) => setActivity(e.target.value)}
            />
          </Field>
          <Field label={t("nationality")}>
            <input
              value={nationality}
              onChange={(e) => setNationality(e.target.value)}
            />
          </Field>
        </div>
        <div>{t("wikiHint")}</div>
        <div className="reader-tools">
          <button
            className="icon-btn"
            title={t("bold")}
            aria-label={t("bold")}
            onClick={() => wrap("'''")}
          >
            <Bold size={16} />
          </button>
          <button
            className="icon-btn"
            title={t("italic")}
            aria-label={t("italic")}
            onClick={() => wrap("''")}
          >
            <Italic size={16} />
          </button>
          <button
            className="icon-btn"
            title={t("heading")}
            aria-label={t("heading")}
            onClick={() => wrap("== ", " ==")}
          >
            <Heading2 size={16} />
          </button>
          <button
            className="icon-btn"
            title={t("wikilink")}
            aria-label={t("wikilink")}
            onClick={() => wrap("[[", "]]")}
          >
            <Link2 size={16} />
          </button>
          {page.draft && (
            <button
              className="btn btn-compact"
              onClick={() =>
                setBody((current) => {
                  const existing = new Set(
                    current.split(/\r?\n/).map((line) => line.trim()),
                  );
                  const additions = page.draft
                    .split(/\r?\n/)
                    .filter(
                      (line) => line.trim() && !existing.has(line.trim()),
                    );
                  return [current, ...additions].filter(Boolean).join("\n\n");
                })
              }
            >
              {t("draft")}
            </button>
          )}
        </div>
        <textarea
          rows={9}
          ref={input}
          aria-label={t("body")}
          value={body}
          onChange={(e) => setBody(e.target.value)}
        />
        {body && (
          <div className="wiki-text wiki-preview">
            <small>{t("previewArticle")}</small>
            <Narrative body={body} links={new Map()} />
          </div>
        )}
        {error && <div role="alert">{error}</div>}
      </div>
      <div className="modal-footer">
        <button className="btn" disabled={pending} onClick={close}>
          {t("cancel")}
        </button>
        <button
          className="btn btn-primary"
          disabled={pending}
          onClick={() => void save()}
        >
          {t("save")}
        </button>
      </div>
    </Modal>
  );
}

export function Reader({
  book,
  name,
  revision,
  initialId,
  onSelect,
  onSaved,
  onTree,
  onOpen,
  onProfile,
}: Props) {
  const { t, i18n } = useTranslation();
  const english = i18n.resolvedLanguage === "en";
  const [title, setTitle] = useState(name);
  const [generated, setGenerated] = useState(!book);
  const [indexOpen, setIndexOpen] = useState(book);
  const [entries, setEntries] = useState<Entry[]>();
  const [filter, setFilter] = useState("");
  const [limit, setLimit] = useState(100);
  const [focus, setFocus] = useState(initialId);
  const [article, setArticle] = useState<Article>();
  const [editing, setEditing] = useState(false);
  const [error, setError] = useState("");
  const [exporting, setExporting] = useState(false);
  const [notice, setNotice] = useState("");
  const paper = useRef<HTMLElement>(null);

  useEffect(() => {
    let active = true;
    setError("");
    api
      .bookIndex()
      .then((rows) => {
        if (active) setEntries(rows);
      })
      .catch((e) => {
        if (active) setError(String(e));
      });
    return () => {
      active = false;
    };
  }, [revision]);
  const { byId, links } = useMemo(() => {
    const byId = new Map<string, Entry>(),
      links = new Map<string, string>();
    for (const entry of entries ?? []) {
      byId.set(entry.id, entry);
      const key = entry.name.trim().toLowerCase();
      links.set(key, links.has(key) ? "" : entry.id);
    }
    return { byId, links };
  }, [entries]);
  const id = byId.has(focus) ? focus : entries?.[0]?.id;
  const current = entries?.findIndex((e) => e.id === id) ?? -1;
  const visible = generated && !indexOpen;
  useEffect(() => {
    if (!id || !visible) return;
    let active = true;
    setArticle(undefined);
    setError("");
    api
      .article(id, english)
      .then((result) => {
        if (active) {
          setArticle(result);
          onSelect(result.person);
          paper.current?.scrollTo(0, 0);
        }
      })
      .catch((e) => {
        if (active) setError(String(e));
      });
    return () => {
      active = false;
    };
  }, [entries, id, visible, english, onSelect]);
  function visit(key: string) {
    setFocus(key);
    setIndexOpen(false);
    setNotice("");
  }
  async function download() {
    setNotice("");
    setError("");
    setExporting(true);
    try {
      const path = await choosePath(
        book ? "html" : "txt",
        t(book ? "exportBook" : "exportBio"),
        book ? "Adelasia.html" : "Bio.txt",
      );
      if (!path) return;
      if (book) await api.exportBook(path, title, english);
      else if (id) await api.exportBio(path, id);
      setNotice(t("exportSuccess"));
    } catch (e) {
      setError(String(e));
    } finally {
      setExporting(false);
    }
  }
  if (!entries)
    return (
      <div className="reader-info" role="status">
        {error || t("loading")}
      </div>
    );
  if (!entries.length)
    return <div className="reader-info">{t("emptyList")}</div>;
  if (!generated)
    return (
      <section className="book-start">
        <div className="book-cover">
          <img src={crest} alt="" />
          <h1>{title || t("book")}</h1>
          <span>
            AdelasiaWiki · {entries.length} {t("people").toLowerCase()}
          </span>
        </div>
        <div className="stack">
          <h2>{t("book")}</h2>
          <Field label={t("bookTitle")}>
            <input value={title} onChange={(e) => setTitle(e.target.value)} />
          </Field>
          <p>{t("bookPrivacy")}</p>
          <button
            className="btn btn-primary"
            disabled={!title.trim()}
            onClick={() => setGenerated(true)}
          >
            <BookOpen size={16} />
            {t("generate")}
          </button>
        </div>
      </section>
    );
  const results = entries.filter((e) =>
    e.name.toLowerCase().includes(filter.trim().toLowerCase()),
  );
  const index = (
    <aside className="reader-index">
      <h2>{book ? t("index") : t("wiki")}</h2>
      <input
        type="search"
        aria-label={t("search", { section: t("people") })}
        placeholder={t("search", { section: t("people") })}
        value={filter}
        onChange={(e) => {
          setFilter(e.target.value);
          setLimit(100);
        }}
      />
      <div>
        {results.slice(0, limit).map((entry) => (
          <button
            key={entry.id}
            aria-current={entry.id === id && !indexOpen ? "page" : undefined}
            onClick={() => visit(entry.id)}
          >
            {entry.name}
            <small>{entry.birth}</small>
          </button>
        ))}
        {!results.length && <p>{t("noMatch")}</p>}
        {results.length > limit && (
          <button onClick={() => setLimit(limit + 100)}>{t("next")}…</button>
        )}
      </div>
    </aside>
  );
  const page = article?.person.id === id ? article : undefined;
  return (
    <div className={"reader" + (book ? " volume" : "")}>
      {!book && index}
      <div className="reader-content">
        <div className="reader-tools">
          {book ? (
            <>
              <button className="btn" onClick={() => setIndexOpen(!indexOpen)}>
                <List size={16} />
                {indexOpen ? t("book") : t("index")}
              </button>
              <strong>{title}</strong>
              {!indexOpen && (
                <>
                  <button
                    className="icon-btn"
                    aria-label={t("previous")}
                    disabled={current <= 0}
                    onClick={() => visit(entries[current - 1].id)}
                  >
                    <ArrowLeft size={17} />
                  </button>
                  <span>
                    {current + 1} / {entries.length}
                  </span>
                  <button
                    className="icon-btn"
                    aria-label={t("next")}
                    disabled={current + 1 >= entries.length}
                    onClick={() => visit(entries[current + 1].id)}
                  >
                    <ArrowRight size={17} />
                  </button>
                </>
              )}
            </>
          ) : (
            page && (
              <>
                <button
                  className="btn btn-primary"
                  onClick={() => setEditing(true)}
                >
                  <Pencil size={14} />
                  {t("editArticle")}
                </button>
                <button className="btn" onClick={() => onTree(page.person)}>
                  <GitFork size={14} />
                  {t("showInTree")}
                </button>
                <button className="btn" onClick={() => onProfile(page.person)}>
                  {t("openProfile")}
                </button>
              </>
            )
          )}
          <button
            className="btn"
            disabled={exporting}
            onClick={() => void download()}
          >
            <Download size={14} />
            {t(book ? "exportBook" : "exportBio")}
          </button>
        </div>
        {error && (
          <div className="error" role="alert">
            {error}
          </div>
        )}
        {notice && <div role="status">{notice}</div>}
        {indexOpen ? (
          index
        ) : (
          <section className="reader-paper" ref={paper}>
            {page ? (
              <article key={id} className="wiki-text">
                <small>{book ? title : "AdelasiaWiki"}</small>
                <h1>{page.person.title}</h1>
                {page.portrait && (
                  <img
                    className="wiki-portrait"
                    src={page.portrait}
                    alt={page.person.title}
                  />
                )}
                <p>
                  <b>{page.person.title}</b>
                  {page.lead}
                </p>
                <Narrative
                  body={page.body ?? page.person.data.wikiBody ?? ""}
                  links={links}
                  visit={visit}
                />
                {(["parents", "partners", "children"] as const).some(
                  (role) => page[role].length > 0,
                ) && (
                  <>
                    <h2>{t("relatives")}</h2>
                    {(["parents", "partners", "children"] as const).map(
                      (role) =>
                        page[role].length > 0 && (
                          <div className="wiki-kin" key={role}>
                            <b>{t(role)}</b>
                            {page[role].map(
                              (other) =>
                                byId.has(other) && (
                                  <button
                                    key={other}
                                    className="wiki-link"
                                    onClick={() => visit(other)}
                                  >
                                    {byId.get(other)?.name}
                                  </button>
                                ),
                            )}
                          </div>
                        ),
                    )}
                  </>
                )}
                {page.events.length > 0 && (
                  <>
                    <h2>{t("events")}</h2>
                    <ul>
                      {page.events.map((event, i) => (
                        <li key={i}>{event}</li>
                      ))}
                    </ul>
                  </>
                )}
                {page.documents.length > 0 && (
                  <>
                    <h2>{t("docs")}</h2>
                    <ol>
                      {page.documents.map((doc) => (
                        <li key={doc.id}>
                          <button
                            className="wiki-link"
                            onClick={() => onOpen(doc.id)}
                          >
                            {doc.label}
                          </button>
                        </li>
                      ))}
                    </ol>
                  </>
                )}
                {editing && (
                  <EditArticle
                    page={page}
                    close={() => setEditing(false)}
                    saved={onSaved}
                  />
                )}
              </article>
            ) : (
              !error && t("loading")
            )}
          </section>
        )}
      </div>
    </div>
  );
}
