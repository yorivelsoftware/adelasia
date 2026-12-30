import { describe, expect, it } from "vitest";
import { initials, newEntity, newName } from "./model";

describe("editor data", () => {
  it("creates independent person drafts", () => {
    const first = newEntity("person");
    const second = newEntity("person");
    first.data.names[0].given = "Ada";
    expect(second.data.names).toEqual([newName()]);
    expect(first.data.names[0].given).toBe("Ada");
  });

  it("initializes a related event and leaves date uncertainty intact", () => {
    const event = newEntity("event", "person-1");
    event.data.date = "BET 1911 AND 1913";
    expect(event.data).toMatchObject({
      ownerId: "person-1",
      eventType: "BIRT",
      date: "BET 1911 AND 1913",
      latitude: null,
    });
  });
});

describe("inspector initials", () => {
  it("uses the first and last names and supports accented characters", () => {
    expect(initials("  Èlia   Valdieri  ")).toBe("ÈV");
    expect(initials("Ada")).toBe("A");
    expect(initials("")).toBe("·");
  });
});
