// Screen (LOCAL-AI-APP.md Step 11). Plain text only: model output never becomes HTML.
import "./styles.css";
import { api, on, type Chat, type Message, type Status } from "./api";
import { markSvg } from "./mark";
import { renderMarkdown } from "./markdown";

const TEXT = {
  setup: "Getting ready. This only happens once.",
  unsupported: "This computer can't run the app safely yet.",
  busy: "Your computer is busy. This will continue by itself.",
  failed: "Something went wrong. Try again.",
  tooLong: "That message is too long. Try a shorter one.",
  deleteTitle: "Delete this chat?",
  deleteNote: "This can't be undone.",
  del: "Delete",
  cancel: "Cancel",
  heading: "What’s on your mind?",
  placeholder: "Ask anything",
  stop: "Stop",
  newChat: "New chat",
  queued: "Almost ready.",
  queuedSub: "We’ll answer this as soon as it’s ready.",
} as const;

const live = new Map<string, string>();
/** The empty screen draws its mark when the app opens and on each new chat, not on every redraw. */
let drawMark = true;


const state = {
  status: "setup" as Status,
  chats: [] as Chat[],
  chatId: null as string | null,
  messages: [] as Message[],
  gen: null as string | null,
  genChat: null as string | null,
  installed: false,
  progress: 0,
  setupNote: "",
  alert: "",
  queued: localStorage.getItem("pending_question") ?? "",
  peek: false,
  sidebar: localStorage.getItem("sidebar") !== "hidden",
};

const app = document.getElementById("app") as HTMLElement;

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string, text?: string): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (cls) node.className = cls;
  if (text !== undefined) node.textContent = text;
  return node;
}

function svgNode(markup: string): HTMLElement {
  const wrap = el("span", "mark");
  wrap.innerHTML = markup; // trusted static markup from mark.ts only
  return wrap;
}

// ---------- setup view ----------

function renderSetup(): void {
  if (!document.getElementById("setup")) buildSetup();
  const ok = state.status !== "unsupported";
  byId("setup-title").textContent = ok ? TEXT.setup : TEXT.unsupported;
  byId("setup-note").textContent = ok ? state.setupNote : "";
  byId("setup-bar").hidden = !ok;
  byId("setup-fill").style.transform = `scaleX(${state.progress / 100})`;
  byId("setup-bar").setAttribute("aria-valuenow", String(state.progress));
  byId("setup-form").hidden = !ok || state.queued !== "";
  byId("setup-sub").textContent = ok && state.queued ? `${TEXT.queued} ${TEXT.queuedSub}` : "";
}

function byId(id: string): HTMLElement {
  return document.getElementById(id) as HTMLElement;
}

function buildSetup(): void {
  const wrap = el("main", "setup");
  wrap.id = "setup";
  const title = el("h1", "setup-title");
  title.id = "setup-title";
  const note = el("p", "setup-note");
  note.id = "setup-note";
  const bar = el("div", "bar");
  bar.id = "setup-bar";
  bar.setAttribute("role", "progressbar");
  bar.setAttribute("aria-label", TEXT.setup);
  const fill = el("div", "bar-fill");
  fill.id = "setup-fill";
  bar.append(fill);
  const form = el("form", "queue");
  form.id = "setup-form";
  const input = el("input", "queue-input");
  input.placeholder = "Ask your first question";
  input.setAttribute("aria-label", "Ask your first question");
  form.append(input);
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    const text = input.value.trim();
    if (!text) return;
    state.queued = text;
    localStorage.setItem("pending_question", text);
    renderSetup();
  });
  const sub = el("p", "setup-sub");
  sub.id = "setup-sub";
  wrap.append(svgNode(markSvg(64, "", true)), title, note, bar, form, sub);
  app.replaceChildren(wrap);
}

// ---------- main view ----------

function renderMain(): void {
  const old = document.getElementById("ask") as HTMLTextAreaElement | null;
  const draft = old?.value ?? "";
  const focused = old !== null && document.activeElement === old;
  const shell = el("div", "shell" + (state.sidebar ? "" : " collapsed") + (state.peek ? " peek" : ""));
  shell.append(renderPanel(), renderEdge(), renderSidebar());
  app.replaceChildren(shell);
  const ask = document.getElementById("ask") as HTMLTextAreaElement;
  ask.value = draft;
  if (focused || old === null) ask.focus();
  scrollToEnd(true);
  updateNote();
  syncSidebar();
}

