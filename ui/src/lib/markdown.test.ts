// Spike S3: rich text round-trips through Markdown without losing anything.
import { describe, expect, it } from "vitest";
import { parseMarkdown, toMarkdown } from "./markdown";

const PC = "6f1c2a8e-3b4d-4e5f-8a9b-0c1d2e3f4a5b";
const NPC = "0b7e6c5d-4a3b-4c2d-9e1f-a0b1c2d3e4f5";

const fixtures: Record<string, string> = {
  basics: `# Greywatch

A **border fort** on the *Thornmarch* road, with ~~three~~ two gates and \`portcullis\` notes.

## History

1. Founded by the margrave
2. Burned in the war

- Barracks
- Chapel
  - Crypt

> "Nobody leaves after dark."

---

See [the old map](https://example.com/map "Old map").`,

  links: `The fort is held by [[${NPC}|Margrave Oskar]], who answers to nobody.`,

  secrets: `Public line.

:::secret
The margrave pays the raiders.
:::

:::known-to ${PC}
You saw him at the shrine.
:::`,

  nested: `::::callout read-aloud
The gate groans open.

:::secret
The third flagstone is trapped.
:::

Torchlight flickers.
::::`,

  deeper: `:::::secret
Top secret.

::::callout gm-note
Remember the trap.

:::known-to ${PC}
Only Mira knows the password.
:::
::::
:::::`,

  code: "Text before.\n\n```text\n:::secret\nnot a real secret\n:::\n```",
};

describe("Markdown round trip", () => {
  for (const [name, md] of Object.entries(fixtures)) {
    it(`${name}: parse → serialise → parse gives the same document, and serialising is stable`, () => {
      const doc1 = parseMarkdown(md);
      const md2 = toMarkdown(doc1);
      const doc2 = parseMarkdown(md2);
      expect(doc2.toJSON()).toEqual(doc1.toJSON());
      expect(toMarkdown(doc2)).toBe(md2);
    });
  }

  it("keeps entity links as nodes with their id", () => {
    const doc = parseMarkdown(fixtures.links!);
    const links: unknown[] = [];
    doc.descendants((n) => {
      if (n.type.name === "entityLink") links.push(n.attrs);
    });
    expect(links).toEqual([{ id: NPC, label: "Margrave Oskar" }]);
  });

  it("reads secret, known-to and callout blocks", () => {
    const doc = parseMarkdown(fixtures.deeper!);
    const kinds: string[] = [];
    doc.descendants((n) => {
      if (["secret", "callout"].includes(n.type.name)) kinds.push(`${n.type.name}:${JSON.stringify(n.attrs)}`);
    });
    expect(kinds).toEqual([`secret:{"to":null}`, `callout:{"variant":"gm-note"}`, `secret:{"to":["${PC}"]}`]);
  });

  it("writes outer fences longer than inner ones", () => {
    const md = toMarkdown(parseMarkdown(fixtures.deeper!));
    expect(md.split("\n").filter((l) => /^:{3,}/.test(l))).toEqual([
      ":::::secret",
      "::::callout gm-note",
      `:::known-to ${PC}`,
      ":::",
      "::::",
      ":::::",
    ]);
  });

  it("doesn't read fences inside code blocks", () => {
    const doc = parseMarkdown(fixtures.code!);
    let secrets = 0;
    doc.descendants((n) => {
      if (n.type.name === "secret") secrets++;
    });
    expect(secrets).toBe(0);
  });

  it("keeps images from the assets", () => {
    const name = "0123456789abcdef0123456789abcdef.png";
    const md = `The gate:\n\n![Iron gate](asset:${name})`;
    const doc = parseMarkdown(md);
    let found: { name: string; alt: string } | null = null;
    doc.descendants((n) => {
      if (n.type.name === "image") found = n.attrs as { name: string; alt: string };
    });
    expect(found).toEqual({ name, alt: "Iron gate" });
    expect(toMarkdown(doc)).toBe(md);
  });

  it("drops images that aren't assets", () => {
    expect(toMarkdown(parseMarkdown("![x](https://example.com/a.png)"))).toBe("");
  });

  it("treats a bad entity link as text", () => {
    const doc = parseMarkdown("See [[not-an-id|Someone]].");
    expect(doc.textContent).toBe("See [[not-an-id|Someone]].");
  });
});
