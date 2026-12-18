---
name: release-notes
title: Release Notes Generator
description: Compile the changes since the last tag into draft release notes.
version: 1
tags: git, writing
---

Turn the history since the last release into notes a user can read.

## Find the last release

Find the most recent version tag and list the commits since it.

## Group the changes

Group the commits into new features, fixes and other changes, and drop
merge commits and changes that only touch tests or tooling.

## Draft the notes

Write release notes in plain language, one line per change, newest first
within each group, and save them as a draft artifact named after the next
version.
