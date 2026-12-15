#!/usr/bin/env node
// Builds a PowerPoint deck (.pptx) from a JSON outline, with Node's own
// modules only: build-deck.mjs <outline.json> <deck.pptx>
//
// The outline:
//   {
//     "title": "Q3 plan",                 the title slide's title (required)
//     "subtitle": "Team offsite",         optional
//     "notes": "Welcome everyone.",       optional speaker notes
//     "slides": [                         one or more content slides
//       {
//         "title": "Goals",
//         "bullets": ["Ship v1", { "text": "Grow", "sub": ["EU", "US"] }],
//         "notes": "Speaker notes for this slide."
//       }
//     ]
//   }
//
// A .pptx is a ZIP of XML parts (Office Open XML, ECMA-376); this script
// writes the parts and the ZIP itself, so it needs no library.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { deflateRawSync } from "node:zlib";

const NS_A = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_P = "http://schemas.openxmlformats.org/presentationml/2006/main";
const REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CT = "application/vnd.openxmlformats-officedocument";
const XML_HEAD = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n';
const NAMESPACES = `xmlns:a="${NS_A}" xmlns:r="${NS_R}" xmlns:p="${NS_P}"`;

// 16:9, in EMU (914400 per inch).
const SLIDE_W = 12192000;
const SLIDE_H = 6858000;

/** A problem with the outline, reported without a stack trace. */
export class OutlineError extends Error {}

/** `text` safe inside XML text and attributes. */
export function escapeXml(text) {
  return String(text)
    .replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F￾￿]/g, "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

const text = (value, where) => {
  if (typeof value !== "string" || value.trim() === "") {
    throw new OutlineError(`${where} must be a non-empty string`);
  }
  return value.trim();
};
const optionalText = (value, where) => (value === undefined ? "" : text(value, where));

/** The outline checked and tidied: a title slide, then content slides. */
export function readOutline(outline) {
  if (!outline || typeof outline !== "object" || Array.isArray(outline)) {
    throw new OutlineError("the outline must be a JSON object");
  }
  if (!Array.isArray(outline.slides) || outline.slides.length === 0) {
    throw new OutlineError("slides must be a list of at least one slide");
  }
  const slides = outline.slides.map((slide, i) => {
    const where = `slides[${i}]`;
    if (!slide || typeof slide !== "object" || Array.isArray(slide)) {
      throw new OutlineError(`${where} must be an object`);
    }
    const bullets = slide.bullets ?? [];
    if (!Array.isArray(bullets)) throw new OutlineError(`${where}.bullets must be a list`);
    return {
      title: text(slide.title, `${where}.title`),
      bullets: bullets.map((bullet, j) => {
        const at = `${where}.bullets[${j}]`;
        if (typeof bullet === "string") return { text: text(bullet, at), sub: [] };
        if (!bullet || typeof bullet !== "object") {
          throw new OutlineError(`${at} must be a string or { "text", "sub" }`);
        }
        const sub = bullet.sub ?? [];
        if (!Array.isArray(sub)) throw new OutlineError(`${at}.sub must be a list of strings`);
        return {
          text: text(bullet.text, `${at}.text`),
          sub: sub.map((s, k) => text(s, `${at}.sub[${k}]`)),
        };
      }),
      notes: optionalText(slide.notes, `${where}.notes`),
    };
  });
  return {
    title: text(outline.title, "title"),
    subtitle: optionalText(outline.subtitle, "subtitle"),
    notes: optionalText(outline.notes, "notes"),
    slides,
  };
}

// ---- Shapes and text -------------------------------------------------

const groupProps =
  '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>' +
  '<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/>' +
  '<a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>';

const frame = (x, y, cx, cy) =>
  `<a:xfrm><a:off x="${x}" y="${y}"/><a:ext cx="${cx}" cy="${cy}"/></a:xfrm>` +
  '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>';

/** A paragraph of `value` at outline level `lvl` (0 is the top). */
const para = (value, lvl = 0) =>
  `<a:p>${lvl > 0 ? `<a:pPr lvl="${lvl}"/>` : ""}` +
  `<a:r><a:rPr lang="en-US" dirty="0"/><a:t>${escapeXml(value)}</a:t></a:r></a:p>`;

const emptyPara = '<a:p><a:endParaRPr lang="en-US" dirty="0"/></a:p>';

