'use strict';
// Icons. Drawn here with simple shapes, except for elements and weapon types: those are the game's own (tools/images.py).
// Loaded before the other files; `h` from base.js is used when called.

const SHAPES = {
  // stats
  hp: '<path d="M12 2C8.2 7 5 10.8 5 15a7 7 0 0 0 14 0c0-4.2-3.2-8-7-13Zm0 4.600c2.5 3.5 4.6 6 4.6 8.400H7.400c0-2.4 2.1-4.9 4.6-8.400Z"/>',
  atk: '<path d="m21 3-1.3 5.3-8.6 8.6-4-4L15.7 4.3 21 3ZM5.7 13.200l5.1 5.1-1.6 1.6-1.5-1.5-2.9 2.9-2.1-2.1 2.9-2.9-1.5-1.5 1.6-1.600Z"/>',
  def: '<path d="M12 2.2 20 5v6.300c0 5-3.3 8.7-8 10.5-4.7-1.8-8-5.5-8-10.500V5l8-2.800Zm0 2.700v14.100c3.4-1.5 5.5-4.2 5.5-7.700V6.800L12 4.900Z"/>',
  em: '<g fill="none" stroke="currentColor" stroke-width="2.3"><circle cx="12" cy="7.4" r="4.1"/><circle cx="7.1" cy="15.9" r="4.1"/><circle cx="16.9" cy="15.9" r="4.1"/></g>',
  er: '<path fill="none" stroke="currentColor" stroke-width="3" d="M18.9 9.300A7.4 7.4 0 1 1 12 4.6"/><path d="M11.5 1v7.200L16.6 4.600Z"/>',
  cr: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" d="m4 4 8 3.200L20 4l-3.2 8 3.2 8-8-3.200L4 20l3.2-8L4 4Z"/>',
  cd: '<path d="m3 3 9 3.400L21 3l-3.4 9L21 21l-9-3.400L3 21l3.4-9L3 3Z"/>',
  heal: '<path d="M9.3 3h5.400v6.300H21v5.400h-6.300V21H9.300v-6.300H3V9.300h6.300V3Z"/>',
  phys: '<path d="M12 2.5 14.2 9l6.8-1.300L15.8 12l5.2 4.3-6.8-1.300L12 21.5 9.8 15 3 16.3 8.2 12 3 7.7 9.8 9 12 2.500Z"/>',
  // artifact slots
  flower: '<g><ellipse cx="12" cy="6.3" rx="3.1" ry="4.3"/><ellipse cx="12" cy="6.3" rx="3.1" ry="4.3" transform="rotate(72 12 12)"/><ellipse cx="12" cy="6.3" rx="3.1" ry="4.3" transform="rotate(144 12 12)"/><ellipse cx="12" cy="6.3" rx="3.1" ry="4.3" transform="rotate(216 12 12)"/><ellipse cx="12" cy="6.3" rx="3.1" ry="4.3" transform="rotate(288 12 12)"/></g>',
  plume: '<path d="M20.5 3C12.5 3.3 7 7.5 6 15l-3 5 1.5 1L7.6 17.700C15 17 20.3 12 20.5 3ZM8.3 15.200C10 11.5 12.7 8.6 16.2 6.700c-2.3 2.9-4.6 5.6-7.9 8.500Z"/>',
  sands: '<path d="M5.5 2.500h13V5H17c0 3.3-1.3 5.3-3.3 7 2 1.7 3.3 3.7 3.3 7h1.500v2.500h-13V19H7c0-3.3 1.3-5.3 3.3-7C8.3 10.3 7 8.3 7 5H5.500V2.500Zm3.9 5h5.200c.3-.8.4-1.6.4-2.500H9c0 .9.1 1.7.4 2.500ZM9.3 19h5.400c-.4-1.5-1.3-2.7-2.7-3.8-1.4 1.1-2.3 2.3-2.7 3.800Z"/>',
  goblet: '<path d="M6 3h12v2h3c0 4-1.5 6.3-4.2 7.2-.8 1.5-2 2.5-3.6 2.900V18H16v3H8v-3h2.800v-2.900c-1.6-.4-2.8-1.4-3.6-2.900C4.5 11.3 3 9 3 5h3V3Zm0 4H5.100c.2 1.1.6 1.9 1.2 2.500C6.1 8.7 6 7.9 6 7Zm12 0c0 .9-.1 1.7-.3 2.5.6-.6 1-1.4 1.2-2.500H18Z"/>',
  circlet: '<path d="m12 4 3.3 6 5.7-3.500L19 18H5L3 6.5 8.7 10 12 4Zm0 8.200L10.2 14l1.8 1.8 1.8-1.8-1.8-1.800Z"/>',
  // sections
  base: '<path d="M12 2.500c4.7 0 8 1.5 8 3.500s-3.3 3.5-8 3.500S4 8 4 6s3.3-3.5 8-3.500ZM4 8.900c1.7 1.5 4.6 2.3 8 2.300s6.3-.8 8-2.300V12c0 2-3.3 3.5-8 3.500S4 14 4 12V8.900Zm0 6c1.7 1.5 4.6 2.3 8 2.300s6.3-.8 8-2.300V18c0 2-3.3 3.5-8 3.500S4 20 4 18v-3.100Z"/>',
  people: '<path d="M8.5 11.500a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7Zm7.5 0a3 3 0 1 0-1.2-5.8 5.5 5.5 0 0 1-.6 5.200c.5.4 1.1.6 1.8.6ZM1.5 19c0-3.5 3-5.5 7-5.500s7 2 7 5.500v.5h-14V19Zm16 .5h5V19c0-3-2.3-5-6-5.3 1 1.2 1.5 2.7 1.5 4.3 0 .6-.2 1-.5 1.500Z"/>',
  blade: '<path d="m21 3-1.3 5.3-8.6 8.6-4-4L15.7 4.3 21 3ZM5.7 13.200l5.1 5.1-1.6 1.6-1.5-1.5-2.9 2.9-2.1-2.1 2.9-2.9-1.5-1.5 1.6-1.600Z"/>',
  team: '<path d="M12 11a3.3 3.3 0 1 0 0-6.6 3.3 3.3 0 0 0 0 6.600Zm-6.8 1a2.4 2.4 0 1 0 0-4.8 2.4 2.4 0 0 0 0 4.800Zm13.6 0a2.4 2.4 0 1 0 0-4.8 2.4 2.4 0 0 0 0 4.800ZM6 18.500c0-3.3 2.5-5.3 6-5.300s6 2 6 5.300v.500H6v-.500Zm-5.5 0c0-2.6 1.8-4.2 4.6-4.300A7 7 0 0 0 4 18.500v.500H.5v-.500Zm23 0c0-2.6-1.8-4.2-4.6-4.300A7 7 0 0 1 20 18.500v.500h3.500v-.500Z"/>',
  gear: '<path fill-rule="evenodd" d="m13.9 2 .5 2.7 1.7.7L18.4 4l2 2.5-1.5 2.2.5 1.8 2.6.8-.2 3-2.6.5-.8 1.7 1.3 2.4-2.4 1.8-2.2-1.5-1.7.6-.8 2.600h-3.100l-.6-2.7-1.7-.7-2.3 1.5-2-2.4 1.4-2.3-.5-1.700L2 13.300l.1-3 2.7-.6.7-1.700L4.2 5.6 6.6 3.800l2.2 1.5 1.7-.6.8-2.700h2.600ZM12 8.300a3.7 3.7 0 1 0 0 7.4 3.7 3.7 0 0 0 0-7.400Z"/>',
  // actions
  search: '<path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" d="M10.5 17a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13Zm4.8-1.700L20 20"/>',
  plus: '<path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" d="M12 5v14M5 12h14"/>',
  close: '<path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" d="m6 6 12 12M18 6 6 18"/>',
  check: '<path fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" d="m5 12.5 4.7 4.700L19 7.5"/>',
  down: '<path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" d="m7 10 5 5 5-5"/>',
  arrow: '<path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" d="M12 5v14m-6-6 6 6 6-6"/>',
  back: '<path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" d="M19 12H5m6-6-6 6 6 6"/>',
  sort: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M8 19V5M4.5 8.5 8 5l3.5 3.500M16 5v14m-3.5-3.500L16 19l3.5-3.5"/>',
  tune: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" d="M4 7h7m4 0h5M13 4.500v5M4 12h3m4 0h9M9 9.500v5M4 17h9m4 0h3m-5-2.500v5"/>',
  undo: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M5 5v5h5M5.5 10A7.5 7.5 0 1 1 5 14.5"/>',
  redo: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M19 5v5h-5M18.500 10A7.500 7.500 0 1 0 19 14.500"/>',
  upload: '<path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" d="M12 16V4M7.5 8.5 12 4l4.5 4.500M5 20h14"/>',
  download: '<path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" d="M12 4v12m-4.5-4.500L12 16l4.5-4.500M5 20h14"/>',
  lock: '<path d="M7 10V8a5 5 0 0 1 10 0v2h1.500v11h-13V10H7Zm2.3 0h5.400V8a2.7 2.7 0 0 0-5.4 0v2Z"/>',
  unlock: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" d="M6.5 11h11v9h-11v-9Zm2-.2V8a3.5 3.5 0 0 1 6.8-1.2"/>',
  bin: '<path fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" d="M4.5 6.500h15M9.5 6V4h5v2M6.5 6.500l.8 13.500h9.400l.8-13.500M10 10.500v6m4-6v6"/>',
  bag: '<path fill-rule="evenodd" d="M8 7V4h8v3h5v5.500h-7.500V11h-3v1.500H3V7h5Zm2 0h4V6h-4v1Zm-7 7h7.500v1.500h3V14H21v6H3v-6Z"/>',
  star: '<path d="m12 2.8 2.8 6 6.5.8-4.8 4.5 1.2 6.500L12 17.400l-5.7 3.2 1.2-6.5-4.8-4.5 6.5-.8L12 2.800Z"/>',
  swap: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="M4 8.500h14m-3.5-3.500L18 8.5 14.5 12M20 15.500H6M9.5 12 6 15.5 9.5 19"/>',
  heart: '<path d="M12 20.500 4.2 12.8a5 5 0 0 1 7-7.100l.8.8.8-.8a5 5 0 0 1 7 7.100L12 20.500Z"/>',
  heartless: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" d="M12 20 4.7 12.7a4.6 4.6 0 0 1 6.5-6.500l.8.8.8-.8a4.6 4.6 0 0 1 6.5 6.500L12 20Z"/>',
  twins: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" d="M9 9h11v11H9V9Zm-3 6H4V4h11v2"/>',
  next: '<path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" d="m10 7 5 5-5 5"/>',
  link: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" d="m9.5 14.5 5-5M11 7l2.200-2.200a4.200 4.200 0 0 1 6 6L17 13M13 17l-2.200 2.200a4.200 4.200 0 0 1-6-6L7 11"/>',
  image: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" d="M4 5h16v14H4V5Zm0 11 4.500-4.500 4 4 2.500-2.500 5 5M15.500 9.200h.010"/>',
  up: '<path fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" d="M12 19V5m-6 6 6-6 6 6"/>',
  paste: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" d="M9 5H5v16h14V5h-4M9 3h6v4H9V3ZM12 10.500v6.500M9 14l3 3 3-3"/>',
  copy: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" d="M9 9h11v11H9V9ZM6 15H4V4h11v2"/>',
  pencil: '<path fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" d="m4 20 .8-4.200L16.500 4.100l3.400 3.400L8.200 19.200 4 20Zm10.500-13.900 3.400 3.400"/>',
  dots: '<path d="M12 7.500a1.800 1.800 0 1 0 0-3.600 1.800 1.800 0 0 0 0 3.600Zm0 6.300a1.800 1.800 0 1 0 0-3.600 1.800 1.800 0 0 0 0 3.600Zm0 6.300a1.800 1.800 0 1 0 0-3.600 1.800 1.800 0 0 0 0 3.600Z"/>',
  cards: '<path d="M4 4h7v7H4V4Zm9 0h7v7h-7V4ZM4 13h7v7H4v-7Zm9 0h7v7h-7v-7Z"/>',
  rows: '<path d="M4 5h16v3.500H4V5Zm0 5.300h16v3.500H4v-3.500Zm0 5.200h16V19H4v-3.500Z"/>',
  user: '<path d="M12 12a4.3 4.3 0 1 0 0-8.6 4.3 4.3 0 0 0 0 8.600ZM3.8 20c0-3.8 3.5-6 8.2-6s8.2 2.2 8.2 6v.600H3.800V20Z"/>',
};
const SVG = 'http://www.w3.org/2000/svg';
/** An icon of the text's size and color. It says nothing to a screen reader: the words beside it or the button's name do. */
function icon(name, cls = '') {
  if (!SHAPES[name]) return maskIcon(name, cls);
  const e = document.createElementNS(SVG, 'svg');
  e.setAttribute('viewBox', '0 0 24 24');
  e.setAttribute('class', 'i ' + cls);
  e.setAttribute('aria-hidden', 'true');
  e.innerHTML = SHAPES[name]; // our own markup from the table above, never data
  return e;
}
const ELEMENTS = ['pyro', 'hydro', 'electro', 'cryo', 'anemo', 'geo', 'dendro'];
/** Elements keep the element's color; weapon types are painted with the text's. */
const maskIcon = (name, cls) => h('i', {class: 'i ' + cls, 'aria-hidden': 'true', style: `${ELEMENTS.includes(name) ? `color:var(--${name});` : ''}background:currentColor;-webkit-mask:url(/img/icons/${name}.webp) center/contain no-repeat;mask:url(/img/icons/${name}.webp) center/contain no-repeat`});
const STAT_ICON = {hp: 'hp', 'hp%': 'hp', atk: 'atk', 'atk%': 'atk', def: 'def', 'def%': 'def', em: 'em', er: 'er', cr: 'cr', cd: 'cd', heal: 'heal', 'phys%': 'phys'};
/** A stat's icon by the simulator's name. */
const statIcon = k => icon(STAT_ICON[k] || (k || '').replace('%', ''));
