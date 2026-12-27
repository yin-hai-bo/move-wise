import MarkdownIt from "markdown-it";

const markdown = new MarkdownIt({ html: false, breaks: true, linkify: false })
  .disable(["image", "link", "autolink"]);

export function renderAiMarkdown(text: string) {
  return markdown.render(text);
}
