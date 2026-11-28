// Pure verdicts for motion the request shapes: the order and timing of the
// units of a group, the direction each unit moves in, a preference switched
// mid-use, and a disclosure (dropdown/accordion) opening and closing. The
// browser runners in reveal-checks.mjs and disclosure-checks.mjs measure; the
// functions here only judge what was measured, so they are tested without a
// browser.

/** How the units of a group follow each other. */
export const SEQUENCES = ['sequential', 'overlap', 'together'];
/** What moves at once: every item on its own, or every laid-out row. */
export const UNITS = ['item', 'card', 'step', 'section', 'row'];
/** Where a unit starts before it moves into place. */
export const DIRECTIONS = ['from-right', 'from-left', 'from-bottom', 'from-top'];
/** The order units play in: document order or its reverse. */
export const ORDERS = ['document', 'reverse'];

// One frame at 30fps: a start this close to the previous end is "after it".
const FRAME_MS = 34;
// Layout tops this close are one row.
const ROW_PX = 2;

/**
 * Groups item indices into the units that move at once. `row` reads the
 * rows the layout actually produced at this width (item tops, transform
 * excluded); every other unit is one item.
 */
export function unitsOf(boxes, unit) {
  const indices = boxes.map((_, index) => index);
  if (unit !== 'row') return indices.map(index => [index]);
  const rows = [];
  for (const index of [...indices].sort((a, b) => boxes[a].top - boxes[b].top || boxes[a].left - boxes[b].left)) {
    const row = rows.find(candidate => Math.abs(boxes[candidate[0]].top - boxes[index].top) <= ROW_PX);
    if (row) row.push(index); else rows.push([index]);
  }
  return rows.map(row => row.sort((a, b) => a - b));
}

const moved = (shift, direction) => {
  if (!shift) return null;
  if (direction === 'from-right') return shift.x > 0.5;
  if (direction === 'from-left') return shift.x < -0.5;
  if (direction === 'from-bottom') return shift.y > 0.5;
  if (direction === 'from-top') return shift.y < -0.5;
  return null;
};

/**
 * Judges a group's timing against what the request fixed.
 *
 * `observed`: per item `startedAt`/`shownAt` (ms from the trigger, null when
 * not seen), `startShift` ({x, y} translation on the first visible frame),
 * `boxes` (layout {top, left}) and `containerAnimated` (the group element
 * itself ran a clocked animation). `options`: `sequence`, `unit`, `order`,
 * `direction` (one value, or one per unit in play order) and `maxTotalMs`.
 */
export function evaluateSequence(observed, options = {}) {
  const tolerance = options.toleranceMs ?? FRAME_MS;
  const sequence = options.sequence ?? 'overlap';
  const failures = [], unverified = [];
  const starts = observed.startedAt.map((value, index) => value ?? observed.shownAt[index] ?? null);
  let units = unitsOf(observed.boxes ?? observed.startedAt.map((_, index) => ({ top: 0, left: index })), options.unit);
  if (options.order === 'reverse') units = units.reverse();
  const rows = units.map(items => {
    const own = items.map(index => starts[index]), ends = items.map(index => observed.shownAt[index]);
    return {
      items,
      startMs: own.some(value => value === null) ? null : Math.min(...own),
      endMs: ends.some(value => value === null) ? null : Math.max(...ends),
      spreadMs: own.some(value => value === null) ? null : Math.max(...own) - Math.min(...own),
    };
  });
  if (rows.some(row => row.startMs === null || row.endMs === null)) {
    unverified.push('an item was never seen entering and finishing');
  }
  if (observed.containerAnimated && sequence !== 'together') {
    failures.push('the group element itself animates, so its items move together with it instead of one unit at a time');
  }
  rows.forEach((row, index) => {
    // The items of one unit (a row's cards, a card's contents) move together.
    if (row.spreadMs !== null && row.items.length > 1 && row.spreadMs > tolerance) {
      failures.push(`unit ${index + 1} (items ${row.items.map(item => item + 1).join(', ')}) did not start together: ${Math.round(row.spreadMs)}ms apart`);
    }
    if (index === 0) return;
    const previous = rows[index - 1];
    if (row.startMs === null || previous.startMs === null) return;
    if (sequence === 'together') return;
    if (row.startMs < previous.startMs - tolerance) {
      failures.push(`unit ${index + 1} started before unit ${index} (expected ${options.order === 'reverse' ? 'reverse ' : ''}document order)`);
    } else if (sequence === 'sequential' && previous.endMs !== null && row.startMs < previous.endMs - tolerance) {
      failures.push(`unit ${index + 1} started ${Math.round(previous.endMs - row.startMs)}ms before unit ${index} finished`);
    }
  });
  if (sequence === 'together') {
    const known = rows.map(row => row.startMs).filter(value => value !== null);
    if (known.length > 1 && Math.max(...known) - Math.min(...known) > tolerance) failures.push(`units did not start together: ${Math.round(Math.max(...known) - Math.min(...known))}ms apart`);
  }
  if (options.direction) {
    rows.forEach((row, index) => {
      const direction = Array.isArray(options.direction) ? options.direction[index] : options.direction;
      if (!direction) return;
      for (const item of row.items) {
        const verdict = moved(observed.startShift?.[item], direction);
        if (verdict === null) unverified.push(`item ${item + 1} was not seen displaced, so its direction is unknown`);
        else if (!verdict) failures.push(`item ${item + 1} did not enter ${direction}`);
      }
    });
  }
  const known = rows.filter(row => row.startMs !== null && row.endMs !== null);
  const totalMs = known.length ? Math.max(...known.map(row => row.endMs)) - Math.min(...known.map(row => row.startMs)) : null;
  if (options.maxTotalMs !== undefined && totalMs !== null && totalMs > options.maxTotalMs) failures.push(`the whole sequence took ${Math.round(totalMs)}ms, over ${options.maxTotalMs}ms`);
  const status = failures.length ? 'fail' : unverified.length ? 'unverified' : 'pass';
  return { status, reason: failures[0] ?? unverified[0], failures, unverified, sequence, units: rows, totalMs };
}