/** A placeholder shape: `ph` is its `<p:ph>` attributes, `geometry` its
 * `<p:spPr>` content (empty to take the layout's), `body` its paragraphs. */
function placeholder(id, name, ph, { geometry = "", bodyPr = "<a:bodyPr/>", lstStyle = "", body = "", locks = '<a:spLocks noGrp="1"/>' } = {}) {
  return (
    `<p:sp><p:nvSpPr><p:cNvPr id="${id}" name="${name}"/><p:cNvSpPr>${locks}</p:cNvSpPr>` +
    `<p:nvPr><p:ph ${ph}/></p:nvPr></p:nvSpPr>` +
    `<p:spPr>${geometry}</p:spPr>` +
    `<p:txBody>${bodyPr}<a:lstStyle>${lstStyle}</a:lstStyle>${body || emptyPara}</p:txBody></p:sp>`
  );
}

const tree = (shapes) => `<p:spTree>${groupProps}${shapes.join("")}</p:spTree>`;

const font = (sz, major) => {
  const face = major ? "+mj" : "+mn";
  return (
    `<a:defRPr sz="${sz}" kern="1200"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill>` +
    `<a:latin typeface="${face}-lt"/><a:ea typeface="${face}-ea"/><a:cs typeface="${face}-cs"/></a:defRPr>`
  );
};

const bulletLevel = (n, marL, sz) =>
  `<a:lvl${n}pPr marL="${marL}" indent="-228600" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">` +
  `<a:lnSpc><a:spcPct val="90000"/></a:lnSpc><a:spcBef><a:spcPts val="1000"/></a:spcBef>` +
  `<a:buFont typeface="Arial" panose="020B0604020202020204" pitchFamily="34" charset="0"/>` +
  `<a:buChar char="&#8226;"/>${font(sz, false)}</a:lvl${n}pPr>`;

const clrMap =
  'bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" ' +
  'accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"';

// ---- Parts -----------------------------------------------------------

function theme(name) {
  const solid = '<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>';
  const line = (w) =>
    `<a:ln w="${w}" cap="flat" cmpd="sng" algn="ctr">${solid}<a:prstDash val="solid"/><a:miter lim="800000"/></a:ln>`;
  const color = (tag, rgb) => `<a:${tag}><a:srgbClr val="${rgb}"/></a:${tag}>`;
  return (
    `${XML_HEAD}<a:theme xmlns:a="${NS_A}" name="${name}"><a:themeElements>` +
    `<a:clrScheme name="Ingenious">` +
    '<a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1>' +
    '<a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>' +
    color("dk2", "1F2937") +
    color("lt2", "F3F4F6") +
    color("accent1", "2563EB") +
    color("accent2", "F59E0B") +
    color("accent3", "10B981") +
    color("accent4", "EF4444") +
    color("accent5", "8B5CF6") +
    color("accent6", "14B8A6") +
    color("hlink", "2563EB") +
    color("folHlink", "7C3AED") +
    "</a:clrScheme>" +
    '<a:fontScheme name="Ingenious">' +
    '<a:majorFont><a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont>' +
    '<a:minorFont><a:latin typeface="Arial"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont>' +
    "</a:fontScheme>" +
    '<a:fmtScheme name="Ingenious">' +
    `<a:fillStyleLst>${solid}${solid}${solid}</a:fillStyleLst>` +
    `<a:lnStyleLst>${line(6350)}${line(12700)}${line(19050)}</a:lnStyleLst>` +
    "<a:effectStyleLst>" +
    "<a:effectStyle><a:effectLst/></a:effectStyle>".repeat(3) +
    "</a:effectStyleLst>" +
    `<a:bgFillStyleLst>${solid}${solid}${solid}</a:bgFillStyleLst>` +
    "</a:fmtScheme></a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>"
  );
}