function updateNote(): void {
  const n = document.getElementById("note");
  if (n) n.textContent = state.alert || (state.status === "waiting" ? TEXT.busy : "");
}

function liveHere(): boolean {
  return state.gen !== null && state.genChat === state.chatId;
}

function toggleButton(cls: string): HTMLElement {
  const b = el("button", cls);
  b.setAttribute("aria-label", state.sidebar ? "Hide sidebar" : "Show sidebar");
  b.title = "Show or hide sidebar (⌘B)";
  b.append(
    svgNode('<svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3"><rect x="1.65" y="2.65" width="12.7" height="10.7" rx="2.4"/><path d="M6 2.65v10.7"/></svg>'),
  );
  b.addEventListener("click", toggleSidebar);
  return b;
}

/** Left edge: touching it floats the sidebar in, as Arc does. */
function renderEdge(): HTMLElement {
  const wrap = el("div", "edge-wrap");
  const top = el("div", "edge-top");
  top.setAttribute("data-tauri-drag-region", "");
  const edge = el("div", "edge");
  edge.addEventListener("mouseenter", () => setPeek(true));
  wrap.append(top, edge, toggleButton("icon-button float-toggle"));
  return wrap;
}

let peekTimer: number | undefined;

function setPeek(on: boolean): void {
  window.clearTimeout(peekTimer);
  const apply = () => {
    state.peek = on && !state.sidebar;
    syncSidebar();
  };
  if (on) apply();
  else peekTimer = window.setTimeout(apply, 140);
}

/** Only flips classes, so nothing redraws and the slide stays smooth. */
function syncSidebar(): void {
  const shell = document.querySelector(".shell");
  if (!shell) return;
  shell.classList.toggle("collapsed", !state.sidebar);
  shell.classList.toggle("peek", state.peek);
  const open = state.sidebar || state.peek;
  document.querySelector(".sidebar")?.toggleAttribute("inert", !open);
  // Window buttons belong to the docked sidebar only; the floating one stays clean.
  void api.windowButtons(state.sidebar);
}

function toggleSidebar(): void {
  window.clearTimeout(peekTimer);
  state.sidebar = !state.sidebar;
  state.peek = false;
  localStorage.setItem("sidebar", state.sidebar ? "shown" : "hidden");
  syncSidebar();
}

window.addEventListener("keydown", (e) => {
  if ((e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "b" && document.querySelector(".shell")) {
    e.preventDefault();
    toggleSidebar();
  }
});

function renderSidebar(): HTMLElement {
  const side = el("nav", "sidebar");
  side.setAttribute("aria-label", "Chats");
  side.toggleAttribute("inert", !state.sidebar && !state.peek);
  side.addEventListener("mouseenter", () => setPeek(true));
  side.addEventListener("mouseleave", () => setPeek(false));
  const drag = el("div", "drag");
  drag.setAttribute("data-tauri-drag-region", "");
  drag.append(toggleButton("icon-button side-toggle"));
  const newBtn = el("button", "new-chat");
  newBtn.append(
    svgNode('<svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M8 3v10M3 8h10"/></svg>'),
    TEXT.newChat,
  );
  newBtn.addEventListener("click", () => {
    drawMark = state.chatId !== null || state.messages.length > 0;
    state.chatId = null;
    state.messages = [];
    state.alert = "";
    renderMain();
    composerFocus();
  });
  const list = el("div", "chat-list");
  for (const chat of state.chats) {
    const row = el("div", "chat-row" + (chat.id === state.chatId ? " active" : ""));
    const open = el("button", "chat-open", chat.title);
    open.setAttribute("aria-current", chat.id === state.chatId ? "true" : "false");
    open.addEventListener("click", () => openChat(chat.id));
    const more = el("button", "chat-more", "⋯");
    more.setAttribute("aria-label", `Options for ${chat.title}`);
    more.setAttribute("aria-haspopup", "menu");
    more.addEventListener("click", () => {
      const r = more.getBoundingClientRect();
      openMenu(chat, r.left, r.bottom + 4, more);
    });
    row.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      openMenu(chat, e.clientX, e.clientY, more);
    });
    row.append(open, more);
    list.append(row);
  }
  side.append(drag, newBtn, list);
  return side;
}

// ---------- deleting a chat ----------

