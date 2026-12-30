import {
  ArrowLeft,
  CalendarDays,
  GitFork,
  Image,
  MapPin,
  Pencil,
  Plus,
  UserRound,
} from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { api } from "./api";
import type { Entity, Kind } from "./model";
import { PersonAvatar } from "./person-avatar";
import { EntityTitle, icons } from "./ui";

export function PersonProfile({
  person,
  revision,
  onBack,
  onEdit,
  onTree,
  onMap,
  onOpen,
  onRelative,
  onCreate,
  onAttach,
}: {
  person: Entity;
  revision: number;
  onBack: () => void;
  onEdit: (entity: Entity) => void;
  onTree: () => void;
  onMap: (event: Entity) => void;
  onOpen: (entity: Entity) => void;
  onRelative: (entity: Entity) => void;
  onCreate: (kind: Kind, entity: Entity) => void;
  onAttach: () => void;
}) {
  const { t } = useTranslation();
  const [rows, setRows] = useState<Entity[]>([]);
  const [relatives, setRelatives] = useState<
    { person: Entity; role: string }[]
  >([]);
  const [portrait, setPortrait] = useState<string | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let current = true;
    void api
      .related(person.id)
      .then(async (data) => {
        if (!current) return;
        setRows(data);
        setError("");
        const links = new Map<string, string>();
        for (const family of data.filter((row) => row.kind === "family")) {
          const selected = family.data.members.find(
            (member) => member.personId === person.id,
          );
          if (!selected) continue;
          for (const member of family.data.members) {
            if (member.personId === person.id || links.has(member.personId))
              continue;
            const role =
              selected.role === "child"
                ? member.role === "partner"
                  ? "parent"
                  : "sibling"
                : member.role;
            links.set(member.personId, role);
          }
        }
        const entries = await Promise.all(
          [...links].slice(0, 12).map(async ([id, role]) => {
            const relative = await api.get(id);
            return relative ? [{ person: relative, role }] : [];
          }),
        );
        if (current) setRelatives(entries.flat());
      })
      .catch((failure: unknown) => {
        if (current) setError(String(failure));
      });
    void api
      .personPortrait(person.id)
      .then((data) => {
        if (current) setPortrait(data);
      })
      .catch(() => undefined);
    return () => {
      current = false;
    };
  }, [person.id, revision]);

  const events = rows.filter((row) => row.kind === "event");
  const birth = events.find((event) => event.data.eventType === "BIRT");
  const death = events.find((event) => event.data.eventType === "DEAT");
  const cards = [
    ["family", "families"],
    ["media", "media"],
    ["citation", "sources"],
    ["note", "notes"],
  ] as const;
  return (
    <section className="person-profile">
      <button
        className="btn btn-compact profile-back"
        type="button"
        onClick={onBack}
      >
        <ArrowLeft size={15} />
        {t("people")}
      </button>
      <header className="profile-header">
        <PersonAvatar portrait={portrait} />
        <div className="profile-heading">
          <h1>
            <EntityTitle entity={person} />
          </h1>
          {birth && (
            <p>
              ∗{" "}
              {[birth.data.date, birth.data.placeText]
                .filter(Boolean)
                .join(" · ")}
            </p>
          )}
          {death && (
            <p>
              †{" "}
              {[death.data.date, death.data.placeText]
                .filter(Boolean)
                .join(" · ")}
            </p>
          )}
        </div>
        <div className="panel-actions">
          <button type="button" className="btn" onClick={onTree}>
            <GitFork size={16} />
            {t("showInTree")}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            onClick={() => onEdit(person)}
          >
            <Pencil size={15} />
            {t("edit")}
          </button>
        </div>
      </header>
      {relatives.length > 0 && (
        <nav className="profile-relatives" aria-label={t("relatives")}>
          {relatives.map(({ person, role }) => (
            <button
              type="button"
              key={person.id}
              className="btn"
              onClick={() => onRelative(person)}
            >
              <span>
                <small>{t(role)}</small>
                <strong>
                  <EntityTitle entity={person} />
                </strong>
              </span>
            </button>
          ))}
        </nav>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="profile-grid">
        <ProfileCard title={t("name")} icon={UserRound}>
          <dl className="detail-list">
            {person.data.names.map((name, index) => (
              <div key={index}>
                <dt>
                  {name.kind || (index === 0 ? t("name") : t("nameType"))}
                </dt>
                <dd>
                  {[name.prefix, name.given, name.surname, name.suffix]
                    .filter(Boolean)
                    .join(" ")}
                </dd>
              </div>
            ))}
            <div>
              <dt>{t("sex")}</dt>
              <dd>
                {person.data.sex
                  ? t(`sex${person.data.sex}`, {
                      defaultValue: person.data.sex,
                    })
                  : t("unspecified")}
              </dd>
            </div>
            {person.data.living && (
              <div>
                <dt>{t("status")}</dt>
                <dd>{t("living")}</dd>
              </div>
            )}
          </dl>
        </ProfileCard>
        <ProfileCard
          title={t("events")}
          icon={CalendarDays}
          add={() => onCreate("event", person)}
        >
          {events.length ? (
            events.map((event) => (
              <div className="profile-event" key={event.id}>
                <button
                  type="button"
                  className="linked-row"
                  onClick={() => onEdit(event)}
                >
                  <span>
                    <strong>
                      <EntityTitle entity={event} />
                    </strong>
                    <small>
                      {[event.data.date, event.data.placeText]
                        .filter(Boolean)
                        .join(" · ")}
                    </small>
                  </span>
                </button>
                {event.data.eventType === "BIRT" &&
                  (event.data.placeId || event.data.placeText.trim()) && (
                    <button
                      type="button"
                      className="icon-btn"
                      title={t("showBirthMap")}
                      aria-label={t("showBirthMap")}
                      onClick={() => onMap(event)}
                    >
                      <MapPin size={17} />
                    </button>
                  )}
              </div>
            ))
          ) : (
            <p className="muted">{t("emptyRelated")}</p>
          )}
        </ProfileCard>
        {cards.map(([kind, label]) => {
          const links = rows.filter((row) => row.kind === kind);
          return (
            <ProfileCard
              key={kind}
              title={t(label)}
              icon={kind === "media" ? Image : icons[kind]}
              add={kind === "media" ? onAttach : () => onCreate(kind, person)}
            >
              {links.length ? (
                links.map((entity) => (
                  <button
                    type="button"
                    className="linked-row"
                    key={entity.id}
                    onClick={() => onOpen(entity)}
                  >
                    <EntityTitle entity={entity} />
                  </button>
                ))
              ) : (
                <p className="muted">{t("emptyRelated")}</p>
              )}
            </ProfileCard>
          );
        })}
      </div>
    </section>
  );
}

function ProfileCard({
  title,
  icon: Icon,
  children,
  add,
}: {
  title: string;
  icon: typeof UserRound;
  children: ReactNode;
  add?: () => void;
}) {
  const { t } = useTranslation();
  return (
    <section className="profile-card">
      <div className="profile-card-head">
        <h2>
          <Icon size={16} aria-hidden="true" />
          {title}
        </h2>
        {add && (
          <button
            className="icon-btn"
            type="button"
            aria-label={`${t("create")} · ${title}`}
            onClick={add}
          >
            <Plus size={16} />
          </button>
        )}
      </div>
      {children}
    </section>
  );
}
