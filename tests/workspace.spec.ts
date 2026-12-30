import { expect, test, type Page } from "@playwright/test";
import { newEntity, type Entity, type Summary } from "../src/model";

async function mockDesktop(page: Page) {
  const people = [
    ["p0", "Ada", "Valdieri"],
    ["p1", "Leone", "Belli"],
    ["p2", "Bianca", "Belli"],
    ["p3", "Elio", "Mari"],
    ["p4", "Teresa", "Mari"],
    ["p5", "Celeste", "Mari"],
  ].map(([id, given, surname]) => {
    const person = newEntity("person");
    person.id = id;
    person.title = `${given} ${surname}`;
    person.data.names[0] = { ...person.data.names[0], given, surname };
    return person;
  });
  const older = newEntity("family");
  older.id = "f1";
  older.title = "Leone Belli · Ada Valdieri";
  older.data.members = [
    { personId: "p1", role: "partner", relationship: "unknown" },
    { personId: "p0", role: "partner", relationship: "unknown" },
    { personId: "p2", role: "child", relationship: "biological" },
  ];
  const younger = newEntity("family");
  younger.id = "f2";
  younger.title = "Elio Mari · Bianca Belli";
  younger.data.members = [
    { personId: "p3", role: "partner", relationship: "unknown" },
    { personId: "p2", role: "partner", relationship: "unknown" },
    { personId: "p4", role: "child", relationship: "adoptive" },
    { personId: "p5", role: "child", relationship: "biological" },
  ];
  const birth = newEntity("event", "p2");
  birth.id = "bianca-birth";
  birth.data.date = "BET 1911 AND 1913";
  birth.data.placeText = "Orvieto, Terni, Italia";
  const demo = [...people, older, younger, birth];
  const blankMedia = newEntity("media");
  await page.addInitScript(
    ({ demo, blankMedia }) => {
      let path = "";
      let rows: Entity[] = [];
      let prior: Entity[] | undefined;
      let undone: Entity[] | undefined;
      const commit = (next: Entity[]) => {
        prior = structuredClone(rows);
        rows = next;
        undone = undefined;
      };
      const summary = (): Summary => ({
        name:
          path
            .split("/")
            .at(-1)
            ?.replace(/\.oftree$/, "") ?? "Valdieri",
        path,
        counts: Object.fromEntries(
          [...new Set(rows.map((row) => row.kind))].map((kind) => [
            kind,
            rows.filter((row) => row.kind === kind).length,
          ]),
        ),
        canUndo: Boolean(prior),
        canRedo: Boolean(undone),
        backupWarning: null,
      });
      const graph = (data: Entity[], focus: string) => {
        const people = data.filter((row) => row.kind === "person");
        if (!people.length) return null;
        const root =
          people.find((person) => person.id === focus) ??
          people.find((person) => person.id === "p2") ??
          people[0];
        return {
          focusId: root.id,
          people,
          families: data.filter((row) => row.kind === "family"),
          truncated: false,
          sampleEvents: data.filter((row) => row.kind === "event"),
          details: { p2: { birth: "BET 1911 AND 1913", death: "" } },
        };
      };
      const native = {
        metadata: { currentWindow: { label: "main" } },
        async invoke(cmd: string, args: { request?: Record<string, unknown> }) {
          if (cmd === "plugin:dialog|save") return "/test/Valdieri.oftree";
          if (cmd === "plugin:dialog|open") return "/test/album.png";
          if (cmd.startsWith("plugin:window|")) return null;
          const request = args.request ?? {};
          switch (request.op) {
            case "create":
            case "open":
              path = String(request.path);
              return summary();
            case "summary":
              return summary();
            case "birthPlaces":
              return [
                {
                  id: "",
                  name: "Orvieto, Terni, Italia",
                  latitude: 42.7186,
                  longitude: 12.1107,
                  count: 2,
                },
              ];
            case "sampleGraph":
              return graph(demo, String(request.focus));
            case "familyGraph":
              return graph(rows, String(request.focus));
            case "convert":
              path = String(request.path);
              commit(demo);
              return {
                summary: summary(),
                report: {
                  version: "7.0",
                  people: 6,
                  families: 2,
                  records: 8,
                  warnings: [],
                },
              };
            case "bookIndex":
              return rows
                .filter((r) => r.kind === "person")
                .sort((a, b) => a.id.localeCompare(b.id))
                .map((r) => ({ name: r.title, id: r.id, birth: null }));
            case "article": {
              const person = rows.find((r) => r.id === request.id);
              return {
                person,
                lead: " (Orvieto, tra 1911 e 1913).",
                draft:
                  "Tra i figli di Bianca Belli si annoverano Teresa Mari, Celeste Mari.",
                portrait: null,
                parents: person?.id === "p2" ? ["p0", "p1"] : [],
                partners: [],
                children: [],
                events: [],
                documents: [],
              };
            }
            case "importSample":
              commit(demo);
              return {
                version: "7.0",
                people: 6,
                families: 2,
                records: 8,
                warnings: [],
              };
            case "list": {
              const query = request.query as {
                search?: string;
                offset?: number;
                limit?: number;
                filter?: string;
              };
              const list = rows.filter(
                (row) =>
                  row.kind === request.kind &&
                  row.title
                    .toLowerCase()
                    .includes(query.search?.toLowerCase() ?? "") &&
                  (query.filter === "living" ? row.data.living : true),
              );
              const offset = query.offset ?? 0;
              return {
                rows: list.slice(offset, offset + (query.limit ?? 80)),
                total: list.length,
              };
            }
            case "get":
              return rows.find((row) => row.id === request.id) ?? null;
            case "related":
              return rows.filter(
                (row) =>
                  row.data.ownerId === request.id ||
                  row.data.members.some(
                    (member) => member.personId === request.id,
                  ),
              );
            case "save": {
              const entity = structuredClone(request.entity as Entity);
              entity.id ||= crypto.randomUUID();
              if (entity.kind === "person") {
                entity.title = entity.data.names.map((name) =>
                  [name.given, name.surname].filter(Boolean).join(" "),
                )[0];
              }
              commit([...rows.filter((row) => row.id !== entity.id), entity]);
              return entity;
            }
            case "attach": {
              const entity = structuredClone(blankMedia);
              entity.id = "m1";
              entity.title = "album.png";
              entity.data.ownerId = String(request.ownerId);
              entity.data.fileName = "album.png";
              entity.data.storedFile = "blob.png";
              commit([...rows, entity]);
              return entity;
            }
            case "preview":
              return "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
            case "history":
              if (request.redo && undone) {
                prior = rows;
                rows = undone;
                undone = undefined;
              }
              if (!request.redo && prior) {
                undone = rows;
                rows = prior;
                prior = undefined;
              }
              return summary();
            default:
              return null;
          }
        },
      };
      Object.assign(window, { isTauri: true, __TAURI_INTERNALS__: native });
    },
    { demo, blankMedia },
  );
}

