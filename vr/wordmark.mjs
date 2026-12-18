// Rebuild the title texture only when the web masthead changes.
// bun --install=force vr/wordmark.mjs
import { Resvg } from "@resvg/resvg-js@2.6.2";
const html = await Bun.file(new URL("../web/index.html", import.meta.url)).text();
const mark = html.indexOf('<g id="wordmark"');
const start = html.lastIndexOf("<defs>", mark);
const end = html.indexOf("</defs>", mark);
if (mark < 0 || start < 0 || end < 0)
  throw Error("Missing wordmark. fix: check the SVG definitions in web/index.html");
const svg = `<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"
  width="1628" height="352" viewBox="0 0 407 88">
  ${html.slice(start, end).replaceAll(" href=", " xlink:href=")}</defs>
  <use xlink:href="#wordmark"/>
</svg>`;
const image = new Resvg(svg).render();
await Bun.write(new URL("assets/wordmark.png", import.meta.url), image.asPng());