function openMenu(chat: Chat, x: number, y: number, from: HTMLElement): void {
  document.querySelector<HTMLElement>(".menu")?.remove();
  const menu = el("div", "menu");
  menu.setAttribute("role", "menu");
  const item = el("button", "menu-item", `${TEXT.del}…`);
  item.setAttribute("role", "menuitem");
  menu.append(item);
  const close = () => {
    menu.remove();
    window.removeEventListener("mousedown", outside, true);
    window.removeEventListener("keydown", key, true);
    window.removeEventListener("blur", close);
  };
  const outside = (e: MouseEvent) => {
    if (!menu.contains(e.target as Node)) close();
  };
  const key = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      close();
      from.focus();
    } else if (e.key === "Tab") close();
  };
  item.addEventListener("click", () => {
    close();
    confirmDelete(chat);
  });
  window.addEventListener("mousedown", outside, true);
  window.addEventListener("keydown", key, true);
  window.addEventListener("blur", close);
  document.body.append(menu);
  menu.style.left = `${Math.min(x, window.innerWidth - menu.offsetWidth - 8)}px`;
  menu.style.top = `${Math.min(y, window.innerHeight - menu.offsetHeight - 8)}px`;
  item.focus();
}

function confirmDelete(chat: Chat): void {
  const dialog = el("dialog", "confirm");
  dialog.setAttribute("aria-labelledby", "confirm-title");
  const title = el("h2", "", TEXT.deleteTitle);
  title.id = "confirm-title";
  const cancel = el("button", "confirm-button", TEXT.cancel);
  const del = el("button", "confirm-button delete", TEXT.del);
  const buttons = el("div", "confirm-buttons");
  buttons.append(cancel, del);
  dialog.append(title, el("p", "confirm-name", chat.title), el("p", "", TEXT.deleteNote), buttons);
  cancel.addEventListener("click", () => dialog.close());
  dialog.addEventListener("mousedown", (e) => {
    if (e.target === dialog) dialog.close();
  });
  dialog.addEventListener("close", () => dialog.remove());
  del.addEventListener("click", async () => {
    del.disabled = true;
    try {
      if (state.gen && state.genChat === chat.id) {
        await api.stop(state.gen);
        state.gen = null;
      }
      await api.deleteChat(chat.id);
      if (state.chatId === chat.id) {
        state.chatId = null;
        state.messages = [];
      }
      state.alert = "";
      dialog.close();
      await refreshChats();
    } catch {
      dialog.close();
      state.alert = TEXT.failed;
      updateNote();
    }
  });
  document.body.append(dialog);
  dialog.showModal();
  cancel.focus();
}

function renderPanel(): HTMLElement {
  const panel = el("main", "panel" + (state.messages.length === 0 && !liveHere() ? " empty" : ""));
  const stream = el("div", "stream");
  stream.id = "stream";
  if (state.messages.length === 0 && !liveHere()) {
    const hero = el("div", "hero");
    hero.append(svgNode(markSvg(48, "hero-mark", drawMark)), el("h1", "hero-title", TEXT.heading));
    stream.append(hero);
    drawMark = false;
  } else {
    for (const m of state.messages) if (m.status !== "streaming") stream.append(renderMessage(m));
    if (liveHere()) stream.append(renderLive());
  }
  panel.append(stream, renderComposer());
  const note = el("p", "alert");
  note.id = "note";
  note.setAttribute("role", "status");
  panel.append(note);
  return panel;
}

function renderMessage(m: Message): HTMLElement {
  const wrap = el("div", m.role === "user" ? "row user" : "row assistant");
  const body = el("div", m.role === "user" ? "bubble user-bubble" : "answer");
  if (m.role === "user") body.textContent = m.content;
  else renderMarkdown(body, m.content.slice(m.content.lastIndexOf("</think>") + 1 && m.content.lastIndexOf("</think>") + 8).trim() || (m.status === "failed" ? TEXT.failed : ""));
  wrap.append(body);
  return wrap;
}

function renderLive(): HTMLElement {
  const wrap = el("div", "row assistant");
  wrap.id = "live";
  const body = el("div", "answer");
  body.id = "live-text";
  if (live.get(state.gen ?? "")) wrap.classList.add("writing");
  renderMarkdown(body, live.get(state.gen ?? "") ?? "");
  wrap.append(body);
  const status = el("div", "live-status");
  status.id = "live-status";
  const dots = el("span", "dots");
  dots.setAttribute("role", "img");
  dots.setAttribute("aria-label", "Writing a reply");
  dots.append(el("i"), el("i"), el("i"));
  status.append(dots);
  wrap.append(status);
  return wrap;
}