const shown = sample => sample.opacity === 1 && Math.abs(sample.translate) < 0.1;

/**
 * Reduced motion switched on while the page is open: whatever was running
 * stops and the content is usable at once. `before.running` counts the
 * animations running in the block when the preference changed; `after`
 * holds the block's sample and what still runs shortly after.
 */
export function evaluateReducedMotionToggle(before, after) {
  if (!before.running) return { status: 'unverified', reason: 'nothing was animating when the preference was switched on', before, after };
  if (after.running) return { status: 'fail', reason: `${after.running} animation(s) kept running after prefers-reduced-motion was switched on`, before, after };
  if (!shown(after.sample)) return { status: 'fail', reason: 'the content stayed hidden or displaced after prefers-reduced-motion was switched on', before, after };
  return { status: 'pass', before, after };
}

/**
 * A disclosure opened and closed, both straight through and interrupted.
 *
 * `observed.collapsed`: settled closed states ({height, reachable} where
 * `reachable` counts focusable controls inside that took focus).
 * `observed.open`: the settled open state ({height, contentHeight}).
 * `observed.opening`: heights per frame while opening.
 * `observed.follower`: {closedTop, openTop, delta} of the element after the
 * panel, when one was named. `observed.interrupted`: for `close` (closing,
 * then reopened) and `open` (opening, then closed), the height when
 * interrupted, the heights after, and the expected end.
 * `observed.field`: {expected, actual} when a form field was named.
 */
export function evaluateDisclosure(observed) {
  const failures = [], unverified = [];
  const full = observed.open?.height ?? 0;
  const moments = ['', ' after closing again', ' after an interrupted open'];
  for (const [index, state] of (observed.collapsed ?? []).entries()) {
    if (state.height > 1) failures.push(`collapsed panel${moments[index] ?? ''} still takes ${Math.round(state.height)}px`);
    if (state.reachable > 0) failures.push(`${state.reachable} control(s) inside the collapsed panel still take keyboard focus`);
  }
  if (!(full > 1)) failures.push('the panel did not open');
  else if (Math.abs(full - observed.open.contentHeight) > 1) failures.push(`the open panel is ${Math.round(full)}px for ${Math.round(observed.open.contentHeight)}px of content: it does not follow its content height`);
  const opening = observed.opening ?? [];
  if (full > 1 && !opening.some(height => height > 1 && height < full - 1)) unverified.push('no intermediate height was seen while opening (instant, or faster than a frame)');
  if (observed.follower) {
    const { delta } = observed.follower;
    if (Math.abs(delta - full) > 2) failures.push(`the element after the panel moved ${Math.round(delta)}px for a ${Math.round(full)}px panel`);
  }
  for (const [name, run] of Object.entries(observed.interrupted ?? {})) {
    if (!run) continue;
    if (!(run.mid > 1 && run.mid < full - 1)) { unverified.push(`the ${name} was over before it could be interrupted`); continue; }
    // Frame to frame from the moment of interruption: the click can land a
    // few frames late, so the whole trace is read, not only its first value.
    const limit = Math.max(8, full * 0.2), trace = [run.mid, ...run.after];
    const at = trace.findIndex((value, index) => index > 0 && Math.abs(value - trace[index - 1]) > limit);
    if (!run.after.length) failures.push(`nothing was measured after interrupting the ${name}`);
    else if (at > 0) failures.push(`interrupting the ${name} jumped from ${Math.round(trace[at - 1])}px to ${Math.round(trace[at])}px instead of continuing from the current height`);
    const last = run.after.at(-1);
    if (last !== undefined && Math.abs(last - run.end) > 1) failures.push(`after interrupting the ${name} the panel ended at ${Math.round(last)}px, not ${Math.round(run.end)}px`);
  }
  if (observed.field && observed.field.actual !== observed.field.expected) failures.push('the form value typed in the panel was lost after closing and reopening it');
  const status = failures.length ? 'fail' : unverified.length ? 'unverified' : 'pass';
  return { status, reason: failures[0] ?? unverified[0], failures, unverified };
}
