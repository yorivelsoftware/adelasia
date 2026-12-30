import {
  ChevronRight,
  Download,
  FileQuestion,
  GitFork,
  Paperclip,
  MapPin,
  UserRound,
  Pencil,
  Plus,
  Trash2,
} from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { api } from "./api";
import { initials, type Entity, type Kind, type Member } from "./model";
import { EntityTitle, icons, useEntity } from "./ui";

type InspectorTab = "info" | "event" | "family" | "media" | "citation" | "note";
const personTabs: InspectorTab[] = [
  "info",
  "event",
  "family",
  "media",
  "citation",
  "note",
];
const tabLabels: Record<InspectorTab, string> = {
  info: "info",
  event: "events",
  family: "families",
  media: "media",
  citation: "sources",
  note: "notes",
};
interface Actions {
  edit: (entity: Entity) => void;
  showInTree?: (person: Entity) => void;
  openProfile: (person: Entity) => void;
  showBirthMap: (event: Entity) => void;
  create: (kind: Kind, entity: Entity) => void;
  follow: (entity: Entity) => void;
  remove: (entity: Entity) => void;
  attach: (ownerId: string) => void;
  download: (entity: Entity) => void;
}

export function Inspector({
  entity,
  revision,
  actions,
}: {
  entity: Entity | null;
  revision: number;
  actions: Actions;
}) {
  const { t } = useTranslation();
  const [tab, setTab] = useState<InspectorTab>("info");
  const [related, setRelated] = useState<Entity[]>([]);
  const [error, setError] = useState("");
  const id = entity?.id ?? "";
  useEffect(() => {
    let current = true;
    if (id)
      void api
        .related(id)
        .then((rows) => {
          if (current) {
            setRelated(rows);
            setError("");
          }
        })
        .catch((failure: unknown) => {
          if (current) setError(String(failure));
        });
    return () => {
      current = false;
    };
  }, [id, revision]);

  if (!entity)
    return (
      <aside className="inspector" aria-label={t("details")}>
        <div className="inspector-bar">{t("details")}</div>
        <div className="inspector-empty">
          <FileQuestion size={25} />
          <p>{t("selectRecord")}</p>
        </div>
      </aside>
    );

  const Icon = icons[entity.kind];
  const shown = related.filter((item) => item.kind === tab);
  return (
    <aside className="inspector" aria-label={t("details")}>
      <div className="inspector-bar">
        {t("details")}
        <div className="panel-actions">
          <button
            type="button"
            className="icon-btn delete-quiet"
            onClick={() => actions.remove(entity)}
            aria-label={t("delete")}
            title={t("delete")}
          >
            <Trash2 size={16} />
          </button>
        </div>
      </div>
      <div className="inspector-identity">
        <div className="identity-icon" aria-hidden="true">
          {entity.kind === "person" ? (
            initials(entity.title)
          ) : (
            <Icon size={28} />
          )}
        </div>
        <div className="identity-heading">
          <div className="identity-kind">{t(entity.kind)}</div>
          <h2>
            <EntityTitle entity={entity} />
          </h2>
        </div>
        <div className="panel-actions identity-actions">
          <button
            type="button"
            className="btn btn-compact"
            onClick={() => actions.edit(entity)}
          >
            <Pencil size={14} />
            {t("edit")}
          </button>
          {entity.kind === "person" && (
            <button
              type="button"
              className="btn btn-compact"
              onClick={() => actions.openProfile(entity)}
            >
              <UserRound size={14} />
              {t("openProfile")}
            </button>
          )}
          {entity.kind === "person" && actions.showInTree && (
            <button
              type="button"
              className="btn btn-compact"
              onClick={() => actions.showInTree?.(entity)}
            >
              <GitFork size={14} />
              {t("showInTree")}
            </button>
          )}
        </div>
      </div>
      {entity.kind === "person" && (
        <div className="tabs" aria-label={t("details")}>
          {personTabs.map((name) => (
            <button
              type="button"
              key={name}
              aria-pressed={tab === name}
              onClick={() => setTab(name)}
            >
              {t(tabLabels[name])}
            </button>
          ))}
        </div>
      )}
      <div className="inspector-content">
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {tab === "info" || entity.kind !== "person" ? (
          <Info
            entity={entity}
            related={related}
            actions={actions}
            revision={revision}
          />
        ) : (
          <>
            <div className="related-heading">
              <h3>{t(tabLabels[tab])}</h3>
              <button
                type="button"
                className="icon-btn"
                title={t("create")}
                aria-label={t("create")}
                onClick={() =>
                  tab === "media"
                    ? actions.attach(entity.id)
                    : actions.create(tab, entity)
                }
              >
                <Plus size={19} />
              </button>
            </div>
            {shown.length === 0 && <p className="muted">{t("emptyRelated")}</p>}
            {shown.map((item) => (
              <RelatedButton
                key={item.id}
                entity={item}
                onClick={() => actions.follow(item)}
              />
            ))}
          </>
        )}
      </div>
    </aside>
  );
}