function renderComposer(): HTMLElement {
  const form = el("form", "composer");
  const label = el("label", "sr-only", TEXT.placeholder);
  label.htmlFor = "ask";
  const input = el("textarea", "composer-input") as HTMLTextAreaElement;
  input.id = "ask";
  input.rows = 1;
  input.placeholder = TEXT.placeholder;
  input.setAttribute("autocomplete", "off");
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      form.requestSubmit();
    }
  });
  input.addEventListener("input", () => {
    input.style.height = "auto";
    input.style.height = `${Math.min(input.scrollHeight, 150)}px`;
  });
  const running = liveHere();
  const send = el("button", "send");
  send.type = "submit";
  send.setAttribute("aria-label", running ? TEXT.stop : "Send");
  send.innerHTML = running
    ? '<svg aria-hidden="true" width="14" height="14" viewBox="0 0 14 14"><rect width="14" height="14" rx="3" fill="currentColor"/></svg>'
    : '<svg aria-hidden="true" width="20" height="20" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M10 16V4M5 9l5-5 5 5"/></svg>';
  form.append(label, input, send);
  form.addEventListener("submit", async (e) => {
    e.preventDefault();
    const text = input.value.trim();
    if (!text) {
      if (liveHere() && state.gen) await api.stop(state.gen);
      return;
    }
    input.value = "";
    await ask(text); // a new message interrupts the old answer
  });
  return form;
}

// ---------- actions ----------

async function ask(text: string): Promise<void> {
  state.alert = "";
  if (text.length > 8000) {
    state.alert = TEXT.tooLong;
    renderMain();
    return;
  }
  try {
    const sent = await api.send(state.chatId, text);
    state.chatId = sent.chat_id;
    state.genChat = sent.chat_id;
    state.gen = sent.generation_id;
    [state.messages, state.chats] = await Promise.all([api.messages(sent.chat_id), api.listChats()]);
    renderMain();
  } catch (err) {
    state.alert = typeof err === "string" ? err : TEXT.failed;
    renderMain();
  }
}

async function openChat(id: string): Promise<void> {
  const messages = await api.messages(id);
  state.chatId = id;
  state.messages = messages;
  state.alert = "";
  renderMain();
}

async function refreshChats(): Promise<void> {
  state.chats = await api.listChats();
  renderMain();
}

function scrollToEnd(force = false): void {
  const s = document.getElementById("stream");
  if (s && (force || s.scrollHeight - s.scrollTop - s.clientHeight < 120)) s.scrollTop = s.scrollHeight;
}

function composerFocus(): void {
  (document.getElementById("ask") as HTMLTextAreaElement | null)?.focus();
}

// ---------- events ----------

async function boot(): Promise<void> {
  await Promise.all([
    on("status_changed", ({ status }) => void applyStatus(status)),
    on("setup_progress", ([done, total]) => {
      state.progress = total ? Math.floor((done / total) * 100) : 0;
      state.setupNote = "";
      if (!state.installed) renderSetup();
    }),
    on("setup_failed", (msg) => {
      state.setupNote = msg;
      if (!state.installed) renderSetup();
    }),
    on("answer_text", ([gen, text]) => {
      live.set(gen, text);
      if (gen !== state.gen || !liveHere()) return;
      const body = document.getElementById("live-text");
      if (body) renderMarkdown(body, live.get(gen) ?? "");
      document.getElementById("live")?.classList.add("writing");
      scrollToEnd();
    }),
    on("message_finished", ([gen]) => void finished(gen, "")),
    on("message_failed", ([gen, text]) => void finished(gen, text)),
  ]);
  const s = await api.status();
  state.installed = s.installed;
  await applyStatus(s.status);
}

async function applyStatus(status: Status): Promise<void> {
  state.status = status;
  if (status !== "setup" && status !== "unsupported") state.installed = true;
  if (!state.installed || status === "unsupported") {
    renderSetup();
    return;
  }
  // Once installed, the chat stays put; only the small note changes.
  if (!document.getElementById("stream")) {
    state.chats = await api.listChats();
    renderMain();
    if (state.queued) {
      const q = state.queued;
      state.queued = "";
      localStorage.removeItem("pending_question");
      await ask(q);
    }
  }
  updateNote();
}

async function finished(gen: string, alert: string): Promise<void> {
  live.delete(gen);
  if (gen !== state.gen) return;
  state.gen = null;
  state.alert = alert;
  const [messages, chats] = await Promise.all([
    state.chatId ? api.messages(state.chatId) : Promise.resolve([] as Message[]),
    api.listChats(),
  ]);
  state.messages = messages;
  state.chats = chats;
  renderMain();
}

void boot();
