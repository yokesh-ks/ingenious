import "katex/dist/katex.min.css";
import { memo } from "react";
import ReactMarkdown, { type Components } from "react-markdown";
import rehypeKatex from "rehype-katex";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import { usePlatform } from "@/platform";
import { CodeBlock } from "./code-block";
import { DiffView } from "./diff-view";

/** Addresses a link may open; anything else (such as `javascript:`) shows as text. */
const SAFE_LINK = /^(https?:|mailto:)/i;

/**
 * Message text as Markdown: tables, task lists, maths and code blocks the
 * host colours. Raw HTML in the text is shown as text, never run, and links
 * open in the browser.
 */
export const Markdown = memo(function Markdown({ text }: { text: string }) {
  const platform = usePlatform();
  const components: Components = {
    a: ({ href, children }) =>
      href && SAFE_LINK.test(href) ? (
        <a
          href={href}
          target="_blank"
          rel="noopener noreferrer"
          className="text-cobalt underline underline-offset-2"
          onClick={(e) => {
            if (platform.kind === "desktop" && platform.openExternal(href).available)
              e.preventDefault();
          }}
        >
          {children}
        </a>
      ) : (
        <span>{children}</span>
      ),
    pre: ({ children }) => <>{children}</>,
    code: ({ className, children }) => {
      const lang = /language-([\w+#.-]+)/.exec(className ?? "")?.[1];
      const raw = String(children ?? "");
      if (!lang && !raw.includes("\n")) {
        return (
          <code className="rounded bg-surface-sunken px-1 py-0.5 font-mono text-[0.9em]">
            {children}
          </code>
        );
      }
      const code = raw.replace(/\n$/, "");
      return lang === "diff" ? (
        <DiffView diff={code} />
      ) : (
        <CodeBlock code={code} lang={lang ?? ""} />
      );
    },
    table: ({ children }) => (
      <div className="my-2 overflow-x-auto">
        <table className="w-full border-collapse text-sm">{children}</table>
      </div>
    ),
    th: ({ children, style }) => (
      <th style={style} className="border-b border-line-strong px-2 py-1 text-left font-medium">
        {children}
      </th>
    ),
    td: ({ children, style }) => (
      <td style={style} className="border-b border-line px-2 py-1 align-top">
        {children}
      </td>
    ),
  };
  return (
    <div className="markdown flex flex-col gap-2 text-[15px] leading-relaxed [&_blockquote]:border-l-2 [&_blockquote]:border-line-strong [&_blockquote]:pl-3 [&_blockquote]:text-ink-muted [&_h1]:text-lg [&_h1]:font-semibold [&_h2]:text-base [&_h2]:font-semibold [&_h3]:font-semibold [&_hr]:border-line [&_li]:my-0.5 [&_ol]:list-decimal [&_ol]:pl-6 [&_ul]:list-disc [&_ul]:pl-6 [&_ul.contains-task-list]:list-none [&_ul.contains-task-list]:pl-1">
      <ReactMarkdown
        remarkPlugins={[remarkGfm, remarkMath]}
        rehypePlugins={[rehypeKatex]}
        components={components}
        skipHtml
      >
        {text}
      </ReactMarkdown>
    </div>
  );
});
