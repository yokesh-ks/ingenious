# Initiatives and releases

Two Workspace pages group work items above the item level (issue #491).
Both sit in the Work sidebar's Workspace section, after Milestones.

## Initiatives

An initiative is a goal, such as "Get paid online", with the epics that
work toward it. Add an epic by its number; an item of any other type is
refused, because an initiative is a plan of epics.

Each epic shows how many of its sub-items are done or cancelled. An epic
with no sub-items counts as one item, itself. The initiative's progress
adds up all its epics this way, so a large epic weighs more than a small
one.

An initiative can have a target date and a description.

## Releases

A release is a version, such as `2.1`, with the items it ships. Add any
item by its number. The release's progress counts the items that are done
or cancelled.

Each release writes notes in Markdown from its done items: bugs under
**Fixes** and everything else under **Changes**, each line with the item's
title and number. Cancelled and unfinished items are left out. Open
**Release notes** on the release to read them and copy them into a
changelog. The headings are in English; edit them after copying if your
changelog uses another language.

## API

| Route | What it does |
| --- | --- |
| `GET`/`POST /api/work-initiatives` | List, or create with `name`, `description`, `target_date` |
| `DELETE /api/work-initiatives/{id}` | Delete one |
| `POST /api/work-initiatives/{id}/items` | Add an epic by `number` |
| `DELETE /api/work-initiatives/{id}/items/{item}` | Take an epic out |
| `GET`/`POST /api/work-releases` | List, or create |
| `DELETE /api/work-releases/{id}` | Delete one |
| `POST /api/work-releases/{id}/items` | Add an item by `number` |
| `DELETE /api/work-releases/{id}/items/{item}` | Take an item out |

Each release in the list carries its `notes`.
