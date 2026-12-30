import { describe, expect, it } from "vitest";
import { layoutFamily } from "./family-layout";
import { newEntity, type Member } from "./model";

function person(id: string) {
  return { ...newEntity("person"), id };
}
function family(id: string, members: Member[]) {
  const family = newEntity("family");
  return { ...family, id, data: { ...family.data, members } };
}
const partner = (personId: string): Member => ({
  personId,
  role: "partner",
  relationship: "unknown",
});
const child = (
  personId: string,
  relationship: Member["relationship"] = "biological",
): Member => ({ personId, role: "child", relationship });

describe("family chart layout", () => {
  it("places parents above and children below the focus, keeping adoptive links distinct", () => {
    const layout = layoutFamily({
      focusId: "focus",
      people: ["parent", "focus", "partner", "child", "unrelated"].map(person),
      families: [
        family("older", [partner("parent"), child("focus")]),
        family("younger", [
          partner("focus"),
          partner("partner"),
          child("child", "adoptive"),
        ]),
      ],
      truncated: false,
    });
    const rank = new Map(
      layout.people.map(({ person, generation }) => [person.id, generation]),
    );
    expect(rank.get("parent")).toBe(-1);
    expect(rank.get("focus")).toBe(0);
    expect(rank.get("partner")).toBe(0);
    expect(rank.get("child")).toBe(1);
    expect(rank.has("unrelated")).toBe(false);
    expect(
      layout.families.at(-1)?.lines.filter((line) => line.dashed),
    ).toHaveLength(1);
  });

  it("keeps a unique card per person when family data contains a cycle", () => {
    const layout = layoutFamily({
      focusId: "one",
      people: ["one", "two"].map(person),
      families: [
        family("older", [partner("one"), child("two")]),
        family("younger", [partner("two"), child("one")]),
      ],
      truncated: false,
    });
    expect(layout.people).toHaveLength(2);
    expect(layout.families).toHaveLength(2);
  });
});
