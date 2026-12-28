# Interface design

What the page looks like and how it behaves, so that a new screen matches the old ones. The
values live in `crates/app/ui/base.css`; when they change, change this file too.

## Goals

The user's hints (2026-12-26, hints rather than hard rules):

- more useful information on one screen;
- related things side by side, without extra moves between pages;
- clear groups and prominent main numbers;
- small cards rather than bulky blocks;
- fewer actions to reach a result;
- text stays readable and contrast is not traded for density.

## Tokens

| What | Values |
| --- | --- |
| Theme | dark by default, light by choice; every color is `light-dark(light, dark)` |
| Surfaces | `--bg` page, `--card` card, `--in` inset, `--up` pressed or selected, `--line` border |
| Text | `--ink` main, `--dim` secondary |
| Primary action | `--pri` on `--pri2` (`button.main`), one per screen |
| Shared data | `--a`, `--at` (teal): anything from the Base, and the focus ring |
| Elements | `--pyro` … `--dendro` for text and bars, `--*-g` for portrait backgrounds |
| Rarity and quality | `--r1`…`--r5` backgrounds, `--q1`…`--q6` roll quality |
| Type | system UI font 14.5px; serif only for the brand and portrait letters; monospace only for rotation code |
| Numbers | `tabular-nums` wherever numbers are compared (`.num`, `.dps`) |
| Control height | `--h`: 36px, 44px on touch screens |
| Radius | 12px cards, 8px controls, pill for chips and navigation |

Use a token, not a new color or size. A color never carries meaning alone: pair it with an icon,
text or position.

## Layout

- Pages take the whole width. From 1500px large blocks stand side by side (`.split`, `.three`).
- Under 900px two-column blocks stack; under 640px the header wraps and lists tighten.
- The header, the filter row above a list and the team workbench top stay on screen when scrolling.

## Components

Build with the existing pieces instead of new ones.

| Need | Use |
| --- | --- |
| An element | `h(tag, attrs, ...children)` |
| Page title, count, actions | `pageHead` |
| Button with icon and text | `act`; icon only, with a name: `tool` |
| List of choices under a button | `openMenu` (adds a search field when asked) |
| Window over the page | `dialog` and `shut` |
| Short message, with an action such as Undo | `say` |
| Search, filters, count and order above a list | `searchField`, `toggles`, `tally`, `sorter`, `listBar` |
| Long list | `grow` |
| Empty page or nothing found | `blank`, `nothing` |
| Character portrait | `face` |

## Behavior

- Delete at once and offer Undo in the message; do not ask "are you sure".
- What the user owns comes first: a character who wears gear in the inventory joins a team in it, any
  other one in their best build of the Base. The other choice is one press away for the whole team.
- A number is never hidden or passed off as exact when a part of the user's gear is not supported:
  count with the nearest supported thing and say beside the number what was replaced.
- Edits take effect at once; there is no Save button on a team.
- Settings live in one menu in the header.
- Pictures wherever an item is mentioned; the item's card appears on hover, and on click on touch.
- A state worth sharing or returning to is in the address after `#`.
- A filter button shows how many items it would leave.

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