function slideMaster() {
  const title = placeholder(2, "Title Placeholder 1", 'type="title"', {
    geometry: frame(838200, 365125, 10515600, 1325563),
    bodyPr:
      '<a:bodyPr vert="horz" lIns="91440" tIns="45720" rIns="91440" bIns="45720" rtlCol="0" anchor="ctr"><a:normAutofit/></a:bodyPr>',
    body: para("Click to edit the title"),
  });
  const body = placeholder(3, "Text Placeholder 2", 'type="body" idx="1"', {
    geometry: frame(838200, 1825625, 10515600, 4351338),
    bodyPr:
      '<a:bodyPr vert="horz" lIns="91440" tIns="45720" rIns="91440" bIns="45720" rtlCol="0"><a:normAutofit/></a:bodyPr>',
    body: para("Click to edit the text") + para("Second level", 1),
  });
  return (
    `${XML_HEAD}<p:sldMaster ${NAMESPACES}><p:cSld>` +
    '<p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg>' +
    `${tree([title, body])}</p:cSld>` +
    `<p:clrMap ${clrMap}/>` +
    '<p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/>' +
    '<p:sldLayoutId id="2147483650" r:id="rId2"/></p:sldLayoutIdLst>' +
    "<p:txStyles>" +
    '<p:titleStyle><a:lvl1pPr algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">' +
    `<a:lnSpc><a:spcPct val="90000"/></a:lnSpc><a:spcBef><a:spcPct val="0"/></a:spcBef><a:buNone/>${font(4400, true)}` +
    "</a:lvl1pPr></p:titleStyle>" +
    `<p:bodyStyle>${bulletLevel(1, 228600, 2800)}${bulletLevel(2, 685800, 2400)}${bulletLevel(3, 1143000, 2000)}</p:bodyStyle>` +
    '<p:otherStyle><a:defPPr><a:defRPr lang="en-US"/></a:defPPr></p:otherStyle>' +
    "</p:txStyles></p:sldMaster>"
  );
}

function titleLayout() {
  const title = placeholder(2, "Title 1", 'type="ctrTitle"', {
    geometry: frame(1524000, 1122363, 9144000, 2387600),
    bodyPr: '<a:bodyPr anchor="b"><a:normAutofit/></a:bodyPr>',
    lstStyle: '<a:lvl1pPr algn="ctr"><a:defRPr sz="5400"/></a:lvl1pPr>',
  });
  const subtitle = placeholder(3, "Subtitle 2", 'type="subTitle" idx="1"', {
    geometry: frame(1524000, 3602038, 9144000, 1655762),
    bodyPr: "<a:bodyPr><a:normAutofit/></a:bodyPr>",
    lstStyle: '<a:lvl1pPr marL="0" indent="0" algn="ctr"><a:buNone/><a:defRPr sz="2400"/></a:lvl1pPr>',
  });
  return (
    `${XML_HEAD}<p:sldLayout ${NAMESPACES} type="title" preserve="1">` +
    `<p:cSld name="Title Slide">${tree([title, subtitle])}</p:cSld>` +
    "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"
  );
}

function contentLayout() {
  const title = placeholder(2, "Title 1", 'type="title"');
  const body = placeholder(3, "Content Placeholder 2", 'idx="1"');
  return (
    `${XML_HEAD}<p:sldLayout ${NAMESPACES} type="obj" preserve="1">` +
    `<p:cSld name="Title and Content">${tree([title, body])}</p:cSld>` +
    "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>"
  );
}

function titleSlide(outline) {
  const shapes = [
    placeholder(2, "Title 1", 'type="ctrTitle"', { body: para(outline.title) }),
    placeholder(3, "Subtitle 2", 'type="subTitle" idx="1"', {
      body: outline.subtitle ? para(outline.subtitle) : "",
    }),
  ];
  return slideXml(shapes);
}

function contentSlide(slide) {
  const paragraphs = slide.bullets
    .map((b) => para(b.text) + b.sub.map((s) => para(s, 1)).join(""))
    .join("");
  const shapes = [
    placeholder(2, "Title 1", 'type="title"', { body: para(slide.title) }),
    placeholder(3, "Content Placeholder 2", 'idx="1"', { body: paragraphs }),
  ];
  return slideXml(shapes);
}

const slideXml = (shapes) =>
  `${XML_HEAD}<p:sld ${NAMESPACES}><p:cSld>${tree(shapes)}</p:cSld>` +
  "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>";

const imageLocks = '<a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/>';

