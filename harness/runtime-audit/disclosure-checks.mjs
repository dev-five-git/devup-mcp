// Disclosure (dropdown, accordion) check. It clicks the control and measures
// the panel's rendered height per frame, opening and closing straight through
// and interrupted halfway, then judges with evaluateDisclosure: the collapsed
// panel takes no space and no keyboard focus, the open panel is its content's
// height, what follows it moves with it, an interruption continues from the
// current height, and a typed value survives closing and reopening.
//
// Clicks and frame sampling run inside the page, so the time between a click
// and the first measured frame is a frame, not a round trip to the browser.
import { evaluateDisclosure } from './sequence-checks.mjs';

const FOCUSABLE = 'a[href],button,input,select,textarea,summary,[tabindex]:not([tabindex="-1"]),[contenteditable="true"]';
const PROBE_VALUE = 'devup-disclosure-check';

function installDisclosureLibrary() {
  if (window.__devupDisclosure) return;
  const frame = () => new Promise(resolve => requestAnimationFrame(resolve));
  const height = node => node.getBoundingClientRect().height;
  // Clicks the control, then records the panel's height every frame for
  // `ms`; with `interruptAt`, clicks again that many ms in and records the
  // height at that moment as `mid`.
  const run = async (control, panel, ms, interruptAt) => {
    control.click();
    const start = performance.now(), before = [], after = [];
    let mid = null;
    while (performance.now() - start < ms) {
      await frame();
      if (interruptAt !== null && mid === null && performance.now() - start >= interruptAt) { mid = height(panel); control.click(); continue; }
      (mid === null ? before : after).push(height(panel));
    }
    return { before, mid, after };
  };
  // Waits until the height has not changed for 100ms (or `limit` ms pass).
  const settle = async (panel, limit) => {
    const start = performance.now();
    let last = height(panel), since = performance.now();
    while (performance.now() - start < limit) {
      await frame();
      const now = height(panel);
      if (Math.abs(now - last) > 0.1) { last = now; since = performance.now(); } else if (performance.now() - since >= 100) break;
    }
    return last;
  };
  window.__devupDisclosure = { run, settle };
}

export async function runDisclosureCheck(page, options, measured) {
  const ms = options.durationMs ?? 300;
  const control = page.locator(options.target), panel = page.locator(options.panel);
  if (await control.count() !== 1 || await panel.count() !== 1) throw new Error('disclosure target and panel must each match exactly one element');
  await page.evaluate(installDisclosureLibrary);
  const handles = { control: await control.elementHandle(), panel: await panel.elementHandle() };
  // A settled state. Focus is tried on every control inside the panel: one
  // that takes it is reachable by keyboard, whatever hides it visually.
  const settled = async () => {
    await page.evaluate(({ panel: node, limit }) => window.__devupDisclosure.settle(node, limit), { panel: handles.panel, limit: ms + 1500 });
    return panel.evaluate((node, config) => {
      const previous = document.activeElement;
      const reachable = [...node.querySelectorAll(config.focusable)].filter(element => { element.focus({ preventScroll: true }); return document.activeElement === element; }).length;
      if (previous instanceof HTMLElement) previous.focus({ preventScroll: true }); else document.activeElement?.blur?.();
      const follower = config.after ? document.querySelector(config.after) : null;
      // Content height: the panel's own, plus whatever a wrapper inside it
      // cuts off with overflow hidden/clip. A scrolling list (auto/scroll)
      // keeps its overflow reachable and is not counted.
      const height = node.getBoundingClientRect().height;
      const clipped = [node, ...node.querySelectorAll('*')].reduce((most, element) => {
        const style = getComputedStyle(element);
        return ['hidden', 'clip'].includes(style.overflowY) ? Math.max(most, element.scrollHeight - element.clientHeight) : most;
      }, 0);
      return { height, contentHeight: Math.max(node.scrollHeight, height + clipped), reachable, followerTop: follower ? follower.getBoundingClientRect().top + scrollY : null };
    }, { focusable: FOCUSABLE, after: options.after ?? null });
  };
  const run = (interruptAt = null) => page.evaluate(({ control: button, panel: node, ms: duration, interruptAt: at }) => window.__devupDisclosure.run(button, node, duration, at), { ...handles, ms: ms + 300, interruptAt });

  // Closed first. The control's aria-expanded says which state it is in;
  // without it, a panel with height is taken to be open.
  const expanded = await control.getAttribute('aria-expanded');
  let start = await settled();
  if (expanded === 'true' || (expanded === null && start.height > 1)) { await run(); start = await settled(); }
  const collapsed = [start];
  // Open straight through, frame by frame.
  const opening = (await run()).before;
  const open = await settled();
  const follower = options.after && start.followerTop !== null && open.followerTop !== null ? { closedTop: start.followerTop, openTop: open.followerTop, delta: open.followerTop - start.followerTop } : null;
  let field = null;
  if (options.field) {
    await page.locator(options.field).fill(PROBE_VALUE);
    field = { expected: PROBE_VALUE };
  }
  // Closing, reopened 40% of the way: continues from the current height.
  const closing = await run(ms * 0.4);
  await settled();
  // Closed, then opening, closed again 40% of the way.
  await run(); collapsed.push(await settled());
  const reopening = await run(ms * 0.4);
  collapsed.push(await settled());
  if (field) {
    await run(); await settled();
    field.actual = await page.locator(options.field).inputValue().catch(() => null);
  }
  const observed = {
    collapsed, open, opening, follower, field,
    interrupted: { close: { mid: closing.mid, after: closing.after, end: open.height }, open: { mid: reopening.mid, after: reopening.after, end: 0 } },
  };
  measured.disclosure = observed;
  const verdict = evaluateDisclosure(observed);
  measured.unverified = verdict.unverified;
  if (verdict.status === 'fail') return { status: 'fail', reason: `Disclosure: ${verdict.failures.join('; ')}`, measured };
  if (verdict.status === 'unverified') return { status: 'inconclusive', reason: `Disclosure passed what was observed; unverified: ${verdict.unverified.join('; ')}`, measured };
  return { status: 'pass', reason: 'Collapsed with no space or focus, opened to content height, continued from the current height when interrupted, and kept form values', measured };
}
