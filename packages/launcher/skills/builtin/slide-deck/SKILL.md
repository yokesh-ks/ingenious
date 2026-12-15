---
name: slide-deck
description: Make a PowerPoint slide deck (.pptx) with speaker notes from an outline. Use when the user asks for a presentation, a deck or slides.
---

# Slide deck

You write the deck's content; a script in this skill's folder turns it into
a `.pptx` file. The script runs with the shell tool, like any command, so it
writes only inside the working folder.

## 1. Outline

Work out the deck before writing anything:

- Who it is for and what they should take away. Ask the user only when the
  request leaves the subject unclear.
- How many slides. Use the number the user asked for; otherwise about one
  slide per main point, usually 5 to 10. "A five-slide deck" means five
  slides in all, the title slide included.
- One message per slide, in its title. Keep titles under about 8 words.

## 2. Slides

Write the outline as a JSON file in the working folder, such as
`deck-outline.json`:

```json
{
  "title": "Q3 plan",
  "subtitle": "Product team, October",
  "notes": "Welcome. Today: where we are and what we ship next.",
  "slides": [
    {
      "title": "We ship the web app first",
      "bullets": [
        "Launch on 14 November",
        { "text": "Two teams", "sub": ["Web: four people", "Server: three people"] }
      ],
      "notes": "Stress that the date is fixed; scope moves instead."
    }
  ]
}
```

- `title` and `subtitle` make the title slide; `slides` are the content
  slides after it, so the deck has one slide more than `slides` lists.
- `bullets`: at most 6 per slide, each a short phrase rather than a
  sentence. A bullet may be `{ "text", "sub" }` with up to 4 sub-bullets.
  A slide may have no bullets.

## 3. Speaker notes

Give every slide `notes`: what the presenter says, in 2 to 5 sentences of
plain speech, with the detail the bullets leave out. The title slide's notes
are the top-level `notes`.

## 4. Build

Run the script from this skill's folder, with the outline and the deck's
path in the working folder:

```sh
sh "<this skill's folder>/scripts/build-deck.sh" deck-outline.json q3-plan.pptx
```

- It prints how many slides it wrote. On an outline error, fix the JSON
  and run it again.
- If it exits with code 127, Node.js is missing or too old. Do not try
  another way to make the deck: tell the user that the slide-deck skill
  needs Node.js 18 or later and pass on the install steps the script
  printed. Keep the outline file so the deck can be built once Node.js is
  installed.

## 5. Present

When the `present_files` tool is available, call it with the `.pptx` so the
deck shows as a result card that opens in the file tab. Otherwise give the
deck's path in your reply as a link, such as `[q3-plan.pptx](q3-plan.pptx)`.
Then summarise the deck in a sentence or two. Leave the outline file in
place, so the deck can be changed and built again.
