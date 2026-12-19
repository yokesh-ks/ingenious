# Work dashboards and analytics

Two Workspace pages in the Work sidebar chart your work items as they
change (issue #493).

## Dashboards

A dashboard is a named set of widgets. Create one with **New dashboard**,
then add widgets with **Add widget**. Each widget has buttons to move it up
or down and to remove it, and the order is saved with the dashboard. With
more than one dashboard, buttons above the widgets switch between them.

The widgets are:

- **Item count**: how many live items there are and how many are still
  open, meaning not done or cancelled.
- **Items by state** and **Items by priority**: a bar for each state or
  priority.
- **Cycle burn-up**: for one cycle, the items in it (scope) and the ones
  done or cancelled, day by day from the cycle's first day to its last day
  or today, whichever is sooner. Pick the cycle when you add the widget.
- **Created and finished**: items created against items finished each day
  over the last 30 days.

Archived and deleted items are not counted.

## Analytics

The Analytics page shows the item count, the two bar charts and the
created against finished trend, over the last 7, 30 or 90 days.

## How the numbers are worked out

- An item counts as finished on the day its state moved to done or
  cancelled from any other state. Moving between done and cancelled is no
  new finish, and an item reopened and finished again counts again.
- A burn-up replays each item's recorded state changes to know where it
  stood at the end of each day. The scope counts items that existed by
  then and are in the cycle now, because the app does not record when an
  item joined a cycle.
- Days are counted in UTC, so near midnight a change may fall on the day
  before or after your local day.

## API

| Method and path | What it does |
| --- | --- |
| `GET /api/work-analytics?days=30` | Counts, buckets and the daily trend (1 to 365 days) |
| `GET /api/work-cycles/{id}/burnup` | A cycle's burn-up points |
| `GET /api/work-dashboards` | Every dashboard |
| `POST /api/work-dashboards` | Creates a dashboard from a name and widgets |
| `PUT /api/work-dashboards/{id}` | Saves a dashboard's name and widgets in order |
| `DELETE /api/work-dashboards/{id}` | Deletes a dashboard |

A dashboard holds at most 24 widgets, and a burn-up widget must name a
cycle.