function notesMaster() {
  const image = placeholder(2, "Slide Image Placeholder 1", 'type="sldImg" idx="2"', {
    locks: imageLocks,
    geometry:
      frame(685800, 1143000, 5486400, 3086100) +
      '<a:noFill/><a:ln w="12700"><a:solidFill><a:prstClr val="black"/></a:solidFill></a:ln>',
  });
  const body = placeholder(3, "Notes Placeholder 2", 'type="body" sz="quarter" idx="3"', {
    geometry: frame(685800, 4400550, 5486400, 3600450),
    bodyPr:
      '<a:bodyPr vert="horz" lIns="91440" tIns="45720" rIns="91440" bIns="45720" rtlCol="0"/>',
  });
  return (
    `${XML_HEAD}<p:notesMaster ${NAMESPACES}><p:cSld>` +
    '<p:bg><p:bgRef idx="1001"><a:schemeClr val="bg1"/></p:bgRef></p:bg>' +
    `${tree([image, body])}</p:cSld><p:clrMap ${clrMap}/>` +
    '<p:notesStyle><a:lvl1pPr marL="0" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1">' +
    `${font(1200, false)}</a:lvl1pPr></p:notesStyle></p:notesMaster>`
  );
}

function notesSlide(notes) {
  const body = notes
    .split(/\r?\n/)
    .map((line) => (line.trim() ? para(line) : emptyPara))
    .join("");
  const shapes = [
    placeholder(2, "Slide Image Placeholder 1", 'type="sldImg"', { locks: imageLocks }),
    placeholder(3, "Notes Placeholder 2", 'type="body" idx="1"', { body }),
  ];
  return (
    `${XML_HEAD}<p:notes ${NAMESPACES}><p:cSld>${tree(shapes)}</p:cSld>` +
    "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:notes>"
  );
}

function rels(list) {
  const items = list
    .map(([id, type, target]) => {
      const full = type.startsWith("http") ? type : `${REL}/${type}`;
      return `<Relationship Id="${id}" Type="${full}" Target="${target}"/>`;
    })
    .join("");
  return `${XML_HEAD}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">${items}</Relationships>`;
}

