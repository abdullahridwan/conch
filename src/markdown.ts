import katex from "katex";
import "katex/dist/katex.min.css";

// Formats replies by building elements. Text is never parsed as HTML.
const INLINE = /(`[^`\n]+`)|\*\*(?=\S)([\s\S]*?\S)\*\*|(?<![\w*])\*(?=[^\s*])([^*\n]*[^\s*])\*(?![\w*])/g;

// Math is lifted out first, so its symbols never read as formatting.
type Math = { tex: string; block: boolean };
let found: Math[] = [];
const MARK = /\uE000(\d+)\uE001/g;
const SOURCES =
  /(```[\s\S]*?(?:```|$)|`[^`\n]+`)|\$\$([\s\S]+?)\$\$|\\\[([\s\S]+?)\\\]|\\\(([\s\S]+?)\\\)|\$(?=[^\s$])((?:\\.|[^$\n\\])*?[^\s$\\]|[^\s$])\$(?!\d)/g;

function liftMath(source: string): string {
  found = [];
  return source.replace(SOURCES, (all, code, d1, d2, i1, i2) => {
    if (code !== undefined) return all;
    const block = d1 ?? d2;
    const tex = (block ?? i1 ?? i2 ?? "").trim();
    if (!tex) return all;
    found.push({ tex, block: block !== undefined });
    const mark = `\uE000${found.length - 1}\uE001`;
    return block !== undefined ? `\n${mark}\n` : mark;
  });
}

function math(m: Math): HTMLElement {
  const node = document.createElement(m.block ? "div" : "span");
  node.className = m.block ? "math-block" : "math";
  try {
    katex.render(m.tex, node, { displayMode: m.block, throwOnError: false, trust: false, maxExpand: 200, errorColor: "inherit" });
  } catch {
    node.textContent = m.tex;
  }
  return node;
}

function plain(parent: Node & ParentNode, text: string): void {
  let last = 0;
  for (const hit of text.matchAll(MARK)) {
    parent.append(text.slice(last, hit.index));
    const m = found[Number(hit[1])];
    if (m) parent.append(math(m));
    last = hit.index + hit[0].length;
  }
  parent.append(text.slice(last));
}

function inline(parent: HTMLElement, text: string): void {
  let last = 0;
  for (const m of text.matchAll(INLINE)) {
    plain(parent, text.slice(last, m.index));
    if (m[1]) {
      const code = document.createElement("code");
      code.textContent = m[1].slice(1, -1);
      parent.append(code);
    } else {
      const node = document.createElement(m[2] !== undefined ? "strong" : "em");
      inline(node, m[2] ?? m[3] ?? "");
      parent.append(node);
    }
    last = m.index + m[0].length;
  }
  plain(parent, text.slice(last));
}

export function renderMarkdown(target: HTMLElement, source: string): void {
  const out = document.createDocumentFragment();
  const lines = liftMath(source).split("\n");
  let para: string[] = [];
  let lists: { indent: number; list: HTMLElement; item: HTMLElement }[] = [];
  const flush = () => {
    if (!para.length) return;
    const p = document.createElement("p");
    inline(p, para.join("\n"));
    out.append(p);
    para = [];
  };
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (/^\s*```/.test(line)) {
      flush();
      lists = [];
      const body: string[] = [];
      while (++i < lines.length && !/^\s*```/.test(lines[i])) body.push(lines[i]);
      const pre = document.createElement("pre");
      const code = document.createElement("code");
      code.textContent = body.join("\n");
      pre.append(code);
      out.append(pre);
      continue;
    }
    const item = /^(\s*)([-*+]|(\d+)[.)])\s+(.*)$/.exec(line);
    if (item) {
      flush();
      const indent = item[1].length;
      const tag = item[3] ? "OL" : "UL";
      while (lists.length && (lists[lists.length - 1].indent > indent + 1)) lists.pop();
      let top = lists[lists.length - 1];
      const li = document.createElement("li");
      if (!top || indent > top.indent + 1 || top.list.tagName !== tag) {
        const list = document.createElement(tag.toLowerCase());
        if (item[3] && item[3] !== "1") list.setAttribute("start", item[3]);
        const nested = top && indent > top.indent + 1;
        if (nested) top.item.append(list);
        else {
          lists.pop();
          (lists.length ? lists[lists.length - 1].item : out).append(list);
        }
        top = { indent, list, item: li };
        lists.push(top);
      }
      top.item = li;
      top.list.append(li);
      inline(li, item[4]);
      continue;
    }
    const only = /^\s*\uE000(\d+)\uE001\s*$/.exec(line);
    if (only && found[Number(only[1])]?.block) {
      flush();
      (lists.length ? lists[lists.length - 1].item : out).append(math(found[Number(only[1])]));
      continue;
    }
    if (!line.trim()) {
      flush();
      continue;
    }
    if (lists.length && /^\s+/.test(line)) {
      const li = lists[lists.length - 1].item;
      li.append(document.createElement("br"));
      inline(li, line.trim());
      continue;
    }
    lists = [];
    const head = /^#{1,6}\s+(.*)$/.exec(line);
    if (head) {
      flush();
      const h = document.createElement("h3");
      inline(h, head[1]);
      out.append(h);
    } else if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) {
      flush();
      out.append(document.createElement("hr"));
    } else {
      para.push(line);
    }
  }
  flush();
  target.replaceChildren(out);
}