function Info({
  entity,
  related,
  actions,
  revision,
}: {
  entity: Entity;
  related: Entity[];
  actions: Actions;
  revision: number;
}) {
  const { t } = useTranslation();
  const { kind, data } = entity;
  const owner = useEntity(data.ownerId, revision);
  const place = useEntity(data.placeId || data.parentId, revision);
  const source = useEntity(data.sourceId || data.repositoryId, revision);
  const [preview, setPreview] = useState<string | null>(null);
  useEffect(() => {
    let current = true;
    if (kind === "media" && data.storedFile) {
      void api
        .preview(entity.id)
        .then((url) => {
          if (current) setPreview(url);
        })
        .catch(() => {
          if (current) setPreview(null);
        });
    }

    return () => {
      current = false;
    };
  }, [kind, data.storedFile, entity.id, revision]);

  const birth =
    kind === "person"
      ? related.find(
          (record) =>
            record.data.eventType === "BIRT" &&
            (record.data.placeId || record.data.placeText.trim()),
        )
      : undefined;

  return (
    <>
      <dl className="detail-list">
        {kind === "person" && (
          <>
            <Detail label={t("status")}>
              {t(data.living ? "living" : "other")}
            </Detail>
            <Detail label={t("sex")}>
              {data.sex
                ? t(`sex${data.sex}`, { defaultValue: data.sex })
                : t("unspecified")}
            </Detail>
            {data.names.slice(1).map((name, index) => (
              <Detail key={index} label={name.kind || t("name")}>
                {[name.prefix, name.given, name.surname, name.suffix]
                  .filter(Boolean)
                  .join(" ")}
              </Detail>
            ))}
            {related
              .filter((event) =>
                ["BIRT", "DEAT"].includes(event.data.eventType),
              )
              .slice(0, 4)
              .map((event) => (
                <Detail key={event.id} label={t(event.data.eventType)}>
                  {[event.data.date, event.data.placeText]
                    .filter(Boolean)
                    .join(" · ")}
                </Detail>
              ))}
          </>
        )}
        <Detail label={t("eventType")}>
          {data.eventType && t(data.eventType)}
        </Detail>
        <Detail label={t("date")}>{data.date}</Detail>
        {!place && <Detail label={t("place")}>{data.placeText}</Detail>}
        <Detail label={t("latitude")}>{data.latitude}</Detail>
        <Detail label={t("longitude")}>{data.longitude}</Detail>
        <Detail label={t("author")}>{data.author}</Detail>
        <Detail label={t("pageRef")}>{data.page}</Detail>
        <Detail label={t("fileName")}>{data.fileName}</Detail>
        <Detail label={t("mediaType")}>{data.mediaType}</Detail>
        {kind === "task" && (
          <Detail label={t("status")}>
            {t(data.done ? "complete" : "pending")}
          </Detail>
        )}
      </dl>
      {birth && (
        <button
          type="button"
          className="btn btn-compact"
          onClick={() => actions.showBirthMap(birth)}
        >
          <MapPin size={14} />
          {t("showBirthMap")}
        </button>
      )}
      {data.text && <p className="detail-text">{data.text}</p>}
      {kind === "media" && data.storedFile && (
        <>
          {preview ? (
            <img
              className="media-preview"
              src={preview}
              alt={entity.title || data.fileName}
            />
          ) : (
            <p className="muted">{t("noPreview")}</p>
          )}
          <button
            type="button"
            className="btn btn-compact"
            onClick={() => actions.download(entity)}
          >
            <Download size={15} />
            {t("saveAttachment")}
          </button>
        </>
      )}
      {[owner, place, source]
        .filter((value): value is Entity => Boolean(value))
        .map((item) => (
          <RelatedButton
            key={item.id}
            entity={item}
            onClick={() => actions.follow(item)}
          />
        ))}
      {kind === "family" && (
        <>
          <div className="related-heading">
            <h3>{t("members")}</h3>
          </div>
          {data.members.map((member) => (
            <FamilyMember
              key={member.personId}
              member={member}
              follow={actions.follow}
              revision={revision}
            />
          ))}
          {data.members.length === 0 && (
            <p className="muted">{t("emptyRelated")}</p>
          )}
        </>
      )}
      {kind !== "person" && (
        <>
          {related.map((item) => (
            <RelatedButton
              key={item.id}
              entity={item}
              onClick={() => actions.follow(item)}
            />
          ))}
          {(kind === "family" || kind === "event") && (
            <div className="inspector-actions">
              {kind === "family" && (
                <button
                  type="button"
                  className="btn btn-compact"
                  onClick={() => actions.create("event", entity)}
                >
                  <Plus size={15} />
                  {t("event")}
                </button>
              )}
              <button
                type="button"
                className="btn btn-compact"
                onClick={() => actions.create("citation", entity)}
              >
                <Plus size={15} />
                {t("citation")}
              </button>
              <button
                type="button"
                className="btn btn-compact"
                onClick={() => actions.create("note", entity)}
              >
                <Plus size={15} />
                {t("note")}
              </button>
              <button
                type="button"
                className="btn btn-compact"
                onClick={() => actions.attach(entity.id)}
              >
                <Paperclip size={15} />
                {t("attach")}
              </button>
            </div>
          )}
        </>
      )}
    </>
  );
}