/** Every part of the deck, by its path in the package, in order. */
export function deckParts(input, now = new Date()) {
  const outline = readOutline(input);
  const slides = [
    { xml: titleSlide(outline), notes: outline.notes, layout: 1 },
    ...outline.slides.map((s) => ({ xml: contentSlide(s), notes: s.notes, layout: 2 })),
  ];
  const n = slides.length;
  const stamp = now.toISOString().replace(/\.\d+Z$/, "Z");
  const parts = new Map();

  const overrides = [
    ["/ppt/presentation.xml", `${CT}.presentationml.presentation.main+xml`],
    ["/ppt/slideMasters/slideMaster1.xml", `${CT}.presentationml.slideMaster+xml`],
    ["/ppt/slideLayouts/slideLayout1.xml", `${CT}.presentationml.slideLayout+xml`],
    ["/ppt/slideLayouts/slideLayout2.xml", `${CT}.presentationml.slideLayout+xml`],
    ["/ppt/notesMasters/notesMaster1.xml", `${CT}.presentationml.notesMaster+xml`],
    ["/ppt/theme/theme1.xml", `${CT}.theme+xml`],
    ["/ppt/theme/theme2.xml", `${CT}.theme+xml`],
    ["/ppt/presProps.xml", `${CT}.presentationml.presProps+xml`],
    ["/ppt/viewProps.xml", `${CT}.presentationml.viewProps+xml`],
    ["/ppt/tableStyles.xml", `${CT}.presentationml.tableStyles+xml`],
    ["/docProps/core.xml", "application/vnd.openxmlformats-package.core-properties+xml"],
    ["/docProps/app.xml", `${CT}.extended-properties+xml`],
  ];
  for (let i = 1; i <= n; i++) {
    overrides.push([`/ppt/slides/slide${i}.xml`, `${CT}.presentationml.slide+xml`]);
    overrides.push([`/ppt/notesSlides/notesSlide${i}.xml`, `${CT}.presentationml.notesSlide+xml`]);
  }
  parts.set(
    "[Content_Types].xml",
    `${XML_HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">` +
      '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>' +
      '<Default Extension="xml" ContentType="application/xml"/>' +
      overrides.map(([p, t]) => `<Override PartName="${p}" ContentType="${t}"/>`).join("") +
      "</Types>",
  );
  parts.set(
    "_rels/.rels",
    rels([
      ["rId1", "officeDocument", "ppt/presentation.xml"],
      [
        "rId2",
        "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties",
        "docProps/core.xml",
      ],
      ["rId3", "extended-properties", "docProps/app.xml"],
    ]),
  );
  parts.set(
    "docProps/core.xml",
    `${XML_HEAD}<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" ` +
      'xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" ' +
      'xmlns:dcmitype="http://purl.org/dc/dcmitype/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">' +
      `<dc:title>${escapeXml(outline.title)}</dc:title>` +
      `<dcterms:created xsi:type="dcterms:W3CDTF">${stamp}</dcterms:created>` +
      `<dcterms:modified xsi:type="dcterms:W3CDTF">${stamp}</dcterms:modified>` +
      "</cp:coreProperties>",
  );
  const withNotes = slides.filter((s) => s.notes).length;
  parts.set(
    "docProps/app.xml",
    `${XML_HEAD}<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties" ` +
      'xmlns:vt="http://schemas.openxmlformats.org/officeDocument/2006/docPropsVTypes">' +
      `<Slides>${n}</Slides><Notes>${withNotes}</Notes><PresentationFormat>Widescreen</PresentationFormat>` +
      "</Properties>",
  );

  // presentation.xml.rels: master, notes master, theme and props, then slides.
  const presRels = [
    ["rId1", "slideMaster", "slideMasters/slideMaster1.xml"],
    ["rId2", "notesMaster", "notesMasters/notesMaster1.xml"],
    ["rId3", "theme", "theme/theme1.xml"],
    ["rId4", "presProps", "presProps.xml"],
    ["rId5", "viewProps", "viewProps.xml"],
    ["rId6", "tableStyles", "tableStyles.xml"],
  ];
  const slideIds = [];
  for (let i = 1; i <= n; i++) {
    presRels.push([`rId${6 + i}`, "slide", `slides/slide${i}.xml`]);
    slideIds.push(`<p:sldId id="${255 + i}" r:id="rId${6 + i}"/>`);
  }
  parts.set(
    "ppt/presentation.xml",
    `${XML_HEAD}<p:presentation ${NAMESPACES} saveSubsetFonts="1">` +
      '<p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst>' +
      '<p:notesMasterIdLst><p:notesMasterId r:id="rId2"/></p:notesMasterIdLst>' +
      `<p:sldIdLst>${slideIds.join("")}</p:sldIdLst>` +
      `<p:sldSz cx="${SLIDE_W}" cy="${SLIDE_H}"/><p:notesSz cx="6858000" cy="9144000"/>` +
      '<p:defaultTextStyle><a:defPPr><a:defRPr lang="en-US"/></a:defPPr></p:defaultTextStyle>' +
      "</p:presentation>",
  );
  parts.set("ppt/_rels/presentation.xml.rels", rels(presRels));
  parts.set("ppt/presProps.xml", `${XML_HEAD}<p:presentationPr ${NAMESPACES}/>`);
  parts.set(
    "ppt/viewProps.xml",
    `${XML_HEAD}<p:viewPr ${NAMESPACES}><p:gridSpacing cx="76200" cy="76200"/></p:viewPr>`,
  );
  parts.set(
    "ppt/tableStyles.xml",
    `${XML_HEAD}<a:tblStyleLst xmlns:a="${NS_A}" def="{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"/>`,
  );
  parts.set("ppt/theme/theme1.xml", theme("Ingenious"));
  parts.set("ppt/theme/theme2.xml", theme("Ingenious Notes"));
  parts.set("ppt/slideMasters/slideMaster1.xml", slideMaster());
  parts.set(
    "ppt/slideMasters/_rels/slideMaster1.xml.rels",
    rels([
      ["rId1", "slideLayout", "../slideLayouts/slideLayout1.xml"],
      ["rId2", "slideLayout", "../slideLayouts/slideLayout2.xml"],
      ["rId3", "theme", "../theme/theme1.xml"],
    ]),
  );
  parts.set("ppt/slideLayouts/slideLayout1.xml", titleLayout());
  parts.set("ppt/slideLayouts/slideLayout2.xml", contentLayout());
  for (const i of [1, 2]) {
    parts.set(
      `ppt/slideLayouts/_rels/slideLayout${i}.xml.rels`,
      rels([["rId1", "slideMaster", "../slideMasters/slideMaster1.xml"]]),
    );
  }
  parts.set("ppt/notesMasters/notesMaster1.xml", notesMaster());
  parts.set(
    "ppt/notesMasters/_rels/notesMaster1.xml.rels",
    rels([["rId1", "theme", "../theme/theme2.xml"]]),
  );
  slides.forEach((slide, index) => {
    const i = index + 1;
    parts.set(`ppt/slides/slide${i}.xml`, slide.xml);
    parts.set(
      `ppt/slides/_rels/slide${i}.xml.rels`,
      rels([
        ["rId1", "slideLayout", `../slideLayouts/slideLayout${slide.layout}.xml`],
        ["rId2", "notesSlide", `../notesSlides/notesSlide${i}.xml`],
      ]),
    );
    parts.set(`ppt/notesSlides/notesSlide${i}.xml`, notesSlide(slide.notes));
    parts.set(
      `ppt/notesSlides/_rels/notesSlide${i}.xml.rels`,
      rels([
        ["rId1", "notesMaster", "../notesMasters/notesMaster1.xml"],
        ["rId2", "slide", `../slides/slide${i}.xml`],
      ]),
    );
  });
  return parts;
}

