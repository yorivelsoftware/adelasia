import { CalendarDays, ChevronRight, GitFork } from "lucide-react";
import { useTranslation } from "react-i18next";
import { initials, type FamilyGraph } from "./model";
import { EntityTitle } from "./ui";

export function SampleInspector({
  graph,
  onFocus,
}: {
  graph: FamilyGraph | null;
  onFocus: (id: string) => void;
}) {
  const { t } = useTranslation();
  const person = graph?.people.find((entity) => entity.id === graph.focusId);
  if (!graph || !person) {
    return (
      <aside className="inspector" aria-label={t("details")}>
        <div className="inspector-bar">{t("details")}</div>
      </aside>
    );
  }

  const events =
    graph.sampleEvents?.filter((event) => event.data.ownerId === person.id) ??
    [];
  const families = graph.families.filter((family) =>
    family.data.members.some((member) => member.personId === person.id),
  );

  return (
    <aside className="inspector" aria-label={t("details")}>
      <div className="inspector-bar">{t("details")}</div>
      <div className="inspector-identity">
        <div className="identity-icon" aria-hidden="true">
          {initials(person.title)}
        </div>
        <div className="identity-heading">
          <div className="identity-kind">{t("person")}</div>
          <h2>
            <EntityTitle entity={person} />
          </h2>
        </div>
      </div>
      <div className="inspector-content inspector-sections">
        {events.length > 0 && (
          <section className="inspector-section">
            <h3>
              <CalendarDays size={15} />
              {t("events")}
            </h3>
            <dl className="detail-list">
              {events.map((event) => (
                <div key={event.id}>
                  <dt>{t(event.data.eventType)}</dt>
                  <dd>
                    {[event.data.date, event.data.placeText]
                      .filter(Boolean)
                      .join(" · ")}
                  </dd>
                </div>
              ))}
            </dl>
          </section>
        )}
        {families.map((family) => (
          <section className="inspector-section" key={family.id}>
            <h3>
              <GitFork size={15} />
              <EntityTitle entity={family} />
            </h3>
            {family.data.members
              .filter((member) => member.personId !== person.id)
              .map((member) => {
                const relative = graph.people.find(
                  (entity) => entity.id === member.personId,
                );
                if (!relative) return null;
                const selected = family.data.members.find(
                  (entry) => entry.personId === person.id,
                );
                const role =
                  member.role === "child" && selected?.role === "child"
                    ? "sibling"
                    : member.role === "partner" && selected?.role === "child"
                      ? "parent"
                      : member.role;
                return (
                  <button
                    type="button"
                    className="linked-row"
                    key={member.personId}
                    onClick={() => onFocus(member.personId)}
                  >
                    <span className="row-icon" aria-hidden="true">
                      {initials(relative.title)}
                    </span>
                    <span>
                      <strong>
                        <EntityTitle entity={relative} />
                      </strong>
                      <small>{t(role)}</small>
                    </span>
                    <ChevronRight className="push-right" size={14} />
                  </button>
                );
              })}
          </section>
        ))}
      </div>
    </aside>
  );
}
