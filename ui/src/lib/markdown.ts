// Rich text ↔ Markdown (design §7, spike S3).
//
// The editor is TipTap (ProseMirror). Text is stored as Markdown with three
// extensions, which the player filter in mantel-core also reads:
//
//   [[<entity id>|Name]]              a link to an entity (shows its current name)
//   :::secret … :::                   a passage only the GM sees
//   :::known-to <pc id> <pc id> … ::: a passage only those characters see
//   :::callout <variant> … :::        a boxed passage (read-aloud, gm-note, rumour)
//   ![alt](asset:<name>)              an image from the campaign's assets
//
// Outer fenced blocks get more colons than the blocks inside them, so nesting
// is unambiguous for Markdown parsers and for the filter.

import { Node, getSchema, mergeAttributes, type AnyExtension } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import type { Node as PMNode, Schema } from "@tiptap/pm/model";
import MarkdownIt, { type MarkdownIt as MarkdownItInstance, type StateInline } from "markdown-it";
import container from "markdown-it-container";
import { MarkdownParser, MarkdownSerializer, defaultMarkdownSerializer, type MarkdownSerializerState } from "prosemirror-markdown";


export const CALLOUTS = ["read-aloud", "gm-note", "rumour"] as const;

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

export const EntityLink = Node.create({
  name: "entityLink",
  group: "inline",
  inline: true,
  atom: true,
  selectable: true,
  addAttributes() {
    return { id: { default: null }, label: { default: "" } };
  },
  parseHTML() {
    return [{ tag: "a[data-entity]", getAttrs: (el) => ({ id: el.getAttribute("data-entity"), label: el.textContent }) }];
  },
  renderHTML({ node, HTMLAttributes }) {
    return ["a", mergeAttributes(HTMLAttributes, { "data-entity": node.attrs.id, class: "entity-link" }), node.attrs.label];
  },
});

/** Where the editor loads an asset from (set by the app; plain in tests). */
let imageSrc = (name: string) => name;
export function setImageSource(f: (name: string) => string) {
  imageSrc = f;
}

const ASSET = /^[0-9a-f]{32}\.[a-z0-9]+$/;

/** An image from the campaign's assets, by asset name. */
export const AssetImage = Node.create({
  name: "image",
  group: "inline",
  inline: true,
  atom: true,
  draggable: true,
  addAttributes() {
    return { name: { default: null }, alt: { default: "" } };
  },
  parseHTML() {
    return [{ tag: "img[data-asset]", getAttrs: (el) => ({ name: el.getAttribute("data-asset"), alt: el.getAttribute("alt") ?? "" }) }];
  },
  renderHTML({ node, HTMLAttributes }) {
    const name = node.attrs.name as string | null;
    return ["img", mergeAttributes(HTMLAttributes, { "data-asset": name, alt: node.attrs.alt, src: name && ASSET.test(name) ? imageSrc(name) : "", class: "asset-image" })];
  },
});

export const Secret = Node.create({
  name: "secret",
  group: "block",
  content: "block+",
  defining: true,
  addAttributes() {
    // null: GM only. A list of PC ids: known to those characters.
    return { to: { default: null } };
  },
  parseHTML() {
    return [{ tag: "div[data-secret]", getAttrs: (el) => ({ to: el.getAttribute("data-to")?.split(" ").filter(Boolean) ?? null }) }];
  },
  renderHTML({ node, HTMLAttributes }) {
    const to = node.attrs.to as string[] | null;
    return ["div", mergeAttributes(HTMLAttributes, { "data-secret": "", "data-to": to?.join(" ") ?? null, class: "secret" }), 0];
  },
});

export const Callout = Node.create({
  name: "callout",
  group: "block",
  content: "block+",
  defining: true,
  addAttributes() {
    return { variant: { default: "read-aloud" } };
  },
  parseHTML() {
    return [{ tag: "div[data-callout]", getAttrs: (el) => ({ variant: el.getAttribute("data-callout") }) }];
  },
  renderHTML({ node, HTMLAttributes }) {
    return ["div", mergeAttributes(HTMLAttributes, { "data-callout": node.attrs.variant, class: `callout ${node.attrs.variant}` }), 0];
  },
});

/** The editor's extensions. The schema for Markdown conversion comes from the same list. */
export function extensions(): AnyExtension[] {
  return [StarterKit.configure({ underline: false }), EntityLink, AssetImage, Secret, Callout];
}

let cachedSchema: Schema | null = null;
export function schema(): Schema {
  return (cachedSchema ??= getSchema(extensions()));
}

// ---- Parsing ------------------------------------------------------------------

function entityLinkRule(state: StateInline, silent: boolean): boolean {
  const src = state.src.slice(state.pos);
  const m = /^\[\[([^|\]\n]+)\|([^\]\n]*)\]\]/.exec(src);
  if (!m || !UUID.test(m[1]!)) return false;
  if (!silent) {
    const tok = state.push("entity_link", "", 0);
    tok.meta = { id: m[1], label: m[2] };
  }
  state.pos += m[0].length;
  return true;
}

function markdownIt(): MarkdownItInstance {
  const md = new MarkdownIt("default", { html: false, linkify: false, typographer: false });
  md.disable(["table"]); // not in the editor yet
  md.inline.ruler.before("link", "entity_link", entityLinkRule);
  for (const name of ["secret", "known-to", "callout"]) {
    md.use(container, name, { validate: (params: string) => params.trim().split(/\s+/)[0] === name });
  }
  return md;
}

const params = (info: string) => info.trim().split(/\s+/).slice(1);

