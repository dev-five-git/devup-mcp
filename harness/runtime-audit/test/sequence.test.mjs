// Verdicts on measured motion, without a browser: sequential and grouped
// entrances, order and direction, reduced motion switched on mid-use, and a
// disclosure opening and closing.
import assert from 'node:assert/strict';
import test from 'node:test';
import { evaluateDisclosure, evaluateReducedMotionToggle, evaluateSequence, unitsOf } from '../sequence-checks.mjs';

// Four cards in one row, 400ms each.
const row = left => ({ top: 100, left });
const cards = (startedAt, extra = {}) => ({
  startedAt, shownAt: startedAt.map(value => value + 400), boxes: startedAt.map((_, index) => row(index * 100)),
  startShift: startedAt.map(() => ({ x: 0, y: 16 })), containerAnimated: false, ...extra,
});

test('a sequential group starts each unit only after the previous one finished', () => {
  const pass = evaluateSequence(cards([0, 400, 800, 1200]), { sequence: 'sequential' });
  assert.equal(pass.status, 'pass');
  assert.equal(pass.totalMs, 1600);
  // A short stagger overlaps: card 2 starts while card 1 is still entering.
  const overlapped = evaluateSequence(cards([0, 60, 120, 180]), { sequence: 'sequential' });
  assert.equal(overlapped.status, 'fail');
  assert.match(overlapped.reason, /unit 2 started 340ms before unit 1 finished/);
  // The same timing is what an overlapping stagger asks for.
  assert.equal(evaluateSequence(cards([0, 60, 120, 180]), { sequence: 'overlap' }).status, 'pass');
  // A frame of jitter is still "after".
  assert.equal(evaluateSequence(cards([0, 380, 790, 1180]), { sequence: 'sequential' }).status, 'pass');
  // Bounded total when the plan bounds it.
  assert.match(evaluateSequence(cards([0, 400, 800, 1200]), { sequence: 'sequential', maxTotalMs: 1200 }).reason, /1600ms, over 1200ms/);
});

test('the group element animating is not a sequence of units', () => {
  const verdict = evaluateSequence(cards([0, 400, 800, 1200], { containerAnimated: true }), { sequence: 'sequential' });
  assert.equal(verdict.status, 'fail');
  assert.match(verdict.reason, /group element itself animates/);
  assert.equal(evaluateSequence(cards([0, 0, 0, 0], { containerAnimated: true }), { sequence: 'together' }).status, 'pass');
  assert.match(evaluateSequence(cards([0, 0, 200, 0]), { sequence: 'together' }).reason, /did not start together/);
});

test('rows are read from the layout at this width and move as one unit', () => {
  // Two rows of two at mobile width; four in a row at desktop.
  const mobile = [{ top: 0, left: 0 }, { top: 0, left: 180 }, { top: 300, left: 0 }, { top: 300, left: 180 }];
  assert.deepEqual(unitsOf(mobile, 'row'), [[0, 1], [2, 3]]);
  assert.deepEqual(unitsOf(mobile.map((_, index) => ({ top: 0, left: index * 300 })), 'row'), [[0, 1, 2, 3]]);
  assert.deepEqual(unitsOf(mobile, 'card'), [[0], [1], [2], [3]]);
  const rows = { startedAt: [0, 0, 400, 400], shownAt: [400, 400, 800, 800], boxes: mobile, startShift: mobile.map(() => ({ x: 0, y: 16 })) };
  assert.equal(evaluateSequence(rows, { sequence: 'sequential', unit: 'row' }).status, 'pass');
  // Card by card inside a row is not "row by row".
  const split = { ...rows, startedAt: [0, 400, 800, 1200], shownAt: [400, 800, 1200, 1600] };
  assert.match(evaluateSequence(split, { sequence: 'sequential', unit: 'row' }).reason, /unit 1 \(items 1, 2\) did not start together/);
});

