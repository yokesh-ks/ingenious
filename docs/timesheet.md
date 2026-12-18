# Timesheet

The Timesheet page (Work → Timesheet) shows the time logged on work items
for one day or one week (Monday to Sunday), by item and by day, with totals
for each item, each day and the whole range. Days follow the device's time
zone: the screen sends its offset from UTC with each request.

## Approval

Each time entry is a draft, submitted or approved.

- **Submit for approval** sends every draft entry in the range for approval.
- **Approve all submitted** approves every submitted entry in the range. Each
  submitted entry can also be approved on its own.
- **Send back** returns a submitted or approved entry to draft.
- An approved entry can't be changed or deleted until it is sent back.
  Changing a submitted entry returns it to draft.

## Export

**Download CSV** and **Download Excel** save the range as a file named
`timesheet-FROM-TO.csv` or `.xlsx`, one row per entry with its date, item,
title, minutes, hours, note and status. Cells that start like a formula are
defused in the CSV.

## API

| Method | Path | What it does |
| --- | --- | --- |
| GET | `/api/timesheet?from&to&offset` | The timesheet for a range of at most 31 days |
| POST | `/api/timesheet/submit` | Submit the range's drafts (`{from, to, offset}`) |
| POST | `/api/timesheet/approve` | Approve the range's submitted entries |
| POST | `/api/worklogs/{id}/approve` | Approve one submitted entry |
| POST | `/api/worklogs/{id}/send-back` | Return one entry to draft |
| GET | `/api/timesheet/export?from&to&offset&format=csv\|xlsx` | Download |

`from` and `to` are `YYYY-MM-DD`; `offset` is the device's minutes ahead of
UTC (from -840 to 840).

Adding or changing an entry on an item also accepts `duration` (minutes)
and `description` (note), the field names Plane's worklog API uses. Those
names were written from the PRD's note on Plane's shape; Plane's own
documentation wasn't checked when this was built.
