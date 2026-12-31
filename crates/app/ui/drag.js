'use strict';
// Dragging turns and single actions of a round with the mouse. The browser's own dragging is not used: it does not start on buttons everywhere
// and does not show where the thing will land. By touch a drag scrolls the page, so there the menus move things. Used by rotation.js.

/** The key of an action as another character would press it. */
function actFor(a, who) {
  const x = partsOf(a), bow = character(who).weapon === 'bow';
  return x ? joinParts({...x, p: '', w: ['aim', 'charge'].includes(x.w) ? bow ? 'aim' : 'charge' : x.w}) : a;
}
/** Take an action out of the tree and put it at `to`: {path, j} is a place in a turn, {path, after} is beside a turn or, for a branch, at its end; there it
    becomes a turn of its own. An emptied turn goes away, and neighbors of one character become one turn. Returns the turn it landed in. */
function moveAct(tree, path, j, to) {
  const from = placeOf(tree, path), turn = from.node, goal = placeOf(tree, to.path), a = turn.acts[j];
  let landed = goal.node;
  if (to.j != null) {
    const same = goal.node === turn;
    turn.acts.splice(j, 1);
    goal.node.acts.splice(same && to.j > j ? to.j - 1 : to.j, 0, same || goal.node.who === turn.who ? a : actFor(a, goal.node.who));
  } else {
    turn.acts.splice(j, 1);
    goal.list.splice(goal.node ? goal.i + !!to.after : goal.list.length, 0, landed = {who: turn.who, acts: [a]});
  }
  if (!turn.acts.length) from.list.splice(from.list.indexOf(turn), 1);
  for (const list of new Set([from.list, goal.list])) for (let i = list.length - 1; i > 0; i--) if (list[i].who && list[i].who === list[i - 1].who && (!turn.acts.length || [list[i], list[i - 1]].includes(landed))) {
    const [gone] = list.splice(i, 1);
    list[i - 1].acts.push(...gone.acts);
    if (gone === landed) landed = list[i - 1];
  }
  return landed;
}
/** Move a turn beside another one, or to the end of a branch. */
function moveTurn(tree, path, to) {
  const p = placeOf(tree, path), q = placeOf(tree, to.path);
  p.list.splice(p.i, 1);
  q.list.splice(q.node ? q.list.indexOf(q.node) + !!to.after : q.list.length, 0, p.node);
  return p.node;
}

/** Let the turns and the actions in `box` be dragged. A turn has `data-turn`, its path; an action `data-chip`, `path|number`; a branch `data-branch`. */
function draggable(box, drop) {
  const near = (list, x, y) => { // the closest of the elements: those of the same line first
    let best = null;
    for (const e of list) { const r = e.getBoundingClientRect(), far = Math.max(r.top - y, y - r.bottom, 0) * 1000 + Math.max(r.left - x, x - r.right, 0); if (!best || far < best.far) best = {e, r, far}; }
    return best;
  };
  const beside = (e, r, x) => ({path: e.dataset.turn, after: x > r.left + r.width / 2, r});
  /** Where a thing would land: {path, j} or {path, after}, with the rectangle it stands beside in `r`; nothing if it cannot. */
  const goal = (act, own, x, y) => {
    const under = document.elementFromPoint(x, y);
    if (!under || !box.contains(under)) return null;
    const turn = under.closest('[data-turn]');
    if (act && turn?.classList.contains('turn') && turn.querySelector('.turn-who')) {
      const acts = [...turn.querySelectorAll('[data-chip]')];
      if (!acts.length) return {path: turn.dataset.turn, j: 0, after: true, r: turn.querySelector('.turn-who').getBoundingClientRect()};
      const {e, r} = near(acts, x, y), after = x > r.left + r.width / 2;
      return {path: turn.dataset.turn, j: +e.dataset.chip.split('|')[1] + after, after, r};
    }
    const area = under.closest('[data-branch]') || box, inside = turn && area.contains(turn) ? turn : null;
    // a condition is a block of its own: beside it means before or after it
    const to = inside ? {e: inside, r: inside.getBoundingClientRect()} : near([...area.children].filter(e => e.dataset.turn), x, y);
    if (!to) return area.dataset.branch ? {path: area.dataset.branch, r: area.getBoundingClientRect(), after: true} : null;
    const at = beside(to.e, to.r, x);
    return !act && (at.path === own || at.path.startsWith(own + '.')) ? null : at;
  };
  box.addEventListener('pointerdown', down => {
    if (down.button || down.pointerType === 'touch') return;
    const chip = down.target.closest('button[data-chip]'), what = chip || down.target.closest('[data-turn]');
    if (!what || !box.contains(what) || !chip && down.target.closest('.branch-name')) return;
    const [path, j] = chip ? chip.dataset.chip.split('|') : [what.dataset.turn];
    let ghost = null, mark = null, to = null;
    const move = e => {
      if (!ghost) {
        if (Math.hypot(e.clientX - down.clientX, e.clientY - down.clientY) < 5) return;
        const r = what.getBoundingClientRect();
        ghost = what.cloneNode(true);
        for (const x of [ghost, ...ghost.querySelectorAll('[id]')]) x.removeAttribute('id');
        ghost.classList.add('drag-ghost');
        ghost.setAttribute('aria-hidden', 'true');
        Object.assign(ghost.style, {left: r.left + 'px', top: r.top + 'px', width: r.width + 'px', height: r.height + 'px'});
        ghost.style.setProperty('--c', getComputedStyle(what).getPropertyValue('--c'));
        mark = h('div', {class: 'drag-mark', 'aria-hidden': 'true'});
        document.body.append(ghost, mark);
        what.classList.add('dragged');
        document.documentElement.classList.add('dragging');
      }
      e.preventDefault();
      if (!box.isConnected || !what.isConnected) return stop();
      // a little aside, not to cover the mark
      ghost.style.translate = `${e.clientX - down.clientX + 10}px ${e.clientY - down.clientY + 16}px`;
      to = goal(!!chip, path, e.clientX, e.clientY);
      mark.hidden = !to;
      if (to) Object.assign(mark.style, {left: (to.after ? to.r.right + 1 : to.r.left - 4) + 'px', top: to.r.top - 2 + 'px', height: to.r.height + 4 + 'px'});
    };
    const stop = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      removeEventListener('pointercancel', stop);
      removeEventListener('blur', stop);
      removeEventListener('keydown', key, true);
      if (!ghost) return;
      ghost.remove();
      mark.remove();
      what.classList.remove('dragged');
      document.documentElement.classList.remove('dragging');
    };
    const key = e => { if (ghost && e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); to = null; stop(); quiet(); } };
    // the click that ends a drag must not open the menu of what was dragged
    const quiet = () => { const no = e => { e.stopPropagation(); e.preventDefault(); }; addEventListener('click', no, {capture: true, once: true}); addEventListener('pointerdown', () => removeEventListener('click', no, true), {capture: true, once: true}); setTimeout(() => removeEventListener('click', no, true), 0); };
    const up = () => { const was = ghost; stop(); if (was) { quiet(); if (to) drop({path, j: chip && +j}, to); } };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
    addEventListener('pointercancel', stop);
    addEventListener('blur', stop);
    addEventListener('keydown', key, true);
  });
}
