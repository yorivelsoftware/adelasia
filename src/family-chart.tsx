import {
  Crosshair,
  GitFork,
  Maximize,
  Minus,
  Plus,
  Search,
  UsersRound,
} from "lucide-react";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type FocusEvent,
  type KeyboardEvent,
  type PointerEvent,
} from "react";
import { useTranslation } from "react-i18next";
import { api } from "./api";
import {
  CARD_HEIGHT,
  CARD_WIDTH,
  layoutFamily,
  type Point,
} from "./family-layout";
import type { Entity, FamilyGraph } from "./model";
import { PersonAvatar } from "./person-avatar";
import { EntityTitle, LinkPicker } from "./ui";

type Layout = ReturnType<typeof layoutFamily>;
interface Camera extends Point {
  scale: number;
}
const MIN_ZOOM = 0.0001;
const START: Camera = { x: 0, y: 0, scale: 1 };

interface ChartProps {
  name: string;
  revision: number;
  focus: string;
  sample?: boolean;
  onFocus: (id: string) => void;
  onSelect?: (entity: Entity) => void;
  onGraphChange?: (graph: FamilyGraph | null) => void;
  onNewPerson?: () => void;
  onNewFamily?: (person: Entity) => void;
  onSaveSample?: () => void;
}

export function FamilyChart({
  name,
  revision,
  focus,
  sample = false,
  onFocus,
  onSelect,
  onGraphChange,
  onNewPerson,
  onNewFamily,
  onSaveSample,
}: ChartProps) {
  const { t } = useTranslation();
  const [graph, setGraph] = useState<FamilyGraph | null>(null);
  const [ready, setReady] = useState(false);
  const [error, setError] = useState("");
  const [levels, setLevels] = useState<number | "all">(2);
  const [picker, setPicker] = useState(false);
  const [camera, setCamera] = useState(START);
  const view = useRef<HTMLDivElement>(null);
  const lineCanvas = useRef<HTMLCanvasElement>(null);
  const [theme, setTheme] = useState(0);
  const drag = useRef<{ id: number; start: Point; origin: Point } | null>(null);
  const layout = useMemo(() => graph && layoutFamily(graph), [graph]);
  const root = graph?.people.find((person) => person.id === graph.focusId);

  useEffect(() => {
    let current = true;
    const request = sample
      ? api.sampleGraph(focus)
      : api.familyGraph(focus, levels);
    void request
      .then((data) => {
        if (current) {
          setGraph(data);
          onGraphChange?.(data);
          setError("");
          setReady(true);
        }
      })
      .catch((failure: unknown) => {
        if (current) {
          setError(String(failure));
          setReady(true);
        }
      });
    return () => {
      current = false;
    };
  }, [sample, focus, revision, levels, onGraphChange]);

  const fit = useCallback(() => {
    if (!view.current || !layout) return;
    const { clientWidth, clientHeight } = view.current;
    const scale = Math.min(
      1,
      (clientWidth - 36) / layout.width,
      (clientHeight - 36) / layout.height,
    );
    setCamera({ x: 0, y: 0, scale: Math.max(MIN_ZOOM, scale) });
  }, [layout]);

  useEffect(() => {
    const viewport = view.current;
    if (!viewport || !layout) return;
    fit();
    const observer = new ResizeObserver(fit);
    observer.observe(viewport);
    return () => observer.disconnect();
  }, [fit, layout]);

  useEffect(() => {
    const display = window.matchMedia("(prefers-color-scheme: dark)");
    const update = () => setTheme((value) => value + 1);
    const observer = new MutationObserver(update);
    observer.observe(document.documentElement, {
      attributeFilter: ["data-theme"],
    });
    display.addEventListener("change", update);
    return () => {
      observer.disconnect();
      display.removeEventListener("change", update);
    };
  }, []);

  useEffect(() => {
    const canvas = lineCanvas.current;
    if (!canvas || !layout) return;
    drawLines(canvas, layout);
  }, [layout, theme]);

  const zoom = useCallback((factor: number, anchor: Point = { x: 0, y: 0 }) => {
    setCamera((previous) => {
      const scale = Math.max(MIN_ZOOM, Math.min(2.4, previous.scale * factor));
      const ratio = scale / previous.scale;
      return {
        scale,
        x: anchor.x - (anchor.x - previous.x) * ratio,
        y: anchor.y - (anchor.y - previous.y) * ratio,
      };
    });
  }, []);

  useEffect(() => {
    const viewport = view.current;
    if (!viewport) return;
    function wheel(event: WheelEvent) {
      if (!viewport) return;
      event.preventDefault();
      const bounds = viewport.getBoundingClientRect();
      const units =
        event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? bounds.height : 1;
      if (event.ctrlKey || event.metaKey) {
        const delta = Math.min(170, Math.max(-170, event.deltaY * units));
        zoom(Math.exp(-delta * 0.003), {
          x: event.clientX - bounds.left - bounds.width / 2,
          y: event.clientY - bounds.top - bounds.height / 2,
        });
      } else {
        setCamera((previous) => ({
          ...previous,
          x: previous.x - event.deltaX * units,
          y: previous.y - event.deltaY * units,
        }));
      }
    }
    viewport.addEventListener("wheel", wheel, { passive: false });
    return () => viewport.removeEventListener("wheel", wheel);
  }, [zoom]);

  function pointerDown(event: PointerEvent<HTMLDivElement>) {
    if (event.button !== 0 || (event.target as Element).closest("button"))
      return;
    event.preventDefault();
    event.currentTarget.focus({ preventScroll: true });
    event.currentTarget.setPointerCapture(event.pointerId);
    drag.current = {
      id: event.pointerId,
      start: { x: event.clientX, y: event.clientY },
      origin: camera,
    };
    event.currentTarget.dataset.dragging = "true";
  }
  function pointerMove(event: PointerEvent<HTMLDivElement>) {
    const current = drag.current;
    if (!current || event.pointerId !== current.id) return;
    const { start, origin } = current;
    setCamera((previous) => ({
      ...previous,
      x: origin.x + event.clientX - start.x,
      y: origin.y + event.clientY - start.y,
    }));
  }
  function pointerEnd(event: PointerEvent<HTMLDivElement>) {
    if (drag.current?.id !== event.pointerId) return;
    drag.current = null;
    delete event.currentTarget.dataset.dragging;
  }
  function keyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    const shifts: Record<string, Point> = {
      ArrowLeft: { x: 35, y: 0 },
      ArrowRight: { x: -35, y: 0 },
      ArrowUp: { x: 0, y: 35 },
      ArrowDown: { x: 0, y: -35 },
    };
    const shift = shifts[event.key];
    if (shift) {
      event.preventDefault();
      setCamera((previous) => ({
        ...previous,
        x: previous.x + shift.x,
        y: previous.y + shift.y,
      }));
    } else if (["+", "=", "-", "0", "Home"].includes(event.key)) {
      event.preventDefault();
      if (event.key === "0" || event.key === "Home") fit();
      else zoom(event.key === "-" ? 1 / 1.24 : 1.24);
    }
  }
  function revealFocused(event: FocusEvent<HTMLDivElement>) {
    if (
      !(event.target instanceof HTMLButtonElement) ||
      event.target.matches(":focus-visible") === false
    )
      return;
    const viewport = event.currentTarget.getBoundingClientRect();
    const button = event.target.getBoundingClientRect();
    const dx =
      Math.max(0, viewport.left + 12 - button.left) -
      Math.max(0, button.right + 12 - viewport.right);
    const dy =
      Math.max(0, viewport.top + 12 - button.top) -
      Math.max(0, button.bottom + 12 - viewport.bottom);
    if (dx || dy)
      setCamera((previous) => ({
        ...previous,
        x: previous.x + dx,
        y: previous.y + dy,
      }));
  }

  return (
    <section className="family-chart" aria-label={t("familyTree")}>
      <header className="family-chart-heading">
        <div className="chart-heading-label">
          <span className="chart-heading-icon">
            <GitFork size={19} aria-hidden="true" />
          </span>
          <div>
            <h1>{name}</h1>
            <p>{t(sample ? "treeExample" : "familyTree")}</p>
          </div>
        </div>
        <div className="family-chart-controls">
          {!sample && (
            <>
              <button
                type="button"
                className="btn btn-compact"
                onClick={() => setPicker(true)}
                disabled={!root}
              >
                <Search size={16} />
                {t("findPerson")}
              </button>
              <label className="select-control family-chart-levels">
                <span>{t("chartLevels")}</span>
                <select
                  aria-label={t("chartLevels")}
                  value={levels}
                  disabled={!root}
                  onChange={(event) => {
                    const value = event.target.value;
                    setLevels(value === "all" ? "all" : Number(value));
                  }}
                >
                  {[1, 2, 3].map((level) => (
                    <option value={level} key={level}>
                      {level}
                    </option>
                  ))}
                  <option value="all">{t("entireTree")}</option>
                </select>
              </label>
            </>
          )}

          {sample && onSaveSample && (
            <button
              type="button"
              className="btn btn-compact btn-primary"
              onClick={onSaveSample}
            >
              <Plus size={16} />
              {t("sample")}
            </button>
          )}
          {!sample && root && (
            <button
              type="button"
              className="btn btn-compact btn-primary"
              onClick={onNewPerson}
            >
              <Plus size={16} />
              {t("create")} {t("person").toLocaleLowerCase()}
            </button>
          )}
        </div>
      </header>

      <div className="family-chart-panel">
        {error && (
          <p className="error family-chart-error" role="alert">
            {error}
          </p>
        )}
        <div
          ref={view}
          className="family-chart-view"
          tabIndex={0}
          role="group"
          aria-label={t("familyTree")}
          aria-describedby="tree-navigation"
          onPointerDown={pointerDown}
          onPointerMove={pointerMove}
          onPointerUp={pointerEnd}
          onPointerCancel={pointerEnd}
          onLostPointerCapture={pointerEnd}
          onKeyDown={keyDown}
          onFocus={revealFocused}
        >
          {!ready && (
            <p className="chart-placeholder" role="status">
              {t("loading")}
            </p>
          )}
          {ready && !error && !layout && (
            <div className="chart-placeholder">
              <div className="chart-empty-card">
                <span className="small-emblem">
                  <GitFork size={21} />
                </span>
                <h2>{t("startPeople")}</h2>
                <p>{t("startPeopleBody")}</p>
                {onNewPerson && (
                  <button
                    type="button"
                    className="btn btn-primary"
                    onClick={onNewPerson}
                  >
                    <Plus size={16} />
                    {t("create")} {t("person").toLocaleLowerCase()}
                  </button>
                )}
              </div>
            </div>
          )}
          {layout && (
            <div
              className="family-diagram"
              style={{
                width: layout.width,
                height: layout.height,
                transform: `translate(calc(-50% + ${camera.x}px), calc(-50% + ${camera.y}px)) scale(${camera.scale})`,
              }}
            >
              {layout.bands.map(({ key, x, y, width, generation }) => (
                <div
                  key={key}
                  className="family-band"
                  data-generation={
                    generation < 0
                      ? "earlier"
                      : generation > 0
                        ? "later"
                        : "focus"
                  }
                  aria-hidden="true"
                  style={{ left: x, top: y, width, height: CARD_HEIGHT + 20 }}
                />
              ))}
              <canvas
                ref={lineCanvas}
                aria-hidden="true"
                style={{ width: layout.width, height: layout.height }}
              />
              {layout.people.map(({ person, x, y, generation }) => {
                const focused = person.id === graph?.focusId;
                const details = graph?.details?.[person.id];
                return (
                  <button
                    type="button"
                    key={person.id}
                    className="family-person"
                    data-generation={
                      generation < 0
                        ? "earlier"
                        : generation > 0
                          ? "later"
                          : undefined
                    }
                    aria-pressed={focused}
                    aria-label={person.title || t("unnamed")}
                    title={person.title || t("unnamed")}
                    style={{
                      left: x,
                      top: y,
                      width: CARD_WIDTH,
                      height: CARD_HEIGHT,
                    }}
                    onClick={() => {
                      onFocus(person.id);
                      onSelect?.(person);
                    }}
                  >
                    <PersonAvatar portrait={details?.portrait} />
                    <span className="family-person-name">
                      <EntityTitle entity={person} />
                    </span>
                    {details?.birth && (
                      <span className="family-date" title={t("BIRT")}>
                        ∗ {details.birth}
                      </span>
                    )}
                    {details?.death && (
                      <span className="family-date" title={t("DEAT")}>
                        † {details.death}
                      </span>
                    )}
                    {focused && (
                      <Crosshair
                        size={14}
                        className="family-focus-marker"
                        aria-hidden="true"
                      />
                    )}
                  </button>
                );
              })}
              {layout.families.map(({ family, x, y }) =>
                onSelect ? (
                  <button
                    type="button"
                    key={family.id}
                    className="family-junction"
                    style={{ left: x, top: y }}
                    aria-label={t("inspectFamily", {
                      name: family.title || t("unnamed"),
                    })}
                    title={family.title || t("family")}
                    onClick={() => onSelect(family)}
                  >
                    <GitFork size={13} />
                  </button>
                ) : (
                  <span
                    aria-hidden="true"
                    key={family.id}
                    className="family-junction"
                    style={{ left: x, top: y }}
                  >
                    <GitFork size={13} />
                  </span>
                ),
              )}
            </div>
          )}
        </div>
        <footer className="family-chart-footer">
          <p id="tree-navigation" className="sr-only">
            {t("chartHelp")}
          </p>
          <div className="family-chart-zoom">
            <button
              type="button"
              className="icon-btn"
              disabled={!layout || camera.scale <= MIN_ZOOM}
              aria-label={t("zoomOut")}
              title={t("zoomOut")}
              onClick={() => zoom(1 / 1.24)}
            >
              <Minus size={17} />
            </button>
            <span aria-label={t("zoom")}>
              {Math.round(camera.scale * 100)}%
            </span>
            <button
              type="button"
              className="icon-btn"
              disabled={!layout || camera.scale >= 2.4}
              aria-label={t("zoomIn")}
              title={t("zoomIn")}
              onClick={() => zoom(1.24)}
            >
              <Plus size={17} />
            </button>
            <button
              type="button"
              className="icon-btn"
              disabled={!layout}
              aria-label={t("fitTree")}
              title={t("fitTree")}
              onClick={fit}
            >
              <Maximize size={16} />
            </button>
          </div>

          {root && (
            <div className="family-chart-focus" title={t("activePerson")}>
              <Crosshair size={15} aria-hidden="true" />
              <span>
                <EntityTitle entity={root} />
              </span>
            </div>
          )}
          {layout?.families.some((family) =>
            family.lines.some((line) => line.dashed),
          ) && (
            <p className="chart-legend">
              <span aria-hidden="true" />
              {t("chartDashed")}
            </p>
          )}
          {graph?.truncated && <p role="status">{t("chartLimit")}</p>}
          {root && !sample && graph?.families.length === 0 && (
            <button
              type="button"
              className="btn btn-compact"
              onClick={() => onNewFamily?.(root)}
            >
              <UsersRound size={15} />
              {t("create")} {t("family").toLocaleLowerCase()}
            </button>
          )}
        </footer>
      </div>

      {picker && (
        <LinkPicker
          kinds={["person"]}
          exclude=""
          onClose={() => setPicker(false)}
          onPick={(id) => {
            onFocus(id);
            setPicker(false);
          }}
        />
      )}
    </section>
  );
}

function drawLines(canvas: HTMLCanvasElement, layout: Layout) {
  const resolution = Math.min(
    2,
    window.devicePixelRatio || 1,
    8192 / layout.width,
    8192 / layout.height,
    Math.sqrt(12_000_000 / (layout.width * layout.height)),
  );
  canvas.width = Math.ceil(layout.width * resolution);
  canvas.height = Math.ceil(layout.height * resolution);
  const pen = canvas.getContext("2d");
  if (!pen) return;
  pen.scale(resolution, resolution);
  pen.strokeStyle = getComputedStyle(canvas)
    .getPropertyValue("--illustration-line")
    .trim();
  pen.lineWidth = 1.65;
  pen.lineJoin = "round";
  for (const family of layout.families) {
    for (const line of family.lines) {
      pen.setLineDash(line.dashed ? [5, 4] : []);
      pen.beginPath();
      pen.moveTo(line.x, line.y);
      pen.lineTo(line.x, family.y);
      pen.lineTo(family.x, family.y);
      pen.stroke();
    }
  }
}