test("creates a person, family and attachment and replays the last change", async ({
  page,
}) => {
  await mockDesktop(page);
  await page.goto("/");
  await page.getByRole("button", { name: "New tree", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Valdieri" })).toBeVisible();
  await page.getByRole("button", { name: "Add person" }).first().click();
  await page.getByLabel("Given name").fill("Ada");
  await page.getByLabel("Surname").fill("Valdieri");
  await page.getByLabel("Living", { exact: true }).check();
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "Ada Valdieri" }),
  ).toBeVisible();

  await page
    .getByRole("navigation")
    .getByRole("button", { name: "Families", exact: true })
    .click();
  await page.getByRole("button", { name: "Add family" }).click();
  await page.getByLabel("Title").fill("Valdieri");
  await page.getByRole("button", { name: "Add member" }).click();
  await page.getByRole("button", { name: "Select a record" }).click();
  await page
    .getByRole("dialog", { name: "Select a record" })
    .getByRole("button", { name: "Ada Valdieri" })
    .click();
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Members" })).toBeVisible();
  await page.getByRole("button", { name: "Ada Valdieri Partner" }).click();

  await page
    .getByRole("complementary", { name: "Inspector" })
    .getByRole("button", { name: "Media", exact: true })
    .click();
  await page
    .getByRole("complementary", { name: "Inspector" })
    .getByRole("button", { name: "Add", exact: true })
    .click();
  await page.getByRole("button", { name: "album.png Media" }).click();
  await expect(page.getByRole("img", { name: "album.png" })).toBeVisible();

  await page.getByRole("button", { name: "Undo last change" }).click();
  await expect(page.getByText("No records yet.")).toBeVisible();
  await page.getByRole("button", { name: "Redo last change" }).click();
  await expect(
    page.getByRole("button", { name: "album.png album.png" }),
  ).toBeVisible();
});

