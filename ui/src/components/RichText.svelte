<script lang="ts">
  import { Editor } from "@tiptap/core";
  import type { Transaction } from "@tiptap/pm/state";
  import { Placeholder } from "@tiptap/extensions";
  import { onDestroy, onMount } from "svelte";
  import { assetUrl, type Command, type Id, type Link } from "../lib/api";
  import { t } from "../lib/i18n";
  import { extensions, parseMarkdown, setImageSource, toMarkdown } from "../lib/markdown";
  import { app } from "../lib/state.svelte";
  import EntityPicker, { type Pick } from "./EntityPicker.svelte";
  import Icon from "./Icon.svelte";

  /**
   * The rich text editor for an entity's description (design §7). Saves as
   * Markdown a second after typing stops (and when leaving the editor); saves
   * of one burst of writing merge into one undo step. Entity links in the text
   * are kept as *mentions* links so they show up as backlinks.
   */
  let { entityId, body, links }: { entityId: Id; body: string; links: Link[] } = $props();

  let element = $state<HTMLElement | null>(null);
  let wrap = $state<HTMLElement | null>(null);
  let editor = $state<Editor | null>(null);
  /** Bumped on every editor transaction so the toolbar re-reads active marks. */
  let tick = $state(0);
  /** The Markdown last saved or loaded: what the database has. */
  let saved = "";
  let timer: ReturnType<typeof setTimeout> | undefined;

  /** Show entities' current names in links (the text keeps the name it was saved with). */
  function freshLabels(md: string): string {
    return md.replace(/\[\[([0-9a-f-]{36})\|([^\]\n]*)\]\]/gi, (m, id: string) => {
      const e = app.entities.get(id);
      return e ? `[[${id}|${e.name.replace(/[\]|\n]/g, " ")}]]` : m;
    });
  }

  setImageSource(assetUrl);

  /** Put images (by asset name) into the text at a position, or at the cursor. */
  function insertImages(names: { name: string; alt: string }[], pos?: number) {
    if (!editor || !names.length) return;
    const content = names.map((n) => ({ type: "image", attrs: { name: n.name, alt: n.alt } }));
    const chain = editor.chain().focus();
    (pos === undefined ? chain : chain.setTextSelection(pos)).insertContent(content).run();
  }

  async function chooseImage() {
    const added = await app.chooseImages(true);
    insertImages(added.map((a) => ({ name: a.name, alt: a.original.replace(/\.[^.]+$/, "") })));
  }

  /** Image files dropped on the editor (sent by the app's drop handler). */
  async function dropped(e: Event) {
    const { paths, x, y } = (e as CustomEvent<{ paths: string[]; x: number; y: number }>).detail;
    e.preventDefault();
    const pos = editor?.view.posAtCoords({ left: x, top: y })?.pos;
    const added = await app.importImages(paths);
    insertImages(added.map((a) => ({ name: a.name, alt: a.original.replace(/\.[^.]+$/, "") })), pos);
  }

  onMount(() => {
    wrap?.addEventListener("mantel-drop", dropped);
    saved = body;
    editor = new Editor({
      element: element!,
      extensions: [...extensions(), Placeholder.configure({ placeholder: t("editor.placeholder") })],
      content: parseMarkdown(freshLabels(body)).toJSON(),
      editorProps: {
        attributes: { "aria-label": t("inspector.body"), class: "prose" },
        handleClickOn(_view, _pos, node, _nodePos, event) {
          if (node.type.name === "entityLink" && (event.ctrlKey || event.metaKey || event.detail === 2)) {
            app.select(node.attrs.id as Id);
            return true;
          }
          return false;
        },
      },
      // Deferred: focus changes can dispatch transactions while Svelte is mid-update.
      onTransaction: () => queueMicrotask(() => tick++),
      onUpdate: ({ transaction }) => {
        watchForLinkTrigger(transaction);
        clearTimeout(timer);
        timer = setTimeout(save, 1000);
      },
      onBlur: () => {
        clearTimeout(timer);
        void save();
      },
    });
  });

  onDestroy(() => {
    clearTimeout(timer);
    void save();
    editor?.destroy();
  });

  // Text changed elsewhere (undo, redo, a restore): show it, unless the user is mid-edit here.
  $effect(() => {
    const incoming = body;
    if (!editor || incoming === saved) return;
    if (editor.isFocused && toMarkdown(editor.state.doc) !== saved) return;
    saved = incoming;
    editor.commands.setContent(parseMarkdown(freshLabels(incoming)).toJSON(), { emitUpdate: false });
  });

  async function save() {
    if (!editor || editor.isDestroyed) return;
    const md = toMarkdown(editor.state.doc);
    if (md === saved) return;
    saved = md;
    // Keep "mentions" links in step with the links in the text.
    const inText = new Set<Id>();
    editor.state.doc.descendants((n) => {
      if (n.type.name === "entityLink" && n.attrs.id !== entityId && app.entities.has(n.attrs.id)) inText.add(n.attrs.id as Id);
    });
    const existing = links.filter((l) => l.type === "mentions" && l.from === entityId);
    const commands: Command[] = [{ cmd: "update_entity", id: entityId, patch: { body: md } }];
    for (const l of existing) if (!inText.has(l.to)) commands.push({ cmd: "delete_link", id: l.id });
    for (const id of inText) {
      if (existing.some((l) => l.to === id)) continue;
      commands.push({
        cmd: "put_link",
        link: { id: crypto.randomUUID(), from: entityId, to: id, type: "mentions", strength: null, valid: {}, visibility: { level: "gm_only" }, note: "" },
      });
    }
    const name = app.entities.get(entityId)?.name ?? "";
    const cmd: Command = commands.length === 1 ? commands[0]! : { cmd: "batch", commands };
    await app.run(t("label.edit", { field: t("inspector.body"), name }), cmd, `text:${entityId}`);
  }

  // ---- Linking to entities ---------------------------------------------------------

  let picker = $state<{ from: number; to: number; x: number; y: number } | null>(null);

  /**
   * Typing `@` (at the start of a word) or `[[` opens the entity picker. Checked
   * on each change rather than on key presses, so it works however text
   * arrives (keyboard, IME, dictation). Pasted text never triggers it.
   */
  function watchForLinkTrigger(tr: Transaction) {
    if (!editor || tr.getMeta("paste") || tr.getMeta("uiEvent") === "paste") return;
    const { selection, doc } = tr;
    // A short insertion (typing, even fast) ending at the cursor; not a deletion or a paste.
    const grew = doc.content.size - tr.before.content.size;
    if (!selection.empty || grew < 1 || grew > 8) return;
    const pos = selection.from;
    const before = doc.textBetween(Math.max(0, pos - 3), pos, "\n", "\n");
    if (before.endsWith("[[")) openPicker(pos - 2, pos);
    else if (before.endsWith("@") && (before.length < 2 || /\s/.test(before[before.length - 2]!))) openPicker(pos - 1, pos);
  }

  function openPicker(from: number, to: number) {
    if (!editor || !wrap) return;
    const c = editor.view.coordsAtPos(from);
    const box = wrap.getBoundingClientRect();
    picker = { from, to, x: Math.max(0, Math.min(c.left - box.left, box.width - 240)), y: c.bottom - box.top + 4 };
  }

  function closePicker() {
    picker = null;
    editor?.commands.focus();
  }

  async function picked(p: Pick) {
    if (!editor || !picker) return;
    const { from, to } = picker;
    let id: Id;
    let label: string;
    if ("id" in p) {
      id = p.id;
      label = app.entities.get(p.id)?.name ?? "";
    } else {
      if (!(await app.run(t("label.create", { name: p.create.name }), { cmd: "create_entity", entity: p.create }))) return;
      id = p.create.id;
      label = p.create.name;
    }
    picker = null;
    editor
      .chain()
      .focus()
      .insertContentAt({ from, to }, [
        { type: "entityLink", attrs: { id, label } },
        { type: "text", text: " " },
      ])
      .run();
    // Focus now, not on the next frame (frames pause while the window is hidden).
    editor.view.focus();
  }

  // ---- Toolbar -----------------------------------------------------------------------

  type Tool = { icon: string; label: string; active: () => boolean; run: () => void };
  const tools = $derived.by<(Tool | "|")[]>(() => {
    void tick;
    const ed = editor;
    if (!ed) return [];
    const chain = () => ed.chain().focus();
    const wrapToggle = (type: "secret" | "callout", attrs: Record<string, unknown>) => () =>
      ed.isActive(type) ? chain().lift(type).run() : chain().wrapIn(type, attrs).run();
    return [
      { icon: "bold", label: t("editor.bold"), active: () => ed.isActive("bold"), run: () => chain().toggleBold().run() },
      { icon: "italic", label: t("editor.italic"), active: () => ed.isActive("italic"), run: () => chain().toggleItalic().run() },
      { icon: "strikethrough", label: t("editor.strike"), active: () => ed.isActive("strike"), run: () => chain().toggleStrike().run() },
      "|",
      { icon: "heading", label: t("editor.heading"), active: () => ed.isActive("heading"), run: () => chain().toggleHeading({ level: 2 }).run() },
      { icon: "list", label: t("editor.bullets"), active: () => ed.isActive("bulletList"), run: () => chain().toggleBulletList().run() },
      { icon: "list-numbers", label: t("editor.numbers"), active: () => ed.isActive("orderedList"), run: () => chain().toggleOrderedList().run() },
      { icon: "quote", label: t("editor.quote"), active: () => ed.isActive("blockquote"), run: () => chain().toggleBlockquote().run() },
      "|",
      { icon: "link", label: t("editor.link"), active: () => false, run: () => openPicker(ed.state.selection.from, ed.state.selection.to) },
      { icon: "photo", label: t("image.insert"), active: () => false, run: () => void chooseImage() },
      { icon: "speakerphone", label: t("editor.readAloud"), active: () => ed.isActive("callout"), run: wrapToggle("callout", { variant: "read-aloud" }) },
      { icon: "lock", label: t("editor.secret"), active: () => ed.isActive("secret"), run: wrapToggle("secret", { to: null }) },
    ];
  });
