import {
  BookOpen,
  Library,
  Check,
  ChevronDown,
  Download,
  Ellipsis,
  FolderOpen,
  Info,
  MapPin,
  GitFork,
  HardDrive,
  PanelRight,
  X,
  Plus,
  Redo2,
  Settings2,
  Undo2,
  Upload,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, choosePath } from "./api";
import appIcon from "./assets/stemma.svg";
import { BirthMap } from "./birth-map";
import { PersonProfile } from "./person-profile";
import { APP_NAME, APP_VERSION, TREE_EXTENSION } from "./config";
import { Editor } from "./editor";
import { FamilyChart } from "./family-chart";
import { sectionLabels } from "./i18n";
import { Inspector } from "./inspector";
import { SampleInspector } from "./sample-inspector";
import {
  newEntity,
  type Entity,
  type FamilyGraph,
  type ImportReport,
  type Kind,
  type Summary,
  type Version,
} from "./model";
import { Field, icons, Modal, sessionIcons } from "./ui";
import { Reader } from "./reader";
import { Records } from "./workspace";

type Section = "tree" | "map" | "wiki" | "book" | Kind;
const sidebar: Section[] = [
  "tree",
  "person",
  "family",
  "wiki",
  "book",
  "place",
  "map",
  "source",
  "media",
  "task",
];
const moreSections: Kind[] = ["event", "citation", "repository", "note"];
const themes = ["system", "light", "dark", "contrast"] as const;
type Theme = (typeof themes)[number];

