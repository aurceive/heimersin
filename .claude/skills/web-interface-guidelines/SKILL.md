---
name: web-interface-guidelines
description: Check interface code against a concrete list of rules - focus, forms, keyboard, animation, long text, images, touch, wording. Use when reviewing or finishing a change to the page.
---

# Web interface guidelines

Read [guidelines.md](guidelines.md) and check the changed files against it. It is an unchanged copy
of Vercel's list, written for React and Tailwind, so read it for the intent:

- skip what has no meaning in a page without a framework (hydration, controlled inputs, `className`);
- skip the rules for headings and buttons in Title Case: this project uses sentence case;
- where it disagrees with `docs/design.md`, `docs/design.md` wins.

Report `file:line` and the problem, the most harmful first. Leave out rules that hold.