let cachedParser: MarkdownParser | null = null;
function parser(): MarkdownParser {
  return (cachedParser ??= new MarkdownParser(schema(), markdownIt(), {
    blockquote: { block: "blockquote" },
    paragraph: { block: "paragraph" },
    list_item: { block: "listItem" },
    bullet_list: { block: "bulletList" },
    ordered_list: { block: "orderedList", getAttrs: (tok) => ({ start: Number(tok.attrGet("start")) || 1 }) },
    heading: { block: "heading", getAttrs: (tok) => ({ level: Number(tok.tag.slice(1)) }) },
    code_block: { block: "codeBlock", noCloseToken: true },
    fence: { block: "codeBlock", getAttrs: (tok) => ({ language: tok.info.trim() || null }), noCloseToken: true },
    hr: { node: "horizontalRule" },
    hardbreak: { node: "hardBreak" },
    em: { mark: "italic" },
    strong: { mark: "bold" },
    s: { mark: "strike" },
    link: { mark: "link", getAttrs: (tok) => ({ href: tok.attrGet("href"), title: tok.attrGet("title") || null }) },
    code_inline: { mark: "code", noCloseToken: true },
    image: {
      node: "image",
      getAttrs: (tok) => {
        const src = String(tok.attrGet("src") ?? "");
        return { name: src.startsWith("asset:") ? src.slice(6) : null, alt: tok.children?.map((c) => c.content).join("") ?? "" };
      },
    },
    entity_link: { node: "entityLink", getAttrs: (tok) => ({ id: tok.meta?.id, label: tok.meta?.label ?? "" }) },
    container_secret: { block: "secret", getAttrs: () => ({ to: null }) },
    "container_known-to": { block: "secret", getAttrs: (tok) => ({ to: params(tok.info).filter((s) => UUID.test(s)) }) },
    container_callout: {
      block: "callout",
      getAttrs: (tok) => {
        const v = params(tok.info)[0] ?? "read-aloud";
        return { variant: (CALLOUTS as readonly string[]).includes(v) ? v : "read-aloud" };
      },
    },
  }));
}

/** Markdown → editor document. */
export function parseMarkdown(md: string): PMNode {
  return parser().parse(md);
}

// ---- Serialising --------------------------------------------------------------

/** How many fenced blocks are nested inside `node` (0 if none). */
function fenceDepth(node: PMNode): number {
  let d = 0;
  node.forEach((child) => {
    const inner = fenceDepth(child) + (child.type.name === "secret" || child.type.name === "callout" ? 1 : 0);
    d = Math.max(d, inner);
  });
  return d;
}

function fenced(open: (node: PMNode) => string) {
  return (state: MarkdownSerializerState, node: PMNode) => {
    const colons = ":".repeat(3 + fenceDepth(node));
    state.write(`${colons}${open(node)}\n`);
    state.renderContent(node);
    // Close the last inner block with one newline, not a blank line. flushClose
    // is part of prosemirror-markdown but missing from its type declarations.
    (state as unknown as { flushClose(size: number): void }).flushClose(1);
    state.write(colons);
    state.closeBlock(node);
  };
}

const d = defaultMarkdownSerializer;
const serializer = new MarkdownSerializer(
  {
    doc: (state, node) => state.renderContent(node),
    paragraph: d.nodes.paragraph!,
    text: d.nodes.text!,
    heading: d.nodes.heading!,
    blockquote: d.nodes.blockquote!,
    codeBlock: (state, node) => {
      // The default reads `params`; TipTap calls it `language`.
      const fence = node.textContent.match(/`{3,}/gm) ? "~~~~" : "```";
      state.write(fence + (node.attrs.language ?? "") + "\n");
      state.text(node.textContent, false);
      state.ensureNewLine();
      state.write(fence);
      state.closeBlock(node);
    },
    horizontalRule: d.nodes.horizontal_rule!,
    bulletList: d.nodes.bullet_list!,
    orderedList: (state, node) => {
      const start = node.attrs.start ?? 1;
      const maxW = String(start + node.childCount - 1).length;
      const space = state.repeat(" ", maxW + 2);
      state.renderList(node, space, (i) => {
        const n = String(start + i);
        return state.repeat(" ", maxW - n.length) + n + ". ";
      });
    },
    listItem: d.nodes.list_item!,
    hardBreak: d.nodes.hard_break!,
    image: (state, node) => {
      const alt = String(node.attrs.alt ?? "").replace(/[[\]\n]/g, " ");
      if (node.attrs.name) state.write(`![${alt}](asset:${node.attrs.name})`);
    },
    entityLink: (state, node) => {
      const label = String(node.attrs.label ?? "").replace(/[\]|\n]/g, " ");
      state.write(`[[${node.attrs.id}|${label}]]`);
    },
    secret: fenced((node) => {
      const to = node.attrs.to as string[] | null;
      return to ? `known-to ${to.join(" ")}` : "secret";
    }),
    callout: fenced((node) => `callout ${node.attrs.variant}`),
  },
  {
    italic: d.marks.em!,
    bold: d.marks.strong!,
    strike: { open: "~~", close: "~~", mixable: true, expelEnclosingWhitespace: true },
    code: d.marks.code!,
    link: d.marks.link!,
  },
);

/** Editor document → Markdown. */
export function toMarkdown(doc: PMNode): string {
  // An empty last paragraph (where the caret was) leaves trailing blank lines.
  return serializer.serialize(doc, { tightLists: true }).replace(/\s+$/, "");
}
