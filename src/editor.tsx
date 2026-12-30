import { Plus, X } from "lucide-react";
import { useState, type FormEvent } from "react";
import { useTranslation } from "react-i18next";
import {
  events,
  newName,
  type Entity,
  type Fields,
  type Member,
  type Name,
} from "./model";
import { Field, Modal, RecordLink } from "./ui";

export function Editor({
  entity,
  sheet,
  onClose,
  onSave,
}: {
  entity: Entity;
  sheet?: boolean;
  onClose: () => void;
  onSave: (entity: Entity) => Promise<void>;
}) {
  const { t } = useTranslation();
  const [draft, setDraft] = useState(entity);
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const [discard, setDiscard] = useState(false);
  const kind = draft.kind;
  const data = draft.data;

  function set<K extends keyof Fields>(key: K, value: Fields[K]) {
    setDraft((current) => ({
      ...current,
      data: { ...current.data, [key]: value },
    }));
  }
  function changeName(index: number, key: keyof Name, value: string) {
    set(
      "names",
      data.names.map((name, at) =>
        at === index ? { ...name, [key]: value } : name,
      ),
    );
  }
  function changeMember(index: number, update: Partial<Member>) {
    set(
      "members",
      data.members.map((member, at) =>
        at === index ? { ...member, ...update } : member,
      ),
    );
  }
  function requestClose() {
    if (saving) return;
    if (draft !== entity) setDiscard(true);
    else onClose();
  }
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (saving) return;
    setSaving(true);
    setError("");
    try {
      await onSave({
        ...draft,
        data: {
          ...data,
          members: data.members.filter((member) => member.personId),
        },
      });
    } catch (failure) {
      setError(String(failure));
      setSaving(false);
    }
  }

  return (
    <Modal
      wide
      sheet={sheet}
      title={`${t(entity.id ? "edit" : "create")} · ${t(kind)}`}
      onClose={requestClose}
    >
      <form className="editor-form" onSubmit={(event) => void submit(event)}>
        <div className="modal-body stack">
          {kind !== "person" && (
            <Field label={t("title")}>
              <input
                autoFocus
                value={draft.title}
                required={["place", "source", "repository", "task"].includes(
                  kind,
                )}
                onChange={(event) =>
                  setDraft({ ...draft, title: event.target.value })
                }
              />
            </Field>
          )}
          {kind === "person" && (
            <>
              {data.names.map((name, index) => (
                <fieldset key={index} className="form-group">
                  <legend>
                    {t("name")} {index + 1}
                  </legend>
                  <div className="field-grid">
                    <Field label={t("given")}>
                      <input
                        autoFocus={index === 0}
                        value={name.given}
                        onChange={(event) =>
                          changeName(index, "given", event.target.value)
                        }
                      />
                    </Field>
                    <Field label={t("surname")}>
                      <input
                        value={name.surname}
                        onChange={(event) =>
                          changeName(index, "surname", event.target.value)
                        }
                      />
                    </Field>
                    <Field label={t("prefix")}>
                      <input
                        value={name.prefix}
                        onChange={(event) =>
                          changeName(index, "prefix", event.target.value)
                        }
                      />
                    </Field>
                    <Field label={t("suffix")}>
                      <input
                        value={name.suffix}
                        onChange={(event) =>
                          changeName(index, "suffix", event.target.value)
                        }
                      />
                    </Field>
                  </div>
                  <Field label={t("nameType")}>
                    <input
                      placeholder={t("nameTypeHint")}
                      value={name.kind}
                      onChange={(event) =>
                        changeName(index, "kind", event.target.value)
                      }
                    />
                  </Field>
                  {index > 0 && (
                    <button
                      className="btn btn-quiet"
                      type="button"
                      onClick={() =>
                        set(
                          "names",
                          data.names.filter((_, at) => at !== index),
                        )
                      }
                    >
                      <X size={15} />
                      {t("remove")}
                    </button>
                  )}
                </fieldset>
              ))}
              <button
                type="button"
                className="btn align-start"
                onClick={() => set("names", [...data.names, newName()])}
              >
                <Plus size={16} />
                {t("newName")}
              </button>
              <Field label={t("sex")}>
                <select
                  value={data.sex}
                  onChange={(event) => set("sex", event.target.value)}
                >
                  <option value="">{t("unspecified")}</option>
                  {data.sex && !["F", "M", "X"].includes(data.sex) && (
                    <option value={data.sex}>{data.sex}</option>
                  )}
                  <option value="F">{t("sexF")}</option>
                  <option value="M">{t("sexM")}</option>
                  <option value="X">{t("sexX")}</option>
                </select>
              </Field>
              <label className="check">
                <input
                  type="checkbox"
                  checked={data.living}
                  onChange={(event) => set("living", event.target.checked)}
                />
                {t("living")}
              </label>
            </>
          )}
          {kind === "family" && (
            <>
              {data.members.map((member, index) => (
                <fieldset key={index} className="form-group">
                  <legend>
                    {t("person")} {index + 1}
                  </legend>
                  <RecordLink
                    kinds={["person"]}
                    value={member.personId}
                    onChange={(id) => changeMember(index, { personId: id })}
                  />
                  <div className="field-grid">
                    <Field label={t("role")}>
                      <select
                        value={member.role}
                        onChange={(event) =>
                          changeMember(index, {
                            role: event.target.value as Member["role"],
                          })
                        }
                      >
                        <option value="partner">{t("partner")}</option>
                        <option value="child">{t("child")}</option>
                      </select>
                    </Field>
                    {member.role === "child" && (
                      <Field label={t("relationship")}>
                        <select
                          value={member.relationship}
                          onChange={(event) =>
                            changeMember(index, {
                              relationship: event.target
                                .value as Member["relationship"],
                            })
                          }
                        >
                          {[
                            "biological",
                            "adoptive",
                            "foster",
                            "step",
                            "unknown",
                          ].map((item) => (
                            <option key={item} value={item}>
                              {t(item)}
                            </option>
                          ))}
                        </select>
                      </Field>
                    )}
                  </div>
                  <button
                    className="btn btn-quiet"
                    type="button"
                    onClick={() =>
                      set(
                        "members",
                        data.members.filter((_, at) => at !== index),
                      )
                    }
                  >
                    <X size={15} />
                    {t("remove")}
                  </button>
                </fieldset>
              ))}
              <button
                type="button"
                className="btn align-start"
                onClick={() =>
                  set("members", [
                    ...data.members,
                    { personId: "", role: "partner", relationship: "unknown" },
                  ])
                }
              >
                <Plus size={16} />
                {t("addMember")}
              </button>
            </>
          )}
          {kind === "event" && (
            <>
              <Field label={t("eventType")}>
                <select
                  value={data.eventType}
                  onChange={(event) => set("eventType", event.target.value)}
                >
                  {Array.from(new Set([...events, data.eventType]))
                    .filter(Boolean)
                    .map((item) => (
                      <option key={item} value={item}>
                        {t(item)}
                      </option>
                    ))}
                </select>
              </Field>
              <Field label={t("date")}>
                <input
                  placeholder={t("dateHint")}
                  value={data.date}
                  onChange={(event) => set("date", event.target.value)}
                />
              </Field>
              <div className="field">
                <span>{t("place")}</span>
                <RecordLink
                  kinds={["place"]}
                  value={data.placeId}
                  onChange={(id) => set("placeId", id)}
                />
              </div>
              <Field label={t("placeText")}>
                <input
                  value={data.placeText}
                  onChange={(event) => set("placeText", event.target.value)}
                />
              </Field>
            </>
          )}
          {kind === "place" && (
            <>
              <div className="field">
                <span>{t("parentPlace")}</span>
                <RecordLink
                  kinds={["place"]}
                  exclude={draft.id}
                  value={data.parentId}
                  onChange={(id) => set("parentId", id)}
                />
              </div>
              <div className="field-grid">
                {(["latitude", "longitude"] as const).map((key) => (
                  <Field key={key} label={t(key)}>
                    <input
                      type="number"
                      step="any"
                      min={key === "latitude" ? -90 : -180}
                      max={key === "latitude" ? 90 : 180}
                      value={data[key] ?? ""}
                      onChange={(event) =>
                        set(
                          key,
                          event.target.value === ""
                            ? null
                            : event.target.valueAsNumber,
                        )
                      }
                    />
                  </Field>
                ))}
              </div>
            </>
          )}
          {kind === "source" && (
            <>
              <Field label={t("author")}>
                <input
                  value={data.author}
                  onChange={(event) => set("author", event.target.value)}
                />
              </Field>
              <div className="field">
                <span>{t("repository")}</span>
                <RecordLink
                  kinds={["repository"]}
                  value={data.repositoryId}
                  onChange={(id) => set("repositoryId", id)}
                />
              </div>
            </>
          )}
          {kind === "citation" && (
            <>
              <div className="field">
                <span>{t("source")}</span>
                <RecordLink
                  kinds={["source"]}
                  value={data.sourceId}
                  onChange={(id) => set("sourceId", id)}
                />
              </div>
              <Field label={t("pageRef")}>
                <input
                  value={data.page}
                  onChange={(event) => set("page", event.target.value)}
                />
              </Field>
            </>
          )}
          {["event", "citation", "media", "note", "task"].includes(kind) && (
            <div className="field">
              <span>{t("link")}</span>
              <RecordLink
                kinds={
                  kind === "event"
                    ? ["person", "family"]
                    : ["person", "family", "event", "source"]
                }
                value={data.ownerId}
                exclude={draft.id}
                onChange={(id) => set("ownerId", id)}
              />
            </div>
          )}
          {["source", "citation", "repository", "note", "task"].includes(
            kind,
          ) && (
            <Field label={t("text")}>
              <textarea
                rows={5}
                value={data.text}
                onChange={(event) => set("text", event.target.value)}
              />
            </Field>
          )}
          {kind === "media" && (
            <>
              <Field label={t("fileName")}>
                <input
                  value={data.fileName}
                  onChange={(event) => set("fileName", event.target.value)}
                />
              </Field>
              <Field label={t("mediaType")}>
                <input
                  value={data.mediaType}
                  onChange={(event) => set("mediaType", event.target.value)}
                />
              </Field>
            </>
          )}
          {kind === "task" && (
            <label className="check">
              <input
                type="checkbox"
                checked={data.done}
                onChange={(event) => set("done", event.target.checked)}
              />
              {t("complete")}
            </label>
          )}
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
        </div>
        <div className="modal-footer">
          <button
            type="button"
            className="btn"
            onClick={requestClose}
            disabled={saving}
          >
            {t("cancel")}
          </button>
          <button type="submit" className="btn btn-primary" disabled={saving}>
            {t(saving ? "loading" : "save")}
          </button>
        </div>
      </form>
      {discard && (
        <Modal title={t("discard")} onClose={() => setDiscard(false)}>
          <div className="modal-body">
            <p>{t("discardBody")}</p>
          </div>
          <div className="modal-footer">
            <button
              type="button"
              className="btn"
              onClick={() => setDiscard(false)}
            >
              {t("cancel")}
            </button>
            <button type="button" className="btn btn-danger" onClick={onClose}>
              {t("discard")}
            </button>
          </div>
        </Modal>
      )}
    </Modal>
  );
}
