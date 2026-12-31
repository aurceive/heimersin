'use strict';
// Dragging turns and single actions of a round with the mouse. The browser's own dragging is not used: it does not start on buttons everywhere
// and does not show where the thing will land. By touch a drag scrolls the page, so there the menus move things. New ones are dragged from the
// keys under the rounds, Ctrl leaves the old one where it is, and a thing can land in another part of the rotation. Used by rotation.js.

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
  for (const list of new Set([from.list, goal.list])) landed = joinTurns(list, landed, !turn.acts.length);
  return landed;
}
/** Neighbors of one character become one turn: those beside `landed`, or all of them. Returns where `landed` is now. */
function joinTurns(list, landed, all) {
  for (let i = list.length - 1; i > 0; i--) if (list[i].who && list[i].who === list[i - 1].who && (all || [list[i], list[i - 1]].includes(landed))) {
    const [gone] = list.splice(i, 1);
    list[i - 1].acts.push(...gone.acts);
    if (gone === landed) landed = list[i - 1];
  }
  return landed;
}
/** Take an action, or a whole block if `j` is null, out of the tree. */
function cutFrom(tree, path, j) {
  const p = placeOf(tree, path);
  if (j != null) { p.node.acts.splice(j, 1); if (p.node.acts.length) return; }
  p.list.splice(p.i, 1);
  joinTurns(p.list, null, true);
}
/** Put into the tree what was not in it: a block `{node}`, or an action `{act, who}`, where `who` pressed it or, for a `fresh` one, would press it if it lands
    beside no turn. `to` is as in `moveAct`; the path '' is the end of the round. Returns the turn or the block it landed in, or nothing if nobody is there to press it. */
function putIn(tree, {node, act, who, fresh}, to) {
  const goal = to.path === '' ? {list: tree} : placeOf(tree, to.path), beside = goal.node && to.j == null;
  if (to.j != null) { goal.node.acts.splice(to.j, 0, goal.node.who === who && !fresh ? act : actFor(act, goal.node.who)); return goal.node; }
  // a new action has no turn of its own to bring along, so it joins the one it stands beside
  if (fresh && goal.node?.who) { goal.node.acts.splice(to.after ? goal.node.acts.length : 0, 0, actFor(act, goal.node.who)); return goal.node; }
  if (!node && !who) return null;
  const x = node || {who, acts: [fresh ? actFor(act, who) : act]};
  goal.list.splice(beside ? goal.i + !!to.after : goal.list.length, 0, x);
  return node ? x : joinTurns(goal.list, x);
}
/** Move a turn beside another one, or to the end of a branch. */
function moveTurn(tree, path, to) {
  const p = placeOf(tree, path), q = placeOf(tree, to.path);
  p.list.splice(p.i, 1);
  q.list.splice(q.node ? q.list.indexOf(q.node) + !!to.after : q.list.length, 0, p.node);
  return p.node;
}

/** Let the turns and the actions in `box` be dragged, and the keys that make new ones. A turn has `data-turn`, its path; an action `data-chip`, `path|number`; a branch
    `data-branch`; a key `data-new`, `who|nilou` or `act|skill`. What can be dropped into has `data-round`, its first round, and may stand in another card.
    `drop({path, j} or {make}, to, copy)` gets the round it landed in as `to.round`. */