</script>

<div class="rich" data-drop bind:this={wrap} style:--secret-label={JSON.stringify(t("editor.secretLabel"))} style:--known-label={JSON.stringify(t("editor.knownLabel"))}>
  <div class="toolbar" role="toolbar" aria-label={t("editor.toolbar")}>
    {#each tools as tool, i (i)}
      {#if tool === "|"}
        <span class="sep"></span>
      {:else}
        <button
          class="ghost icon-btn"
          class:on={tool.active()}
          title={tool.label}
          aria-label={tool.label}
          aria-pressed={tool.active()}
          onmousedown={(e) => e.preventDefault()}
          onclick={tool.run}
        >
          <Icon name={tool.icon} size={15} />
        </button>
      {/if}
    {/each}
  </div>
  <div class="surface" bind:this={element}></div>
  {#if picker}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="link-picker"
      style:left="{picker.x}px"
      style:top="{picker.y}px"
      onkeydown={(e) => e.key === "Escape" && closePicker()}
      onfocusout={(e) => {
        if (!(e.currentTarget as HTMLElement).contains(e.relatedTarget as Node)) setTimeout(() => picker && closePicker(), 200);
      }}
    >
      <EntityPicker kinds={[]} exclude={[entityId]} autofocus placeholder={t("editor.linkTo")} onpick={picked} />
    </div>
  {/if}
</div>

<style>
  .rich :global(img.asset-image) {
    display: block;
    max-width: 100%;
    max-height: 420px;
    border-radius: 6px;
    margin: 6px 0;
  }
  .rich :global(img.asset-image.ProseMirror-selectednode) {
    outline: 2px solid var(--accent, #3b82c4);
  }
  .rich {
    position: relative;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--input-bg, var(--surface-raised));
  }
  .rich:focus-within {
    border-color: var(--accent);
  }
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 1px;
    padding: 3px;
    border-bottom: 1px solid var(--border);
  }
  .toolbar .on {
    background: var(--accent-soft);
    color: var(--accent-text);
  }
  .sep {
    width: 1px;
    height: 16px;
    background: var(--border);
    margin: 0 3px;
  }
  .surface {
    padding: 8px 10px;
    min-height: 140px;
    font-family: var(--font-serif);
    line-height: 1.5;
  }
  .surface :global(.prose) {
    outline: none;
    min-height: 124px;
  }
  .surface :global(.prose > :first-child) {
    margin-top: 0;
  }
  .surface :global(p) {
    margin: 0 0 0.6em;
  }
  .surface :global(h1),
  .surface :global(h2),
  .surface :global(h3) {
    font-family: var(--font-serif);
    margin: 0.8em 0 0.3em;
  }
  .surface :global(blockquote) {
    border-left: 3px solid var(--border-strong);
    margin: 0 0 0.6em;
    padding-left: 10px;
    color: var(--text-muted);
  }
  .surface :global(.entity-link) {
    color: var(--accent-text);
    text-decoration: underline dotted;
    text-underline-offset: 3px;
    cursor: pointer;
  }
  .surface :global(.entity-link.ProseMirror-selectednode) {
    outline: 2px solid var(--accent);
    border-radius: 2px;
  }
  .surface :global(.secret) {
    position: relative;
    border: 1px dashed color-mix(in srgb, var(--danger, #c44) 70%, transparent);
    background: color-mix(in srgb, var(--danger, #c44) 7%, transparent);
    border-radius: var(--radius);
    padding: 16px 10px 4px;
    margin: 0 0 0.6em;
  }
  .surface :global(.secret)::before {
    content: var(--secret-label);
    position: absolute;
    top: 2px;
    left: 8px;
    font-family: var(--font-sans, sans-serif);
    font-size: 0.72em;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--danger, #c44);
  }
  .surface :global(.secret[data-to])::before {
    content: var(--known-label);
  }
  .surface :global(.callout) {
    border-left: 4px solid var(--accent);
    background: var(--accent-soft);
    border-radius: var(--radius);
    padding: 6px 10px 2px;
    margin: 0 0 0.6em;
    font-style: italic;
  }
  .surface :global(p.is-editor-empty:first-child::before) {
    content: attr(data-placeholder);
    color: var(--text-muted);
    float: left;
    height: 0;
    pointer-events: none;
  }
  .link-picker {
    position: absolute;
    z-index: 30;
    width: 240px;
  }
</style>
