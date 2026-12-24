import { lexer, type Token, type Tokens } from "marked";
import type { ComponentChildren, JSX } from "preact";
import { useMemo } from "preact/hooks";

// What agents write is shown to the person who is signed in, so it must never become markup. `marked` only splits the
// text into tokens. Each token becomes an element below, and whatever has no element here is shown as the text it is.

const MAX_DEPTH = 24;
const SAFE_PROTOCOLS = new Set(["http:", "https:", "mailto:"]);

/** The address when it is a full one that is safe to open, or `null`. */
export function safeHref(raw: string): string | null {
  try {
    const url = new URL(raw);
    return SAFE_PROTOCOLS.has(url.protocol) ? url.href : null;
  } catch {
    // A path would open inside Boathouse, where it means nothing.
    return null;
  }
}

const NAMED: Record<string, string> = {
  amp: "&",
  lt: "<",
  gt: ">",
  quot: '"',
  apos: "'",
  nbsp: "\u00a0",
};

function decodeEntities(text: string): string {
  return text.replace(
    /&(?:#(\d{1,7})|#[xX]([\da-fA-F]{1,6})|([a-z]{2,4}));/g,
    (all, dec, hex, name) => {
      if (name) return NAMED[name] ?? all;
      const code = dec ? Number(dec) : Number.parseInt(hex, 16);
      return code > 0 && code <= 0x10ffff ? String.fromCodePoint(code) : all;
    },
  );
}

function Anchor({ href, children }: { href: string; children: ComponentChildren }) {
  return (
    <a href={href} title={href} target="_blank" rel="noopener noreferrer">
      {children}
    </a>
  );
}

function renderAll(tokens: Token[] | undefined, depth: number): ComponentChildren[] {
  return (tokens ?? []).map((token) => renderToken(token, depth + 1));
}

function renderToken(token: Token, depth: number): ComponentChildren {
  if (depth > MAX_DEPTH) return token.raw;
  switch (token.type) {
    case "space":
    case "def":
      return null;
    case "paragraph":
      return <p>{renderAll(token.tokens, depth)}</p>;
    case "text":
      return token.tokens ? renderAll(token.tokens, depth) : decodeEntities(token.text);
    case "escape":
      return token.text;
    case "strong":
      return <strong>{renderAll(token.tokens, depth)}</strong>;
    case "em":
      return <em>{renderAll(token.tokens, depth)}</em>;
    case "del":
      return <del>{renderAll(token.tokens, depth)}</del>;
    case "codespan":
      return <code>{token.text}</code>;
    case "br":
      return <br />;
    case "hr":
      return <hr />;
    case "heading": {
      // The page has its own headings, so the ones in a text start below them.
      const Heading = `h${Math.min(token.depth + 2, 6)}` as "h3";
      return <Heading>{renderAll(token.tokens, depth)}</Heading>;
    }
    case "code":
      return (
        <pre>
          <code>{token.text}</code>
        </pre>
      );
    case "blockquote":
      return <blockquote>{renderAll(token.tokens, depth)}</blockquote>;
    case "list":
      return renderList(token as Tokens.List, depth);
    case "checkbox":
      return <input type="checkbox" checked={token.checked} disabled />;
    case "table":
      return renderTable(token as Tokens.Table, depth);
    case "link": {
      const href = safeHref(decodeEntities(token.href));
      if (!href) return token.raw;
      return <Anchor href={href}>{renderAll(token.tokens, depth)}</Anchor>;
    }
    case "image": {
      // Loading a picture would tell its server that somebody is reading this.
      const href = safeHref(decodeEntities(token.href));
      return href ? <Anchor href={href}>{token.text || href}</Anchor> : token.raw;
    }
    default:
      return token.raw;
  }
}

function renderList(list: Tokens.List, depth: number): JSX.Element {
  const items = list.items.map((item, index) => (
    <li key={index} class={item.task ? "task" : undefined}>
      {renderAll(item.tokens, depth)}
    </li>
  ));
  return list.ordered ? (
    <ol start={list.start === "" ? 1 : list.start}>{items}</ol>
  ) : (
    <ul>{items}</ul>
  );
}

function renderTable(table: Tokens.Table, depth: number): JSX.Element {
  const cell = (Cell: "th" | "td") => (content: Tokens.TableCell, index: number) => (
    <Cell key={index} style={content.align ? { textAlign: content.align } : undefined}>
      {renderAll(content.tokens, depth)}
    </Cell>
  );
  return (
    <div class="table-scroll">
      <table>
        <thead>
          <tr>{table.header.map(cell("th"))}</tr>
        </thead>
        <tbody>
          {table.rows.map((row, index) => (
            <tr key={index}>{row.map(cell("td"))}</tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function renderText(text: string): ComponentChildren {
  try {
    return renderAll(lexer(text, { gfm: true, breaks: true }), 0);
  } catch {
    // Nested too deeply to take apart. The words still matter more than their look.
    return <p class="plain">{text}</p>;
  }
}

export function Markdown({ text }: { text: string }) {
  const content = useMemo(() => renderText(text), [text]);
  return <div class="markdown">{content}</div>;
}