export function App() {
  const { t, i18n } = useTranslation();
  const [summary, setSummary] = useState<Summary | null>(null);
  const [section, setSection] = useState<Section>("tree");
  const [selected, setSelected] = useState<Entity | null>(null);
  const [revision, setRevision] = useState(0);
  const [treeFocus, setTreeFocus] = useState("");
  const [sampleFocus, setSampleFocus] = useState("");
  const [sampleGraph, setSampleGraph] = useState<FamilyGraph | null>(null);
  const [inspectorVisible, setInspectorVisible] = useState(true);
  const [editor, setEditor] = useState<Entity | null>(null);
  const [deleting, setDeleting] = useState<Entity | null>(null);
  const [report, setReport] = useState<ImportReport | null>(null);
  const [exportOpen, setExportOpen] = useState(false);
  const [version, setVersion] = useState<Version>("7.0");
  const [exported, setExported] = useState<string[] | null>(null);
  const [settings, setSettings] = useState(false);
  const [about, setAbout] = useState(false);
  const [profileOpen, setProfileOpen] = useState(false);
  const [mapBirth, setMapBirth] = useState<Entity | null>(null);
  const [theme, setTheme] = useState<Theme>(() => {
    const saved = localStorage.getItem("theme") as Theme | null;
    return saved && themes.includes(saved) ? saved : "system";
  });
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const running = useRef(false);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    localStorage.setItem("theme", theme);
  }, [theme]);
  useEffect(() => {
    document.documentElement.lang = i18n.resolvedLanguage ?? "en";
    document.title = summary ? `${summary.name} · ${APP_NAME}` : APP_NAME;
    if (api.available())
      void getCurrentWindow()
        .setTitle(document.title)
        .catch(() => undefined);
  }, [summary, i18n.resolvedLanguage]);

  useEffect(() => {
    if (!api.available()) return;
    let active = true;
    const subscription = listen("show-about", () => {
      if (active) setAbout(true);
    }).catch(() => undefined);
    return () => {
      active = false;
      void subscription.then((unsubscribe) => unsubscribe?.());
    };
  }, []);

  function navigate(next: Section) {
    setSection(next);
    if ((next !== "wiki" && next !== "book") || selected?.kind !== "person")
      setSelected(null);
    setMapBirth(null);
    setProfileOpen(false);
  }
  function follow(entity: Entity) {
    setSection(entity.kind);
    setSelected(entity);
    setProfileOpen(false);
  }
  function openProfile(person: Entity) {
    follow(person);
    setProfileOpen(true);
  }
  function showInTree(person: Entity) {
    setTreeFocus(person.id);
    setSection("tree");
    setSelected(person);
    setProfileOpen(false);
  }
  const action = useCallback(
    async (work: () => Promise<void>) => {
      if (running.current) return;
      if (!api.available()) {
        setError(t("nativeRequired"));
        return;
      }
      running.current = true;
      setBusy(true);
      setError("");
      try {
        await work();
      } catch (failure) {
        setError(String(failure));
      } finally {
        running.current = false;
        setBusy(false);
      }
    },
    [t],
  );

  async function treeFile(mode: "create" | "open", sample = false) {
    await action(async () => {
      const title = t(
        sample ? "sample" : mode === "create" ? "newTree" : "openTree",
      );
      const path = await choosePath(
        mode,
        title,
        mode === "create"
          ? `${sample ? "Valdieri" : title}.${TREE_EXTENSION}`
          : undefined,
      );
      if (!path) return;
      const next = await api[mode](path);
      setSummary(next);
      setTreeFocus("");
      navigate("tree");
      setRevision((value) => value + 1);
      if (sample) {
        setReport(await api.importSample());
        setSummary(await api.summary());
        setRevision((value) => value + 1);
      }
    });
  }

  async function refresh() {
    setSummary(await api.summary());
    setRevision((value) => value + 1);
  }

  function history(redo: boolean) {
    return action(async () => {
      setSummary(await api.history(redo));
      setRevision((value) => value + 1);
      if (selected) setSelected(await api.get(selected.id));
    });
  }

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (
        event.defaultPrevented ||
        (!event.metaKey && !event.ctrlKey) ||
        document.querySelector("dialog[open]")
      )
        return;
      if (
        event.target instanceof HTMLElement &&
        (event.target.matches("input, textarea, select") ||
          event.target.isContentEditable)
      )
        return;
      const key = event.key.toLowerCase();
      if (key === "z" || key === "y") {
        const redo = event.shiftKey || key === "y";
        if (redo ? summary?.canRedo : summary?.canUndo) {
          event.preventDefault();
          void history(redo);
        }
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  function attach(id = "") {
    return action(async () => {
      const path = await choosePath("attach", t("attach"));
      if (!path) return;
      const entity = await api.attach(path, id);
      await refresh();
      if (!id) follow(entity);
    });
  }
  async function convertFile() {
    await action(async () => {
      const source = await choosePath("import", t("import"));
      if (!source) return;
      const name = source
        .split(/[\\/]/)
        .pop()
        ?.replace(/\.ged(com)?$/i, "");
      const path = await choosePath(
        "create",
        t("newTree"),
        (name || APP_NAME) + "." + TREE_EXTENSION,
      );
      if (!path) return;
      const converted = await api.convert(source, path);
      setSummary(converted.summary);
      setReport(converted.report);
      setTreeFocus("");
      navigate("tree");
      setRevision((value) => value + 1);
    });
  }
  async function importFile() {
    await action(async () => {
      const path = await choosePath("import", t("import"));
      if (!path) return;
      setReport(await api.import(path));
      await refresh();
    });
  }
  async function exportFile() {
    setExportOpen(false);
    await action(async () => {
      const path = await choosePath(
        "export",
        t("export"),
        `${summary?.name ?? APP_NAME}.ged`,
      );
      if (path) setExported(await api.export(path, version));
    });
  }
  async function saveRecord(entity: Entity) {
    running.current = true;
    try {
      const saved = await api.save(entity);
      setEditor(null);
      if (!saved.data.ownerId || selected?.id === saved.id) {
        if (section === "tree") {
          setSelected(saved);
          if (saved.kind === "person") setTreeFocus(saved.id);
        } else if (
          profileOpen &&
          saved.kind === "person" &&
          saved.id === selected?.id
        ) {
          setSelected(saved);
        } else if (
          section !== "map" &&
          (!profileOpen || saved.id === selected?.id)
        ) {
          follow(saved);
        }
      }
      await refresh();
    } finally {
      running.current = false;
    }
  }
  async function confirmDelete() {
    if (!deleting) return;
    const entity = deleting;
    setDeleting(null);
    await action(async () => {
      await api.delete(entity.id);
      if (selected?.id === entity.id) setSelected(null);
      await refresh();
    });
  }
  function addRelated(kind: Kind, entity: Entity) {
    const draft = newEntity(kind, kind === "family" ? "" : entity.id);
    if (kind === "family")
      draft.data.members = [
        { personId: entity.id, role: "partner", relationship: "unknown" },
      ];
    setEditor(draft);
  }

  const preview = !summary && api.available();
  const treeView = section === "tree" && Boolean(summary || preview);
  const profile =
    profileOpen && section === "person" && selected?.kind === "person"
      ? selected
      : null;
  const reading = section === "wiki" || section === "book";
  const hasInspector =
    !reading &&
    inspectorVisible &&
    section !== "map" &&
    !profile &&
    Boolean(summary || preview);
  const nativeMac =
    api.available() && navigator.userAgent.includes("Macintosh");

  const nav = (target: Section) => {
    const Icon =
      target === "tree"
        ? sessionIcons.tree
        : target === "map"
          ? MapPin
          : target === "wiki"
            ? BookOpen
            : target === "book"
              ? Library
              : icons[target];
    return (
      <button
        type="button"
        key={target}
        className="nav-item"
        disabled={
          (!summary && !(preview && (target === "tree" || target === "map"))) ||
          busy
        }
        aria-current={
          section === target && (summary || preview) ? "page" : undefined
        }
        onClick={() => navigate(target)}
      >
        <Icon size={16} aria-hidden="true" />
        <span>
          {t(
            target === "tree" ||
              target === "map" ||
              target === "wiki" ||
              target === "book"
              ? target
              : sectionLabels[target],
          )}
        </span>
        {summary &&
          target !== "tree" &&
          target !== "map" &&
          target !== "wiki" &&
          target !== "book" &&
          (summary.counts[target] ?? 0) > 0 && (
            <span className="nav-count" aria-hidden="true">
              {summary.counts[target]}
            </span>
          )}
      </button>
    );
  };
  return (
    <div className="app-shell" data-native-mac={nativeMac || undefined}>
      <header className="titlebar" data-tauri-drag-region>
        <div className="brand" data-tauri-drag-region>
          <img className="brand-icon" src={appIcon} alt="" />
          <span>{APP_NAME}</span>
        </div>
        <div
          className="titlebar-file"
          data-tauri-drag-region
          title={summary?.name}
        >
          <GitFork size={15} aria-hidden="true" />
          <span>
            {summary?.name ??
              (preview ? t("sampleTreeName") : t("emptyWorkspace"))}
          </span>
        </div>
        <div className="titlebar-actions">
          <button
            type="button"
            className="icon-btn"
            aria-label={t("undo")}
            title={t("undo")}
            disabled={!summary?.canUndo || busy}
            onClick={() => void history(false)}
          >
            <Undo2 size={18} />
          </button>
          <button
            type="button"
            className="icon-btn"
            aria-label={t("redo")}
            title={t("redo")}
            disabled={!summary?.canRedo || busy}
            onClick={() => void history(true)}
          >
            <Redo2 size={18} />
          </button>
          <button
            type="button"
            className="icon-btn inspector-toggle"
            aria-label={t("details")}
            title={t("details")}
            aria-pressed={inspectorVisible}
            disabled={
              (!summary && !preview) ||
              reading ||
              section === "map" ||
              Boolean(profile)
            }
            onClick={() => setInspectorVisible((value) => !value)}
          >
            <PanelRight size={17} />
          </button>
          <button
            type="button"
            className="icon-btn"
            aria-label={t("about")}
            title={t("about")}
            onClick={() => setAbout(true)}
          >
            <Info size={17} />
          </button>
          <button
            type="button"
            className="icon-btn"
            aria-label={t("settings")}
            title={t("settings")}
            onClick={() => setSettings(true)}
          >
            <Settings2 size={18} />
          </button>
        </div>
      </header>
      <div className={hasInspector ? "app-layout has-inspector" : "app-layout"}>
        <aside className="sidebar">
          <div className="file-actions">
            <button
              type="button"
              className="btn"
              onClick={() => void treeFile("create")}
              disabled={busy}
            >
              <Plus size={17} />
              {t("newTree")}
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => void treeFile("open")}
              disabled={busy}
            >
              <FolderOpen size={17} />
              {t("openTree")}
            </button>
            {!summary && (
              <button
                type="button"
                className="btn"
                disabled={busy}
                onClick={() => void convertFile()}
              >
                <Upload size={17} />
                {t("import")}
              </button>
            )}
          </div>
          <nav className="sidebar-nav" aria-label={t("workspace")}>
            <div className="nav-label">{t("records")}</div>
            {sidebar.map(nav)}
            <details
              className="nav-more"
              open={
                section !== "tree" &&
                section !== "map" &&
                !reading &&
                moreSections.includes(section)
                  ? true
                  : undefined
              }
            >
              <summary>
                <Ellipsis size={18} />
                <span>{t("tools")}</span>
                <ChevronDown size={14} />
              </summary>
              {moreSections.map(nav)}
            </details>
          </nav>
          <footer className="sidebar-footer">
            {summary && !busy ? <Check size={15} /> : <HardDrive size={15} />}
            <span role={summary ? "status" : undefined}>
              {summary ? t(busy ? "loading" : "saved") : t("local")}
            </span>
          </footer>
        </aside>

        <main
          className={
            treeView || reading ? "workspace tree-workspace" : "workspace"
          }
          id="workspace"
        >
          {summary && (
            <div className="toolbar">
              <div className="toolbar-actions" role="group" aria-label="GEDCOM">
                <button
                  type="button"
                  className="btn btn-compact"
                  disabled={busy}
                  onClick={() => void importFile()}
                >
                  <Upload size={15} />
                  {t("import")}
                </button>
                <button
                  type="button"
                  className="btn btn-compact"
                  disabled={busy}
                  onClick={() => setExportOpen(true)}
                >
                  <Download size={15} />
                  {t("export")}
                </button>
                <button
                  type="button"
                  className="icon-btn"
                  title={t("closeTree")}
                  aria-label={t("closeTree")}
                  disabled={busy}
                  onClick={() =>
                    void action(async () => {
                      await api.close();
                      setSummary(null);
                      navigate("tree");
                    })
                  }
                >
                  <X size={17} />
                </button>
              </div>
            </div>
          )}
          {error && (
            <div className="workspace-error error" role="alert">
              <strong>{t("callError")}</strong> · {error}
            </div>
          )}
          {summary?.backupWarning && (
            <div className="workspace-error error" role="status">
              {t("backupError")} · {summary.backupWarning}
            </div>
          )}
          {preview && section === "tree" && (
            <FamilyChart
              key="sample"
              name={t("sampleTreeName")}
              revision={0}
              focus={sampleFocus}
              sample
              onFocus={setSampleFocus}
              onGraphChange={setSampleGraph}
              onSaveSample={() => void treeFile("create", true)}
            />
          )}
          {!summary && !preview && (
            <div className="welcome">
              <div className="welcome-card">
                <div className="welcome-copy">
                  <div className="welcome-mark">
                    <GitFork size={26} />
                  </div>
                  <h1>{t("welcome")}</h1>
                  <p>{t("welcomeBody")}</p>
                  <div className="welcome-actions">
                    <button
                      type="button"
                      className="btn btn-primary"
                      onClick={() => void treeFile("create")}
                      disabled={busy}
                    >
                      <Plus size={17} />
                      {t("newTree")}
                    </button>
                    <button
                      type="button"
                      className="btn"
                      onClick={() => void treeFile("open")}
                      disabled={busy}
                    >
                      <FolderOpen size={17} />
                      {t("openTree")}
                    </button>
                  </div>
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => void treeFile("create", true)}
                    disabled={busy}
                  >
                    {t("sample")}
                  </button>
                </div>
                <div className="tree-illustration" aria-hidden="true">
                  <div className="tree-top">
                    <i />
                    <i />
                  </div>
                  <div className="tree-middle">
                    <i />
                  </div>
                  <div className="tree-bottom">
                    <i />
                    <i />
                  </div>
                </div>
              </div>
            </div>
          )}
          {summary && section === "tree" && (
            <FamilyChart
              key={summary.path}
              name={summary.name}
              revision={revision}
              focus={treeFocus}
              onFocus={(id) => {
                setTreeFocus(id);
                setSelected((person) => (person?.id === id ? person : null));
              }}
              onSelect={setSelected}
              onNewPerson={() => setEditor(newEntity("person"))}
              onNewFamily={(person) => addRelated("family", person)}
            />
          )}
          {(summary || preview) && section === "map" && (
            <BirthMap
              key={summary?.path ?? "sample"}
              sample={!summary}
              revision={revision}
              birth={mapBirth}
              onEditPlace={(id) =>
                void action(async () => {
                  const place = await api.get(id);
                  if (place) setEditor(place);
                })
              }
            />
          )}
          {summary && profile && (
            <PersonProfile
              key={profile.id}
              person={profile}
              revision={revision}
              onBack={() => setProfileOpen(false)}
              onEdit={setEditor}
              onTree={() => showInTree(profile)}
              onMap={(event) => {
                setMapBirth(event);
                setSection("map");
              }}
              onOpen={follow}
              onRelative={openProfile}
              onCreate={addRelated}
              onAttach={() => void attach(profile.id)}
            />
          )}
          {summary && reading && (
            <Reader
              key={summary.path + ":" + section}
              book={section === "book"}
              name={summary.name}
              revision={revision}
              initialId={selected?.kind === "person" ? selected.id : treeFocus}
              onTree={showInTree}
              onProfile={openProfile}
              onOpen={(id) =>
                void action(async () => {
                  const row = await api.get(id);
                  if (row) follow(row);
                })
              }
              onSelect={setSelected}
              onSaved={refresh}
            />
          )}
          {summary &&
            !reading &&
            section !== "tree" &&
            section !== "map" &&
            !profile && (
              <Records
                key={`${summary.path}:${section}`}
                kind={section}
                revision={revision}
                selected={selected?.id ?? ""}
                onSelect={setSelected}
                onOpen={section === "person" ? openProfile : undefined}
                onCreate={() =>
                  section === "media"
                    ? void attach()
                    : setEditor(newEntity(section))
                }
              />
            )}
        </main>
        {hasInspector && preview && (
          <SampleInspector graph={sampleGraph} onFocus={setSampleFocus} />
        )}
        {hasInspector && summary && (
          <Inspector
            key={selected?.id ?? "none"}
            entity={selected}
            revision={revision}
            actions={{
              edit: setEditor,

              showInTree: section !== "tree" ? showInTree : undefined,
              openProfile,
              showBirthMap: (event) => {
                setMapBirth(event);
                setSection("map");
              },
              create: addRelated,
              follow,
              remove: setDeleting,
              attach: (id) => void attach(id),
              download: (entity) =>
                void action(async () => {
                  const path = await choosePath(
                    "saveAttachment",
                    t("saveAttachment"),
                    entity.data.fileName,
                  );
                  if (path) await api.saveAttachment(entity.id, path);
                }),
            }}
          />
        )}
      </div>

      {about && (
        <Modal title={t("about")} onClose={() => setAbout(false)}>
          <div className="about-brand">
            <img src={appIcon} alt="" />
            <strong>{APP_NAME}</strong>
            <p>{t("aboutTagline")}</p>
          </div>
          <div className="about-meta">
            <p>{t("aboutOpenSource")}</p>
            <p>Yorivel Software</p>
            <p>
              {t("aboutVersion", { version: APP_VERSION })}
              <small>AGPL-3.0</small>
            </p>
          </div>
          <div className="modal-footer">
            <button
              type="button"
              className="btn"
              onClick={() => setAbout(false)}
            >
              {t("close")}
            </button>
          </div>
        </Modal>
      )}

      {editor && (
        <Editor
          entity={editor}
          sheet={section === "tree"}
          onClose={() => setEditor(null)}
          onSave={saveRecord}
        />
      )}
      {deleting && (
        <Modal title={t("confirmDelete")} onClose={() => setDeleting(null)}>
          <div className="modal-body">
            <p>{t("confirmDeleteBody")}</p>
          </div>
          <div className="modal-footer">
            <button
              type="button"
              className="btn"
              onClick={() => setDeleting(null)}
              autoFocus
            >
              {t("cancel")}
            </button>
            <button
              type="button"
              className="btn btn-danger"
              onClick={() => void confirmDelete()}
            >
              {t("delete")}
            </button>
          </div>
        </Modal>
      )}
      {report && (
        <Modal title={t("imported")} onClose={() => setReport(null)}>
          <div className="modal-body stack">
            <p>
              GEDCOM {report.version} · {t("importCounts", { ...report })}
            </p>
            {report.warnings.length > 0 ? (
              <ul className="warnings">
                {report.warnings.map((warning, index) => (
                  <li key={index}>{warning}</li>
                ))}
              </ul>
            ) : (
              <p>{t("noWarnings")}</p>
            )}
          </div>
          <div className="modal-footer">
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => setReport(null)}
            >
              {t("done")}
            </button>
          </div>
        </Modal>
      )}
      {exportOpen && (
        <Modal title={t("export")} onClose={() => setExportOpen(false)}>
          <div className="modal-body">
            <Field label={t("fileVersion")}>
              <select
                value={version}
                onChange={(event) => setVersion(event.target.value as Version)}
              >
                <option value="7.0">7.0</option>
                <option value="5.5.1">5.5.1</option>
              </select>
            </Field>
          </div>
          <div className="modal-footer">
            <button
              type="button"
              className="btn"
              onClick={() => setExportOpen(false)}
            >
              {t("cancel")}
            </button>
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => void exportFile()}
            >
              {t("export")}
            </button>
          </div>
        </Modal>
      )}
      {exported && (
        <Modal title={t("exported")} onClose={() => setExported(null)}>
          {!!exported.length && (
            <div className="modal-body">
              <ul className="warnings">
                {exported.map((warning) => (
                  <li key={warning}>{warning}</li>
                ))}
              </ul>
            </div>
          )}
          <div className="modal-footer">
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => setExported(null)}
            >
              {t("done")}
            </button>
          </div>
        </Modal>
      )}
      {settings && (
        <Modal title={t("settings")} onClose={() => setSettings(false)}>
          <div className="modal-body stack">
            <Field label={t("theme")}>
              <select
                value={theme}
                onChange={(event) => setTheme(event.target.value as Theme)}
              >
                {themes.map((value) => (
                  <option key={value} value={value}>
                    {t(value)}
                  </option>
                ))}
              </select>
            </Field>
            <Field label={t("language")}>
              <select
                value={i18n.resolvedLanguage}
                onChange={(event) => {
                  localStorage.setItem("locale", event.target.value);
                  void i18n.changeLanguage(event.target.value);
                }}
              >
                <option value="en">{t("english")}</option>
                <option value="it">{t("italian")}</option>
              </select>
            </Field>
          </div>
          <div className="modal-footer">
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => setSettings(false)}
            >
              {t("done")}
            </button>
          </div>
        </Modal>
      )}
    </div>
  );
}