test('play order and movement direction are judged separately', () => {
  // "The right card first, moving from right to left": reverse order, from-right.
  const reverse = cards([1200, 800, 400, 0], { startShift: [0, 1, 2, 3].map(() => ({ x: 24, y: 0 })) });
  assert.equal(evaluateSequence(reverse, { sequence: 'sequential', order: 'reverse', direction: 'from-right' }).status, 'pass');
  // Right order, wrong direction.
  assert.match(evaluateSequence(reverse, { sequence: 'sequential', order: 'reverse', direction: 'from-left' }).reason, /did not enter from-left/);
  // Right direction, wrong order.
  assert.match(evaluateSequence(reverse, { sequence: 'sequential', direction: 'from-right' }).reason, /started before unit/);
  // One direction per row, in play order.
  const boxes = [{ top: 0, left: 0 }, { top: 0, left: 100 }, { top: 200, left: 0 }, { top: 200, left: 100 }];
  const perRow = { startedAt: [0, 0, 400, 400], shownAt: [400, 400, 800, 800], boxes, startShift: [{ x: -20, y: 0 }, { x: -20, y: 0 }, { x: 20, y: 0 }, { x: 20, y: 0 }] };
  assert.equal(evaluateSequence(perRow, { sequence: 'sequential', unit: 'row', direction: ['from-left', 'from-right'] }).status, 'pass');
  assert.equal(evaluateSequence(perRow, { sequence: 'sequential', unit: 'row', direction: ['from-right', 'from-left'] }).status, 'fail');
  // Not seen displaced: the direction is unknown, never assumed.
  assert.equal(evaluateSequence(cards([0, 400, 800, 1200], { startShift: [null, null, null, null] }), { sequence: 'sequential', direction: 'from-bottom' }).status, 'unverified');
});

test('reduced motion switched on mid-use stops what runs and shows the content', () => {
  const shown = { opacity: 1, translate: 0 };
  assert.equal(evaluateReducedMotionToggle({ running: 3 }, { running: 0, sample: shown }).status, 'pass');
  assert.match(evaluateReducedMotionToggle({ running: 3 }, { running: 1, sample: shown }).reason, /kept running/);
  assert.match(evaluateReducedMotionToggle({ running: 3 }, { running: 0, sample: { opacity: 0.4, translate: 8 } }).reason, /stayed hidden or displaced/);
  assert.equal(evaluateReducedMotionToggle({ running: 0 }, { running: 0, sample: shown }).status, 'unverified');
});

const disclosure = (patch = {}) => ({
  collapsed: [{ height: 0, reachable: 0 }, { height: 0, reachable: 0 }, { height: 0, reachable: 0 }],
  open: { height: 240, contentHeight: 240 },
  opening: [0, 60, 150, 220, 240],
  follower: { closedTop: 500, openTop: 740, delta: 240 },
  interrupted: { close: { mid: 120, after: [118, 150, 190, 230, 240], end: 240 }, open: { mid: 110, after: [112, 80, 40, 10, 0], end: 0 } },
  field: { expected: 'x', actual: 'x' },
  ...patch,
});

test('a disclosure opens to its content, interrupts smoothly and keeps no focus or value loss', () => {
  assert.equal(evaluateDisclosure(disclosure()).status, 'pass');
  const cases = [
    [{ collapsed: [{ height: 24, reachable: 0 }] }, /still takes 24px/],
    [{ collapsed: [{ height: 0, reachable: 2 }] }, /2 control\(s\) inside the collapsed panel still take keyboard focus/],
    [{ open: { height: 400, contentHeight: 240 } }, /does not follow its content height/],
    [{ follower: { closedTop: 500, openTop: 500, delta: 0 } }, /moved 0px for a 240px panel/],
    [{ interrupted: { close: { mid: 120, after: [0, 120, 240], end: 240 } } }, /jumped from 120px to 0px/],
    [{ interrupted: { open: { mid: 110, after: [112, 80, 50, 30], end: 0 } } }, /ended at 30px, not 0px/],
    [{ field: { expected: 'x', actual: '' } }, /form value .* was lost/],
  ];
  for (const [patch, reason] of cases) {
    const verdict = evaluateDisclosure(disclosure(patch));
    assert.equal(verdict.status, 'fail', JSON.stringify(patch));
    assert.match(verdict.failures.join('; '), reason);
  }
  // Too fast to see a middle or to interrupt: unverified, never passed.
  const instant = evaluateDisclosure(disclosure({ opening: [0, 240], interrupted: { close: { mid: 240, after: [240], end: 240 } } }));
  assert.equal(instant.status, 'unverified');
  assert.equal(instant.unverified.length, 2);
});
