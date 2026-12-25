# Auro architecture

## Empowered by modularity
The app is a small core plus plugins. Built-in add-ons can be taken out, so
you can delete what you don't want and use AI to expand on Auro.

    apps and add-ons   paint, your plugin ...
    shell              wm: windows, panels, menus
    shared             core, model, io, type, rice, lang
    system             platform (the only OS code)

Features should be context-agnostic, e.g. Timeline that works for both animation and video editing.

## No direct app-to-app dependencies
Apps never link to each other directly, so there's no dependency hell between
them. The only exception is separate bridge scripts, whose sole job is to let
apps talk to each other. Removing an app disables its bridges but never breaks
another app.

## One window system
A shared window-manager-style layout works on a phone, tablet or desktop. It
keeps the codebase small and expands windows edge to edge, so your workflow
gets the most space.

## Lean and AI-friendly
To save tokens and keep the codebase optimized, write as few lines of code as
possible:

- verbose file names, so `ls` is the index and `grep` is the fallback
- files under 1000 lines, so any file is cheap to read
- one folder per feature, so an agent opens only that folder
- .ftl files edited right before git push, instead of wasting tokens as an agent constantly rewrites .ftl files
- no dependencies between apps means that editing one app does not mean editing every other app that depends on it, therefore not wasting tokens