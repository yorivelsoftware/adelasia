import type { Entity, FamilyGraph } from "./model";

export const CARD_WIDTH = 138;
export const CARD_HEIGHT = 124;
const COLUMN_GAP = 10;
const FAMILY_GAP = 38;
const ROW_GAP = 64;
const MARGIN = 55;

export interface Point {
  x: number;
  y: number;
}

interface ChartPerson extends Point {
  person: Entity;
  generation: number;
}

interface ChartFamily extends Point {
  family: Entity;
  lines: { x: number; y: number; dashed: boolean }[];
}

export function layoutFamily(graph: FamilyGraph) {
  const people = new Map(graph.people.map((person) => [person.id, person]));
  const familiesByPerson = new Map<string, Entity[]>();

  for (const family of graph.families) {
    for (const member of family.data.members) {
      const known = familiesByPerson.get(member.personId) ?? [];
      known.push(family);
      familiesByPerson.set(member.personId, known);
    }
  }

  // First assign each person to the nearest generation from the focus.
  // Visiting a family only once bounds cycles and repeated ancestors.
  const generations = new Map<string, number>();
  const visited = new Set<string>();
  const roots = [graph.focusId, ...people.keys()];
  for (const seed of roots) {
    if (!people.has(seed) || generations.has(seed)) continue;
    generations.set(seed, 0);
    const frontier = [seed];
    for (const id of frontier) {
      for (const family of familiesByPerson.get(id) ?? []) {
        if (visited.has(family.id)) continue;
        visited.add(family.id);
        const role = family.data.members.find(
          (member) => member.personId === id,
        )?.role;
        const familyGeneration =
          generations.get(id)! - Number(role === "child");
        for (const member of family.data.members) {
          if (!people.has(member.personId) || generations.has(member.personId))
            continue;
          generations.set(
            member.personId,
            familyGeneration + Number(member.role === "child"),
          );
          frontier.push(member.personId);
        }
      }
    }
  }

  const rows = new Map<number, string[]>();
  for (const [id, generation] of generations) {
    if (!people.has(id)) continue;
    const row = rows.get(generation) ?? [];
    row.push(id);
    rows.set(generation, row);
  }

  const groups = new Map<number, string[][]>();
  const rowWidth = (count: number) =>
    count * CARD_WIDTH + (count - 1) * COLUMN_GAP;
  const groupWidth = (row: string[][]) =>
    row.reduce((sum, group) => sum + rowWidth(group.length), 0) +
    (row.length - 1) * FAMILY_GAP;
  for (const [generation, ids] of rows) {
    const row: string[][] = [];
    const seen = new Set<string>();
    for (const id of ids) {
      if (seen.has(id)) continue;
      const group = [id];
      seen.add(id);
      // Siblings and partners sit together. Overlapping households share a band.
      for (const relative of group) {
        for (const family of familiesByPerson.get(relative) ?? []) {
          for (const member of family.data.members) {
            if (
              generations.get(member.personId) !== generation ||
              seen.has(member.personId)
            )
              continue;
            group.push(member.personId);
            seen.add(member.personId);
          }
        }
      }
      row.push(group);
    }
    groups.set(generation, row);
  }

  const chartPeople = new Map<string, ChartPerson>();
  const width =
    Math.max(400, ...Array.from(groups.values(), groupWidth)) + MARGIN * 2;
  const ranks = [...rows.keys()];
  const firstRank = Math.min(0, ...ranks);
  const lastRank = Math.max(0, ...ranks);
  const height =
    MARGIN * 2 + (lastRank - firstRank) * (CARD_HEIGHT + ROW_GAP) + CARD_HEIGHT;
  const bands: (Point & { generation: number; width: number; key: string })[] =
    [];

  for (const [generation, groupsOnRow] of groups) {
    let x = (width - groupWidth(groupsOnRow)) / 2;
    const y = MARGIN + (generation - firstRank) * (CARD_HEIGHT + ROW_GAP);
    for (const ids of groupsOnRow) {
      const groupSize = rowWidth(ids.length);
      bands.push({
        x: x - 10,
        y: y - 10,
        width: groupSize + 20,
        generation,
        key: ids[0],
      });
      ids.forEach((id, index) => {
        chartPeople.set(id, {
          person: people.get(id)!,
          x: x + index * (CARD_WIDTH + COLUMN_GAP),
          y,
          generation,
        });
      });
      x += groupSize + FAMILY_GAP;
    }
  }

  const families: ChartFamily[] = [];
  for (const family of graph.families) {
    const visible = family.data.members.flatMap((member) => {
      const node = chartPeople.get(member.personId);
      return node ? [{ member, node }] : [];
    });
    if (visible.length < 2) continue;
    const partner = visible.find(({ member }) => member.role === "partner");
    const parentRank = partner
      ? partner.node.generation
      : visible[0].node.generation - 1;
    const y =
      MARGIN +
      (parentRank - firstRank) * (CARD_HEIGHT + ROW_GAP) +
      CARD_HEIGHT +
      ROW_GAP / 2;
    const x =
      visible.reduce((sum, { node }) => sum + node.x + CARD_WIDTH / 2, 0) /
      visible.length;
    families.push({
      family,
      x,
      y,
      lines: visible.map(({ member, node }) => ({
        x: node.x + CARD_WIDTH / 2,
        y: node.y > y ? node.y : node.y + CARD_HEIGHT,
        dashed:
          member.role === "child" &&
          ["adoptive", "foster", "step"].includes(member.relationship),
      })),
    });
  }

  return { width, height, bands, people: [...chartPeople.values()], families };
}
