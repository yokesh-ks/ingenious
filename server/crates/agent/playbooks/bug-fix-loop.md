---
name: bug-fix-loop
title: Bug Fix Loop
description: Reproduce a bug, find its cause, patch it, test it and open a pull request.
version: 1
tags: code, git
---

Take one bug from report to pull request. Describe the bug in the first
message of the run.

## Reproduce the bug

Write the smallest test or script that shows the bug, run it and confirm
that it fails for the reason described.

## Investigate the cause

Read the code the failing test touches and explain the root cause in a few
sentences, with the files and lines involved.

## Patch the code

Make the smallest change that fixes the root cause. Do not change
unrelated code.

## Run the tests

Run the new test and the project's test suite. Fix anything the patch
broke, and say what was run and what passed.

## Open a pull request [risky]

Commit the change on a new branch, push it and open a pull request whose
description says what was wrong, why, and how it was tested.
