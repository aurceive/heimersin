# Interface design

What makes a new screen match the old ones. Exact values live in `crates/app/ui/base.css` and the
ready pieces in `crates/app/ui/base.js`; this file says how to choose between them.

## Goals

These are directions, not hard rules:

- more useful information on one screen;
- related things side by side, without extra moves between pages;
- clear groups and prominent main numbers;
- small cards rather than bulky blocks;
- fewer actions to reach a result;
- text stays readable and contrast is not traded for density;
- the site is recognizable: other programs are a model until we can do better, not a look to copy.

## Look

- Use the existing colors, sizes and components before adding new ones. If something new is needed,
  make it a shared one.
- One primary action per screen.
- Shared data from the Base has its own color, so that it is not mistaken for the user's own.
- A color never carries meaning alone: pair it with an icon, text or position.
- Numbers that are compared line up.
- Show a picture wherever a game item is mentioned.
- A screen is ready when it works in both themes and in English and Russian. Other languages
  may come later, so do not rely on a label being short.

## Layout

- Pages use the whole width: large blocks stand side by side on a wide screen and stack on a narrow one.
- What the user needs while scrolling (navigation, filters, the main number) stays on screen.

## Behavior

- Edits take effect at once. Prefer Undo to "are you sure".
- What the user owns comes first; the best known alternative is one press away.
- A number is never passed off as exact when something was replaced or left out: show it and say
  beside it what is different.
- A difference names what it is compared with, in words on the screen and not in a tooltip.
- A state worth sharing or returning to is in the address.
- One of many things that have a picture (a set, a stat, a character) is chosen in a window of tiles, not in
  a long list: a picture is found faster than a line of text. Short menus of actions stay menus.
- Characters, weapons and artifact sets are listed from the newest, not by name: players know the order of
  release and look for new things most often. An order with a meaning of its own (damage, level, rarity) goes
  first, and the release breaks its ties. A name is found through search.
- A choice shows what it leads to before it is made, for example how many items a filter leaves.

## States

Every screen or block needs:

- loading: a placeholder of about the final size, so the page does not jump;
- empty: what this place is for and a button that fills it;
- nothing found: a way to reset the filters;
- error: what failed and what to do next;
- disabled: only when the reason is visible nearby.

## Screen checklist

- [ ] The main task is visible without scrolling at 1440×900.
- [ ] No horizontal page scroll at 375px; nothing clipped at 320px or at 200% zoom.
- [ ] Every control has a name, a visible focus ring and works from the keyboard.
- [ ] Escape closes menus and dialogs and focus returns to the opening button.
- [ ] Dark and light themes both readable; text contrast at least 4.5:1.
- [ ] English and Russian both fit.
- [ ] All the states above exist.
- [ ] Works on the site, not only in the local app.