test("shows an import report and supports search and high contrast", async ({
  page,
}) => {
  await mockDesktop(page);
  await page.goto("/");
  await page.getByRole("button", { name: "Create sample tree" }).click();
  await expect(
    page.getByRole("dialog", { name: "Import complete" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Done" }).click();
  await page
    .getByRole("navigation")
    .getByRole("button", { name: "People", exact: true })
    .click();
  await page.getByRole("button", { name: /Ada Valdieri/ }).click();
  await expect(
    page.getByRole("heading", { name: "Ada Valdieri" }),
  ).toBeVisible();
  if (process.env.OFT_SCREENSHOT)
    await page.screenshot({ path: process.env.OFT_SCREENSHOT });
  const search = page.getByRole("textbox", { name: "Search People…" });
  await search.fill("nobody");
  await expect(page.getByText("No results match your search.")).toBeVisible();
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByLabel("Theme").selectOption("contrast");
  await expect(page.locator("html")).toHaveAttribute("data-theme", "contrast");
});

test("opens on an interactive tree and recenters, pans, and zooms", async ({
  page,
}) => {
  await mockDesktop(page);
  await page.goto("/");
  const chart = page.getByRole("group", { name: "Family tree" });
  const root = chart.getByRole("button", { name: "Bianca Belli" });
  await expect(root).toHaveAttribute("aria-pressed", "true");
  await expect(
    chart.getByRole("button", { name: "Teresa Mari" }),
  ).toBeVisible();

  await expect(page).toHaveTitle("Adelasia");
  const sampleInspector = page.getByRole("complementary", {
    name: "Inspector",
  });
  await expect(
    sampleInspector.getByRole("heading", { name: "Bianca Belli", exact: true }),
  ).toBeVisible();
  await expect(
    sampleInspector.getByText("BET 1911 AND 1913", { exact: false }),
  ).toBeVisible();
  const toggle = page.getByRole("button", { name: "Inspector", exact: true });
  await toggle.click();
  await expect(sampleInspector).toHaveCount(0);
  await toggle.click();
  await expect(
    sampleInspector.getByRole("heading", { name: "Bianca Belli", exact: true }),
  ).toBeVisible();

  const zoom = page.getByLabel("Zoom", { exact: true });
  const originalZoom = await zoom.textContent();
  await page.getByRole("button", { name: "Zoom in" }).click();
  await expect(zoom).not.toHaveText(originalZoom ?? "");
  await page.getByRole("button", { name: "Fit tree" }).click();
  await expect(zoom).toHaveText(originalZoom ?? "");

  const before = await root.boundingBox();
  const bounds = await chart.boundingBox();
  if (!bounds || !before)
    throw new Error("The tree diagram is outside the viewport");
  await page.mouse.move(bounds.x + 14, bounds.y + 14);
  await page.mouse.down();
  await page.mouse.move(bounds.x + 55, bounds.y + 33, { steps: 4 });
  await page.mouse.up();
  const after = await root.boundingBox();
  expect(after?.x).toBeGreaterThan(before.x + 20);
  await page.getByRole("button", { name: "Fit tree" }).click();

  await chart.getByRole("button", { name: "Ada Valdieri" }).click();
  await expect(
    chart.getByRole("button", { name: "Ada Valdieri" }),
  ).toHaveAttribute("aria-pressed", "true");
  await page.getByRole("button", { name: "Create sample tree" }).click();
  await page
    .getByRole("dialog", { name: "Import complete" })
    .getByRole("button", { name: "Done" })
    .click();
  await chart.getByRole("button", { name: "Teresa Mari" }).click();
  const inspector = page.getByRole("complementary", { name: "Inspector" });
  await expect(
    inspector.getByRole("heading", { name: "Teresa Mari" }),
  ).toBeVisible();
  await inspector.getByRole("button", { name: "Edit", exact: true }).click();
  const sheet = page.getByRole("dialog", { name: "Edit · Person" });
  await expect(sheet).toHaveClass("modal modal-sheet");
  await sheet.getByLabel("Given name").fill("Teresina");
  await sheet.getByRole("button", { name: "Save", exact: true }).click();
  await expect(
    inspector.getByRole("heading", { name: "Teresina Mari" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Find a person" }).click();
  await page
    .getByRole("dialog", { name: "Select a record" })
    .getByRole("button", { name: "Leone Belli" })
    .click();
  await expect(
    chart.getByRole("button", { name: "Leone Belli", exact: true }),
  ).toHaveAttribute("aria-pressed", "true");

  if (process.env.OFT_TREE_SCREENSHOT) {
    await page.evaluate(() => localStorage.setItem("locale", "it"));
    await page.reload();
    await expect(
      page.getByRole("heading", { name: "Famiglia Valdieri" }),
    ).toBeVisible();
    await expect(
      page.getByRole("button", { name: "Bianca Belli", exact: true }),
    ).toHaveAttribute("aria-pressed", "true");
    await page.screenshot({ path: process.env.OFT_TREE_SCREENSHOT });
  }
});

test("opens a full person profile, asks before loading the birth map, and shows About", async ({
  page,
}) => {
  await mockDesktop(page);
  const externalRequests: URL[] = [];
  await page.route("https://www.openstreetmap.org/**", async (route) => {
    externalRequests.push(new URL(route.request().url()));
    await route.fulfill({
      contentType: "text/html",
      body: "<p>OpenStreetMap test endpoint</p>",
    });
  });
  await page.goto("/");
  await page.getByRole("button", { name: "About Adelasia" }).click();
  const about = page.getByRole("dialog", { name: "About Adelasia" });
  await expect(about.getByText("Version 1.0.1")).toBeVisible();
  await about
    .getByRole("button", { name: "Close", exact: true })
    .last()
    .click();

  await page.getByRole("button", { name: "Create sample tree" }).click();
  await page.getByRole("button", { name: "Done" }).click();
  await page
    .getByRole("group", { name: "Family tree" })
    .getByRole("button", { name: "Bianca Belli", exact: true })
    .click();
  await page.getByRole("button", { name: "Open profile" }).click();
  await expect(
    page.getByRole("heading", { name: "Bianca Belli", exact: true, level: 1 }),
  ).toBeVisible();
  await expect(
    page
      .getByRole("navigation", { name: "Relatives" })
      .getByRole("button", { name: "Parent Leone Belli" }),
  ).toBeVisible();
  if (process.env.OFT_SCREENSHOT) {
    await page.screenshot({ path: process.env.OFT_SCREENSHOT });
  }
  await page
    .getByRole("button", { name: "Show birthplace", exact: true })
    .click();
  await expect(
    page.getByRole("heading", { name: "Orvieto, Terni, Italia" }),
  ).toBeVisible();
  expect(externalRequests).toHaveLength(0);
  await page.getByRole("button", { name: "Load online map" }).click();
  await expect(
    page.frameLocator("iframe").getByText("OpenStreetMap test endpoint"),
  ).toBeVisible();
  expect(externalRequests[0].searchParams.get("marker")).toBe(
    "42.7186,12.1107",
  );
  expect(externalRequests[0].toString()).not.toContain("Bianca");
  await page.getByRole("button", { name: "Disconnect map" }).click();
  await expect(page.locator("iframe")).toHaveCount(0);
});

test("converts a GEDCOM and navigates the Wiki and family book", async ({
  page,
}) => {
  await mockDesktop(page);
  await page.goto("/");
  const button = (name: string) =>
    page.getByRole("button", { name, exact: true });
  await button("Import GEDCOM").click();
  await button("Done").click();
  await page
    .getByRole("group", { name: "Family tree" })
    .getByRole("button", { name: "Bianca Belli", exact: true })
    .click();
  await button("AdelasiaWiki").click();
  const article = page.getByRole("article");
  await expect(
    article.getByRole("heading", { name: "Bianca Belli" }),
  ).toBeVisible();
  await button("Edit article").click();
  await page.getByLabel("Occupation").fill("scrittrice");
  await page
    .getByLabel("Biography", { exact: true })
    .fill(
      "== Studi ==\nFiglia di [[Ada Valdieri|Ada]] e [[Leone Belli]], frequentò la scuola di Orvieto.\n\n== Famiglia ==",
    );
  await button("Append local draft").click();
  await button("Save").click();
  await expect(
    article.getByText(
      "Tra i figli di Bianca Belli si annoverano Teresa Mari, Celeste Mari.",
    ),
  ).toBeVisible();
  await button("Undo last change").click();
  await expect(
    article.getByText(
      "Tra i figli di Bianca Belli si annoverano Teresa Mari, Celeste Mari.",
    ),
  ).toHaveCount(0);
  await button("Redo last change").click();
  await expect(
    article.getByText(
      "Tra i figli di Bianca Belli si annoverano Teresa Mari, Celeste Mari.",
    ),
  ).toBeVisible();
  if (process.env.OFT_WIKI_SCREENSHOT)
    await page.screenshot({ path: process.env.OFT_WIKI_SCREENSHOT });
  await article.getByRole("button", { name: "Ada", exact: true }).click();
  await expect(
    article.getByRole("heading", { name: "Ada Valdieri" }),
  ).toBeVisible();
  await button("Family book").click();
  await page.getByLabel("Book title").fill("Famiglia Valdieri");
  await button("Generate book").click();
  await page.getByRole("searchbox").fill("Bianca");
  await button("Bianca Belli").click();
  await expect(article.getByRole("heading", { name: "Studi" })).toBeVisible();
  await button("Next page").click();
  await expect(
    article.getByRole("heading", { name: "Elio Mari" }),
  ).toBeVisible();
  await button("Previous page").click();
  await expect(
    article.getByText(
      "Tra i figli di Bianca Belli si annoverano Teresa Mari, Celeste Mari.",
    ),
  ).toBeVisible();
  await button("Export HTML").click();
  await expect(page.getByText("File exported")).toBeVisible();
});