function Detail({ label, children }: { label: string; children: ReactNode }) {
  if (
    children === "" ||
    children === null ||
    children === false ||
    children === undefined
  )
    return null;
  return (
    <div>
      <dt>{label}</dt>
      <dd>{children}</dd>
    </div>
  );
}

function FamilyMember({
  member,
  follow,
  revision,
}: {
  member: Member;
  follow: (entity: Entity) => void;
  revision: number;
}) {
  const { t } = useTranslation();
  const person = useEntity(member.personId, revision);
  if (!person) return null;
  const detail =
    member.role === "partner"
      ? t("partner")
      : `${t("child")} · ${t(member.relationship)}`;
  return (
    <RelatedButton
      entity={person}
      detail={detail}
      onClick={() => follow(person)}
    />
  );
}

function RelatedButton({
  entity,
  detail,
  onClick,
}: {
  entity: Entity;
  detail?: string;
  onClick: () => void;
}) {
  const { t } = useTranslation();
  const Icon = icons[entity.kind];
  return (
    <button type="button" className="linked-row" onClick={onClick}>
      <Icon size={16} />
      <span>
        <strong>
          <EntityTitle entity={entity} />
        </strong>
        <small>{detail || entity.data.date || t(entity.kind)}</small>
      </span>
      <ChevronRight className="push-right" size={16} />
    </button>
  );
}