// ---- ZIP -------------------------------------------------------------

const CRC_TABLE = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

export function crc32(bytes) {
  let c = 0xffffffff;
  for (const b of bytes) c = CRC_TABLE[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/** A ZIP archive of `files` (name to text), each entry deflated. */
export function zip(files) {
  const locals = [];
  const centrals = [];
  let offset = 0;
  // 1980-01-01 00:00, the earliest DOS date, so a deck's bytes depend
  // only on its outline and the time stamp inside docProps.
  const dosTime = 0;
  const dosDate = (1 << 5) | 1;
  for (const [name, content] of files) {
    const nameBytes = Buffer.from(name, "utf8");
    const data = Buffer.from(content, "utf8");
    const packed = deflateRawSync(data);
    const crc = crc32(data);
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt16LE(0x0800, 6);
    local.writeUInt16LE(8, 8);
    local.writeUInt16LE(dosTime, 10);
    local.writeUInt16LE(dosDate, 12);
    local.writeUInt32LE(crc, 14);
    local.writeUInt32LE(packed.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(nameBytes.length, 26);
    local.writeUInt16LE(0, 28);
    locals.push(local, nameBytes, packed);

    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50, 0);
    central.writeUInt16LE(20, 4);
    central.writeUInt16LE(20, 6);
    central.writeUInt16LE(0x0800, 8);
    central.writeUInt16LE(8, 10);
    central.writeUInt16LE(dosTime, 12);
    central.writeUInt16LE(dosDate, 14);
    central.writeUInt32LE(crc, 16);
    central.writeUInt32LE(packed.length, 20);
    central.writeUInt32LE(data.length, 24);
    central.writeUInt16LE(nameBytes.length, 28);
    central.writeUInt32LE(offset, 42);
    centrals.push(central, nameBytes);
    offset += local.length + nameBytes.length + packed.length;
  }
  const directory = Buffer.concat(centrals);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(files.size, 8);
  end.writeUInt16LE(files.size, 10);
  end.writeUInt32LE(directory.length, 12);
  end.writeUInt32LE(offset, 16);
  return Buffer.concat([...locals, directory, end]);
}

/** The deck for `outline` as the bytes of a .pptx file. */
export function buildDeck(outline, now) {
  return zip(deckParts(outline, now));
}

// ---- Command line ----------------------------------------------------

function main(argv) {
  const [input, output] = argv;
  if (!input || !output) {
    console.error("usage: build-deck.mjs <outline.json> <deck.pptx>");
    return 2;
  }
  if (!output.toLowerCase().endsWith(".pptx")) {
    console.error(`error: the deck's file name must end in .pptx: ${output}`);
    return 2;
  }
  let outline;
  try {
    outline = JSON.parse(readFileSync(input, "utf8"));
  } catch (err) {
    console.error(`error: cannot read the outline ${input}: ${err.message}`);
    return 2;
  }
  let bytes;
  try {
    bytes = buildDeck(outline);
  } catch (err) {
    if (err instanceof OutlineError) {
      console.error(`error: the outline is not valid: ${err.message}`);
      return 2;
    }
    throw err;
  }
  const target = resolve(output);
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, bytes);
  const count = outline.slides.length + 1;
  console.log(`Wrote ${output}: ${count} slides (a title slide and ${count - 1} content slides).`);
  return 0;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exitCode = main(process.argv.slice(2));
}