function draggable(box, drop) {
  const near = (list, x, y) => { // the closest of the elements: those of the same line first
    let best = null;
    for (const e of list) { const r = e.getBoundingClientRect(), far = Math.max(r.top - y, y - r.bottom, 0) * 1000 + Math.max(r.left - x, x - r.right, 0); if (!best || far < best.far) best = {e, r, far}; }
    return best;
  };
  const beside = (e, r, x) => ({path: e.dataset.turn, after: x > r.left + r.width / 2, r});
  /** Where a thing would land: {path, j} or {path, after}, with the rectangle it stands beside in `r`; nothing if it cannot. */
  const goal = (act, own, x, y) => {
    const under = document.elementFromPoint(x, y), box = under?.closest('.round-part')?.querySelector('[data-round]');
    if (!box) return null;
    const at = land(box, act, own?.round === box.dataset.round ? own.path : null, under, x, y);
    return at && {...at, round: +box.dataset.round};
  };
  const land = (box, act, own, under, x, y) => {
    const turn = box.contains(under) ? under.closest('[data-turn]') : null;
    if (act && turn?.classList.contains('turn') && turn.querySelector('.turn-who')) {
      const acts = [...turn.querySelectorAll('[data-chip]')];
      if (!acts.length) return {path: turn.dataset.turn, j: 0, after: true, r: turn.querySelector('.turn-who').getBoundingClientRect()};
      const {e, r} = near(acts, x, y), after = x > r.left + r.width / 2;
      return {path: turn.dataset.turn, j: +e.dataset.chip.split('|')[1] + after, after, r};
    }
    const area = (box.contains(under) && under.closest('[data-branch]')) || box, inside = turn && area.contains(turn) ? turn : null;
    // a condition is a block of its own: beside it means before or after it
    const to = inside ? {e: inside, r: inside.getBoundingClientRect()} : near([...area.children].filter(e => e.dataset.turn), x, y);
    if (!to) return {path: area.dataset.branch || '', r: area.getBoundingClientRect(), after: !!area.dataset.branch};
    const at = beside(to.e, to.r, x);
    return !act && own != null && (at.path === own || at.path.startsWith(own + '.')) ? null : at;
  };
  // the browser would drag the portrait as a picture
  box.addEventListener('dragstart', e => e.preventDefault());
  box.addEventListener('pointerdown', down => {
    if (down.button || down.pointerType === 'touch') return;
    const made = down.target.closest('[data-new]'), chip = down.target.closest('button[data-chip]'), what = made || chip || down.target.closest('[data-turn]');
    if (!what || !box.contains(what) || !chip && down.target.closest('.branch-name')) return;
    const [path, j] = chip ? chip.dataset.chip.split('|') : [what.dataset.turn], act = !!chip || /^act/.test(made?.dataset.new), own = made ? null : {path, round: box.dataset.round};
    let ghost = null, mark = null, to = null, copy = !!made;
    const copies = e => { copy = !!made || e.ctrlKey || e.metaKey; what.classList.toggle('dragged', !copy); ghost.classList.toggle('copied', copy); document.documentElement.classList.toggle('copying', copy); };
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
        document.documentElement.classList.add('dragging');
      }
      e.preventDefault();
      if (!box.isConnected || !what.isConnected) return stop();
      copies(e);
      // a little aside, not to cover the mark
      ghost.style.translate = `${e.clientX - down.clientX + 10}px ${e.clientY - down.clientY + 16}px`;
      to = goal(act, own, e.clientX, e.clientY);
      mark.hidden = !to;
      if (to) Object.assign(mark.style, {left: (to.after ? to.r.right + 1 : to.r.left - 4) + 'px', top: to.r.top - 2 + 'px', height: to.r.height + 4 + 'px'});
    };
    const stop = () => {
      removeEventListener('pointermove', move);
      removeEventListener('pointerup', up);
      removeEventListener('pointercancel', stop);
      removeEventListener('blur', stop);
      removeEventListener('keydown', key, true);
      removeEventListener('keyup', key, true);
      if (!ghost) return;
      ghost.remove();
      mark.remove();
      what.classList.remove('dragged');
      document.documentElement.classList.remove('dragging', 'copying');
    };
    const key = e => { if (ghost && ['Control', 'Meta'].includes(e.key)) copies(e); if (ghost && e.type === 'keydown' && e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); to = null; stop(); quiet(); } };
    // the click that ends a drag must not open the menu of what was dragged
    const quiet = () => { const no = e => { e.stopPropagation(); e.preventDefault(); }; addEventListener('click', no, {capture: true, once: true}); addEventListener('pointerdown', () => removeEventListener('click', no, true), {capture: true, once: true}); setTimeout(() => removeEventListener('click', no, true), 0); };
    const up = e => { if (ghost) copies(e); const was = ghost; stop(); if (was) { quiet(); if (to) drop(made ? {make: made.dataset.new.split('|')} : {path, j: chip && +j}, to, copy); } };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up);
    addEventListener('pointercancel', stop);
    addEventListener('blur', stop);
    addEventListener('keydown', key, true);
    addEventListener('keyup', key, true);
  });
}
