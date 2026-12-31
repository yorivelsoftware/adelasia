import { invoke, isTauri } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { APP_NAME, TREE_EXTENSION } from "./config";
import type {
  Article,
  Entry,
  BirthPlace,
  Entity,
  FamilyGraph,
  ImportReport,
  Kind,
  Summary,
  Version,
} from "./model";

export interface Query {
  search?: string;
  sort?: string;
  filter?: string;
  offset?: number;
  limit?: number;
}

export type Dialog =
  | "create"
  | "open"
  | "import"
  | "export"
  | "attach"
  | "saveAttachment"
  | "html"
  | "txt";
interface List {
  rows: Entity[];
  total: number;
}

function command<T>(op: string, data?: Record<string, unknown>) {
  return invoke<T>("workspace", { request: { op, ...data } });
}

export const api = {
  available: isTauri,
  create: (path: string) => command<Summary>("create", { path }),
  open: (path: string) => command<Summary>("open", { path }),
  close: () => command<null>("close"),
  convert: (source: string, path: string) =>
    command<{ summary: Summary; report: ImportReport }>("convert", {
      source,
      path,
    }),
  bookIndex: () => command<Entry[]>("bookIndex"),
  article: (id: string, english: boolean) =>
    command<Article>("article", { id, english }),
  exportBook: (path: string, title: string, english: boolean) =>
    command<null>("exportBook", { path, title, english }),
  exportBio: (path: string, id: string) =>
    command<null>("exportBio", { path, id }),
  summary: () => command<Summary>("summary"),
  list: (kind: Kind, query: Query = {}) =>
    command<List>("list", { kind, query }),
  get: (id: string) => command<Entity | null>("get", { id }),
  related: (id: string) => command<Entity[]>("related", { id }),
  familyGraph: (focus: string, levels: number | "all") =>
    command<FamilyGraph | null>("familyGraph", {
      focus,
      levels: levels === "all" ? 2 : levels,
      entire: levels === "all",
    }),
  birthPlaces: (sample: boolean) =>
    command<BirthPlace[]>("birthPlaces", { sample }),
  personPortrait: (id: string) =>
    command<string | null>("personPortrait", { id }),
  openMap: (url: string) => invoke<void>("plugin:opener|open_url", { url }),
  sampleGraph: (focus: string) =>
    command<FamilyGraph | null>("sampleGraph", { focus }),
  save: (entity: Entity) => command<Entity>("save", { entity }),
  delete: (id: string) => command<null>("delete", { id }),
  history: (redo: boolean) => command<Summary>("history", { redo }),
  import: (path: string) => command<ImportReport>("import", { path }),
  importSample: () => command<ImportReport>("importSample"),
  export: (path: string, version: Version) =>
    command<string[]>("export", { path, version, product: APP_NAME }),
  attach: (path: string, ownerId = "") =>
    command<Entity>("attach", { path, ownerId }),
  preview: (id: string) => command<string | null>("preview", { id }),
  saveAttachment: (id: string, path: string) =>
    command<null>("saveAttachment", { id, path }),
};

export async function choosePath(
  mode: Dialog,
  title: string,
  suggestion?: string,
): Promise<string | null> {
  const filters =
    mode === "create" || mode === "open"
      ? [{ name: APP_NAME, extensions: [TREE_EXTENSION] }]
      : mode === "import" || mode === "export"
        ? [{ name: "GEDCOM", extensions: ["ged", "gedcom"] }]
        : mode === "html" || mode === "txt"
          ? [{ name: mode.toUpperCase(), extensions: [mode] }]
          : undefined;
  if (
    mode === "html" ||
    mode === "txt" ||
    mode === "create" ||
    mode === "export" ||
    mode === "saveAttachment"
  ) {
    return save({ title, filters, defaultPath: suggestion });
  }
  return open({ title, filters, multiple: false, directory: false });
}
