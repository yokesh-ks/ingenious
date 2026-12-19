# Reviewer configuration

Reviewer (PRD 2.0 §12) reviews pull requests with an AI model. Its
configuration is on the Reviewer page and in Settings → Reviewer; both
edit the same settings (`GET` and `PUT /api/reviewer/config`).

- **Provider:** GitHub or GitLab. Reviewer reads repositories through
  the connection in Settings → GitHub or Settings → GitLab (a personal
  access token); without it, the page asks you to connect. Changing the
  provider clears the selected repositories, because names belong to one
  provider. See [GitLab](#gitlab).
- **Review pull requests automatically:** the master toggle. Nothing is
  reviewed while it is off.
- **Repositories:** all that the connection can reach, or the ones you
  tick. The list comes from GitHub (`GET /api/reviewer/repos`, up to 1,000
  repositories). With reviews on, Selected needs at least one repository.
- **Model and thinking effort:** the default model for new sessions, unless
  you choose one.
- **Fail the pull request check at:** the lowest severity of finding that
  fails the check, from Critical to any finding, or Never.
- **Review style:** Strict, Balanced, Lenient or Roast.
- **Follow REVIEW.md**, **Skip pull requests opened by bots** and
  **Resolve threads that a later push fixes:** on unless turned off.
- **Guideline repositories:** `owner/name` repositories (on GitLab,
  `group/project` paths) whose guidelines reviews may read, one per line.
- **Focus areas:** what reviews look at most, separated by commas.
- **Skipped branches:** branch names, one per line, where `*` stands for
  any characters (`release/*`, `*-wip`). Pull requests from these branches
  are not reviewed.

Save Configuration checks the fields and tidies the lists (blank lines and
repeats go); a field that fails a check is named and nothing is saved.

## Repository overrides

Under **Repository overrides**, add a repository by its `owner/name` and
change only the fields it needs. Each field shows the default it follows;
**Override** starts from that default, and **Clear** goes back to it. A
list you override replaces the default list rather than adding to it.
Remove drops the repository's overrides, and an override that changes
nothing is dropped when you save.

A review of that repository uses the defaults with its overrides on top.
`GET /api/reviewer/effective?repo=owner/name` returns that merged
configuration, and the repository name matches whatever its case.

Reviews themselves are described in [Automatic reviews](reviews.md), and
what they remember in [Review memory](memory.md). How reviews move week by
week is in [Review metrics](metrics.md).

## GitLab

Settings → GitLab connects GitLab.com or a self-managed GitLab (#544).
Paste a personal access token with the `api` scope and, for a
self-managed GitLab, its address (`https://git.example.com`; a trailing
`/api/v4` is dropped). The token is checked with `GET /api/v4/user` and
stored encrypted; `GET`, `PUT` and `DELETE /api/settings/gitlab` read,
set and remove it.

With GitLab chosen as the provider:

- **Repositories** lists the projects the token is a member of, by path,
  subgroups included (`acme/platform/web`); `GET
  /api/reviewer/repos?provider=gitlab` reads them.
- Open merge requests of the watched projects get a job for each new head
  commit, like pull requests; drafts, merge requests by project or group
  access-token bots and skipped source branches are left alone.
- A review reads the merge request's changes and the project's REVIEW.md,
  posts each finding on its line as a discussion, and posts the summary as
  a note. A finding GitLab will not place on its line is listed in the
  summary. GitLab has no "request changes" review, so a finding that fails
  the gate opens the summary with **Changes requested**.
- The metrics read merge requests' opening and merge times from GitLab.

Reviewer memory's GitHub thread capture and REVIEW.md import stay
GitHub-only, and memory entries for a project in a subgroup can only be
global.
