export const kinds = [
  "person",
  "family",
  "event",
  "place",
  "source",
  "citation",
  "repository",
  "media",
  "note",
  "task",
] as const;
export type Kind = (typeof kinds)[number];
export type Role = "partner" | "child";
export type Relationship =
  "biological" | "adoptive" | "foster" | "step" | "unknown";

export interface Name {
  given: string;
  surname: string;
  prefix: string;
  suffix: string;
  kind: string;
}
export interface Member {
  personId: string;
  role: Role;
  relationship: Relationship;
}
export interface Fields {
  wikiBody?: string;
  wikiActivity?: string;
  wikiNationality?: string;
  names: Name[];
  sex: string;
  living: boolean;
  members: Member[];
  ownerId: string;
  eventType: string;
  date: string;
  placeId: string;
  placeText: string;
  parentId: string;
  latitude: number | null;
  longitude: number | null;
  repositoryId: string;
  sourceId: string;
  author: string;
  page: string;
  text: string;
  fileName: string;
  storedFile: string;
  mediaType: string;
  done: boolean;
}
export interface Entity {
  id: string;
  kind: Kind;
  title: string;
  data: Fields;
}
export interface Entry {
  id: string;
  name: string;
  birth: string | null;
}
export interface Article {
  person: Entity;
  portrait: string | null;
  lead: string;
  draft: string;
  body: string;
  parents: string[];
  partners: string[];
  children: string[];
  events: string[];
  documents: { id: string; label: string }[];
}
export interface PersonDetails {
  birth: string;
  death: string;
  portrait?: string | null;
}

export interface BirthPlace {
  id: string;
  name: string;
  latitude: number | null;
  longitude: number | null;
  count: number;
}

export interface FamilyGraph {
  focusId: string;
  people: Entity[];
  families: Entity[];
  truncated: boolean;
  sampleEvents?: Entity[];
  details?: Record<string, PersonDetails>;
}

export interface Summary {
  name: string;
  path: string;
  counts: Partial<Record<Kind, number>>;
  canUndo: boolean;
  canRedo: boolean;
  backupWarning: string | null;
}
export type Version = "5.5.1" | "7.0";
export interface ImportReport {
  version: Version;
  people: number;
  families: number;
  records: number;
  warnings: string[];
}

export function newName(): Name {
  return { given: "", surname: "", prefix: "", suffix: "", kind: "" };
}

export function newEntity(kind: Kind, ownerId = ""): Entity {
  return {
    id: "",
    title: "",
    kind,
    data: {
      names: kind === "person" ? [newName()] : [],
      sex: "",
      living: false,
      members: [],
      ownerId,
      eventType: kind === "event" ? "BIRT" : "",
      date: "",
      placeId: "",
      placeText: "",
      parentId: "",
      latitude: null,
      longitude: null,
      repositoryId: "",
      sourceId: "",
      author: "",
      page: "",
      text: "",
      fileName: "",
      storedFile: "",
      mediaType: "",
      done: false,
    },
  };
}

export const events = [
  "BIRT",
  "BAPM",
  "CHR",
  "MARR",
  "DIV",
  "DEAT",
  "BURI",
  "RESI",
  "OCCU",
  "ADOP",
  "CENS",
  "EMIG",
  "IMMI",
  "EVEN",
];

export function initials(title: string): string {
  const tokens = title.trim().split(/\s+/).filter(Boolean);
  return (
    [tokens[0], tokens.length > 1 ? tokens.at(-1) : undefined]
      .map((word) => (word ? Array.from(word)[0].toLocaleUpperCase() : ""))
      .join("") || "·"
  );
}
