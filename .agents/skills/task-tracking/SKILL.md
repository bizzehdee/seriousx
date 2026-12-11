---
name: task-tracking
description: Delivery phases, tasks, bugs, and their specs and summaries, tracked as GitHub issues on bizzehdee/seriousx - a milestone per phase, an issue per task or bug, the spec in the issue's body written before any work, and the summary as the closing comment - and where user feedback goes, feature requests into a phase and bugs into bug issues. USE FOR planning, adding, reordering, or dropping a delivery phase. USE FOR starting, finishing, or adding a task, or writing a task or bug spec or summary. USE FOR recording a bug the user reports or a feature request the user feeds back. USE FOR deciding whether a phase is done. DO NOT USE FOR describing what the project is for or which features it has - see project-planning. DO NOT USE FOR diagnosing a bug - see elimination-debugging. DO NOT USE FOR a session-only to-do list that nothing reads afterwards.
---

<!-- Adapted for this repository on 2026-12-11, at the owner's request, from
     the agent-framework standard (version ff46f3c4), which kept tasks in
     task.md, tasks/, specs/ and summaries/. Regenerating the standards would
     bring that version back: keep this one. -->

# Task tracking

Phases, tasks and bugs live on GitHub, in the issues of
[bizzehdee/seriousx](https://github.com/bizzehdee/seriousx/issues), not in the
repository. Use the GitHub CLI: `gh issue`, `gh api repos/bizzehdee/seriousx/milestones`.

The repository is public, and so is every issue and comment. Never put a secret,
a token, a sign-in code, a console's name or ID, a network address, ICE
credentials, SDP, a user's name, email or gamertag, or a local path that holds
one, in an issue's title, body, comment or label, including in pasted logs
([[secure-engineering]]). Before publishing, read the text for these.

Opening, editing, commenting on and closing issues publishes text. The owner
asked on 2026-12-11 for the work to be tracked there; still say in chat each issue
you open or close, with its number.

## Issue forms

Every issue starts from one of the forms in `.github/ISSUE_TEMPLATE/`, whoever opens
it: the owner, an agent or the public. Blank issues are off on the website.

| Form | Label | Headings of the body |
|---|---|---|
| Bug report | `bug` | `### What happened`, `### What you expected`, `### Steps to reproduce`, `### SeriousX version`, `### Operating system`, `### System details`, `### Log`, `### Private data` |
| Feature request | `enhancement` | `### What you would like`, `### Why`, `### Alternatives`, `### Private data` |

- `gh issue create` does not fill a form. An agent writes the same headings, in
  the same order, in the body it passes, and leaves out a heading it has nothing
  for only when the form does not require it. `### Private data` holds the
  form's checkbox, ticked: `- [x] I removed every token, ...` as the form words it.
- The spec goes below the form's headings, as `## Spec` (see Specs).
- Change a form only with the owner's agreement; this table follows the forms.

## Titles and descriptions

- Every issue has a real title: a short name for the bug or the task, as a
  reader scanning the issue list needs it, such as "Sound drifts behind the
  picture after a system sound" or "Settings in a session". Never a sentence
  cut short, a copy of the description's first line, a placeholder, or a bare
  number or prefix. A bug's title says what goes wrong; a task's says what it
  delivers. Keep it under about 80 characters.
- Every issue has a description when it is opened: the form's headings, filled
  in so that a reader understands the bug or the task without asking. A title
  alone is never an issue.
- The spec is added to the description later, when the work is about to start
  (see Specs): edit the issue's body and append `## Spec` below the form's
  headings. Until then the description stands alone.

## Delivery phases

Each phase is a milestone, titled `Phase <n>: <name> (M<x>)`. Its description
holds, in this order:

| Section | Holds |
|---|---|
| `## Goal` | One paragraph. Link the features it delivers in `docs/features.md`; do not restate them. |
| `## Done when` | Measurable conditions that end the phase. |
| `## Open questions` | Every undecided item in the phase, and who must decide it. Left out when there are none. |

- The milestone is the single source of truth for a phase's goal and status:
  open while planned or in progress, closed when done. A dropped phase is closed
  with `Dropped:` and the reason at the top of its description.
- Number phases from 1. Never renumber a phase or reuse its number. Milestone
  numbers 1 to 12 are phases 1 to 12; a phase added later takes the next number.
- Derive phases and tasks only from a plan that has passed its review for
  ambiguity, contradiction, and missing context ([[project-planning]]).
- Phases and their goals are the user's decision. Propose them; do not add,
  reorder, or drop one on your own initiative.
- Close a milestone only when every issue in it is closed and every Done when
  condition holds.

## Tasks

Each task is an issue labelled `task`, in its phase's milestone. A task is opened
with the Feature request form's headings. A feature request from the public
becomes a task when the owner accepts it: add the `task` label and the milestone
then. A request the owner declines is closed as not planned, with the reason.

- Issues #1 to #163 are tasks T1 to T163, moved from the old task documents; their
  titles keep the `T<n>:` prefix, and T<n> is issue #n. Issues #164 to #191 are
  bugs B1 to B28. A new task or bug has no prefix: its issue number names it
  everywhere, as `#<n>`.
- Each task is small enough to finish and commit alone ([[git-and-commits]]).
- Open the issue before starting the task. Show the user the tasks you drafted
  for a phase before working through them.
- Close a task only when it is done and its tests pass ([[testing-standards]]).
- An open task that waits on something outside the project carries the label
  `blocked`, with what it waits on in a comment.

## Specs

Before producing any work on a task or a bug, write its spec in the issue's body,
under the task's statement or the bug's report, as a `## Spec` section.

Reading code and investigating come first; for a bug, so does its diagnosis,
including a temporary change made to test a named candidate
([[elimination-debugging]]). No other code, test, configuration, or file change
for the work comes before its spec.

Specs and summaries are documentation. They record the work; neither is an
approval step, and neither is a condition for closing an issue.

- You always write them for your own work. They are your duty, not a gate on
  anyone else's.
- A missing spec or summary never blocks work. When a human worked on an issue
  without one, carry on: write the spec before your own work on it, and the
  summary when it ends. Never require a human to write one.
- When the user tells you not to write a spec or a summary, do not write it, and
  carry on without it.

A spec holds, in this order, as `###` sections under `## Spec`:

| Section | Holds |
|---|---|
| Source | A task: its phase's milestone, and the features it serves in `docs/features.md`. A bug: its confirmed root cause, and the evidence that confirmed it. The user's decisions it carries out. |
| Scope | Two lists: in scope, and explicitly out of scope. |
| Units of work | Numbered. Each names what changes, the files or modules it touches, the tests that prove it, and its own Done when. Each is small enough to commit alone ([[git-and-commits]]). For a bug, the first unit is the regression test that fails for the reported reason ([[testing-standards]]). |
| Done when | Measurable conditions that end the work. |

- A spec is fully scoped and refined: a reader could carry out every unit without
  asking. No unit says "etc.", "as needed", "and so on", or "TBD".
- A spec holds no open question. Ask the user about anything undecided before
  writing the spec, and record the answer in the plan document that owns it
  ([[project-planning]]).
- A spec covers its issue and nothing more. Work beyond it becomes a new task,
  proposed to the user, or a new bug.
- Never edit the spec once its first unit of work has begun. Where the work
  differs from it, record the deviation in the summary. A later step of the same
  work, such as the next step of a diagnosis, goes in a comment headed
  `## Spec, step <n>`.
- Commit messages name the issue they work on, as `#<n>`.

## Summaries

When work on an issue ends, post its summary as a comment, then close the issue:
as completed when the task is done or the bug fixed, as not planned when the
task is dropped or the bug will not be fixed. Work that never began gets no
summary.

A summary is a comment that starts `## Summary` and holds, in this order, as `###`
sections:

| Section | Holds |
|---|---|
| Work carried out | One entry per unit of work in the spec, by its number: what was done, the files changed, the tests added, and the commits. |
| Deviations from the spec | Every deviation, or `None.`, or `No spec.` when the work had none. |
| Verification | The tests and checks run, and their observed results ([[testing-standards]]). |
| Follow-up | Every task or bug raised by the work, by its issue number, or `None.` |

- A deviation is any difference between the spec and the work done: a unit,
  scope item, or Done when condition added, dropped, or done differently. Name
  each one explicitly: what the spec said, what was done instead, and why.
- Never leave a deviation out, and never describe one as if the spec had said it.
  `None.` is a claim that the work matched the spec exactly.
- Report results as observed. An unverified result is labelled unverified.
- Post the summary once the last unit of work is committed and pushed, so that
  the commits it names exist on GitHub. Until the owner asks for a push, keep the
  issue open and the summary unposted, and say so.
- Write a summary once. Never rewrite it afterwards: a later change to the work is
  a new task or bug, with its own spec and summary.

## Feature requests and bugs

Classify each change the user feeds back before recording it. A bug is behaviour
that contradicts the plan or the user's stated expectation of delivered work. A
feature request asks for behaviour the plan does not describe. When the user's
description fits both, ask which it is.

- A feature request becomes a task issue in the current phase's milestone, or in
  the phase the user names. The current phase is the open milestone with the
  lowest number that has work started or planned next. When every milestone is
  closed, propose a new phase. Agree the feature entry first ([[project-planning]]).
- Every bug is an issue labelled `bug`, with no milestone. A defect in a task not
  yet closed is part of that task, not a bug.
- Record a bug before starting to fix it. Diagnose it by elimination
  ([[elimination-debugging]]), write its spec (see Specs), then fix it with a
  regression test ([[testing-standards]]).

## Bug issues

A bug's body is the Bug report form's headings, then its spec. When an agent
records a bug the owner reported in chat, `### What happened` starts with the
owner's words, with anything private removed.

- The diagnosis, its candidates and what ruled each in or out, goes in a
  comment headed `## Diagnosis` before the spec is written; it is the spec's
  Source.
- Evidence found after the spec, such as a new log, goes in a comment, with its
  date.
- A bug is fixed when the regression test fails without the fix and passes with
  it. Close it as completed then, unless it still needs the owner's check on a
  machine or a controller: then label it `awaiting check` and leave it open until
  the owner reports the check.
- `won't fix` is the user's decision: close the issue as not planned, with the
  reason in a comment.
- Never delete an issue: closing keeps the record that it happened.

## Checklist

- [ ] Every phase and task derives from a plan that passed its review.
- [ ] Every issue has a real title and a description that details it.
- [ ] Every phase is a milestone whose state matches reality.
- [ ] Every task worked on is an issue labelled `task`, in its phase's milestone.
- [ ] Every started task and every bug fix had its spec in its issue's body before any other work on it.
- [ ] Every spec is fully scoped, holds no open question, and was not edited after work began.
- [ ] Every ended issue has its summary comment, naming every deviation from the spec or stating `None.`
- [ ] Every closed task is done and its tests pass.
- [ ] Every feature request is a task issue in the current phase's milestone or the one the user named.
- [ ] Every bug the user reported is an issue labelled `bug`, with no milestone.
- [ ] Every fixed bug has a regression test that fails without the fix.
- [ ] No issue, comment or title holds a secret or a personal or private datum.
