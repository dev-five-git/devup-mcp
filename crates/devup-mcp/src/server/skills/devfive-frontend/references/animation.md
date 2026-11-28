# Entrance and transition motion

Motion is a default quality item, not an extra. Nobody has to ask for it: on
every page you build or change, run the pass below, propose the result, then
implement it. A design the user stated wins over every default here — an
explicit "no animation", a specified easing or duration, a replaying effect, a
captured prototype. Record such a choice and do not second-guess it.

Motion is written with Devup UI's static `keyframes()` and CSS animation
props. The build extracts them to a stylesheet, so an entrance costs no
JavaScript bundle, cannot flash on hydration (there is nothing to hydrate) and
runs on the compositor (`opacity` and `transform` only). Do not add
framer-motion or another animation library for entrances or transitions. Use
one only when the project already depends on it **and** the user asks for it,
or for what CSS cannot express (gesture-driven or physics motion, exit
animations of unmounting elements, shared-layout transitions); say so when you
do.

## 0. Read the request first

Request-specific instructions override every default in this guide. Where a
request describes motion, the rules below say what its words mean; where it
says nothing, sections 1-3 apply.

**Record before implementing.** For each motion, write down from the
request's own wording: the target (what moves), the unit (what moves at
once), the order, the direction of movement, the trigger (load, scroll into
view, click, after another motion) and the timing (duration, wait, repeat).
Put the record in the plan or the PR description; the runtime audit checks
are written from it (section 4).

**Sequential means one unit after another.** If steps 1-4 "appear
sequentially", step 1 finishes entering, then step 2 starts, and so on: each
unit finishes before the next starts. Do not move the parent container as a
whole, and do not only offset start times so that several entrances overlap.
If the whole sequence runs long, shorten each unit's duration and the wait
between units instead. Overlapping entrances are used only when the request
asks for them. Mark such a group `data-reveal-sequence="sequential"`
(`<RevealGroup sequence="sequential">`) and give each item a delay of
`index * (duration + gap)`; `devup_ui_validate` reads the marker.

**The unit comes from the wording.** "Card by card" moves one card at a
time, "row by row" one row at a time, "section by section" one section at a
time. "Sequentially" with no unit means one step at a time for a
numbered list and one card at a time for side-by-side cards. A card's background,
image, icon and text move together as one card. In a row-by-row entrance the
cards of the same row move together and the next row starts when that row
has finished; on a responsive page the rows are the rows actually laid out
at the current width (two rows of two on mobile can be one row of four on
desktop), so give each card its row index at that width, not its list
index. "Title, then cards one by one, then the steps" plays title, card 1,
card 2, card 3, then the steps.

**Order and direction are separate.** "Moves from right to left" means each
element starts to the right and travels left; "the right card first" means
the right card plays first. When both are given, keep both. When each row is
given its own direction, keep the direction per row. A progress line linked
to cards keeps the stated condition: "the line is drawn, then the numbers
appear" means the numbers start one after another only once the line has
finished; "a card appears when the line reaches each number" means the
moment the drawn end of the line, as rendered, reaches each number.

**Dropdowns and accordions.** Open and close to the content height, and let
the content below follow the change. A toggle interrupted part-way (closed
while opening, reopened while closing) continues from the current height,
never jumping to an end. A collapsed panel leaves no empty space and takes no
keyboard focus (`inert` while closed, or `visibility: hidden` once the close
has finished). Keep a panel that holds a form mounted, so form values survive
closing and reopening. Animate `grid-template-rows` from `0fr` to `1fr` (with
an inner `overflow: hidden` wrapper), or `height` to the measured content
height; never a fixed `max-height` guess.

**A page entrance plays once per visit.** Leaving by a link and coming back,
a back/forward restore (including the bfcache) and a reload each start a
new visit. Within one visit, scrolling a block out of view and back does not
replay it. Content that has been shown must not vanish just before its
animation starts, and the page stays readable when the script is slow or
fails (section 3).

**Entrance and repeating emphasis are separate motions.** "Appear, then
repeat 1-2-3-4" plays the entrance sequence once and then cycles the
emphasis one item at a time. When an emphasis ends, the element
returns to its resting state. Emphasising a circle or a border keeps the base design
and moves only the emphasised part. When reduced motion is on, or is
switched on while the page is in use, running effects and loops stop and
the content is usable at once: use a `prefers-reduced-motion` media rule
(`_motionReduce`), which applies the moment the preference changes, not a
value read once at load.

## 1. Survey the page, then propose by role

Walk the page's sections and repeated content before writing any motion.
Choose by what a block is for, not by what can be animated:

| Block | Default |
|-------|---------|
| First viewport (hero, page title) | No scroll reveal. It is visible on load; at most one short settle that never starts hidden in server markup |
| Section below the fold | One restrained entrance for the section's content group: short fade with a small upward move |
| Card grid, list, logo row, steps | The group enters together or with a short stagger (40-80ms per item, capped so the whole group finishes within about 400ms of stagger and one second in total). A request for a sequential entrance replaces this: one unit after another (section 0) |
| Section with a painted background, image or band | The painted element stays fixed; an inner content wrapper moves |
| Progress line, timeline, chart, graph | The line/graph advances in step with the items it connects: an item appears as the line reaches it, not before and not long after |
| State change (tab, accordion, hover, selected) | A short `transition` on the properties that change |
| Body copy, form fields, navigation, footer, legal text | None |

Restraint is part of the rule. Do not animate every heading or every control,
do not chain a title, subtitle and button as three separate reveals, and do not
add motion to something the user reads or operates immediately. One trigger
per content group is the normal case. Durations stay around 200-500ms with an
ease-out curve; distances stay small (8-24px).

Tell the user what you propose, section by section, in the first response
that covers the page (a short table is enough: block, motion, trigger, why).
Continue with the implementation unless they object; do not wait for approval
of defaults.

## 2. Implement it as static keyframes

`devup_figma_export` hands out `Reveal.tsx` with every section-entrance
candidate (`behaviorPlan.motionImplementations.files.revealTsx`); the same
code is below. Declare the keyframes once per project, in the file that uses
them: a `const` holding a `keyframes()` name is a build-time value only in its
own file.

### A section that enters as it scrolls into view

```tsx
import { Box, keyframes } from '@devup-ui/react'

// The hidden start exists only here. Markup without a running animation is
// the visible content.
const rise = keyframes({
  from: { opacity: 0, transform: 'translateY(16px)' },
  to: { opacity: 1, transform: 'translateY(0)' },
})

// The painted section stays still; the wrapper inside it moves.
<Box as="section" bg="$surface">
  <Box
    data-reveal=""
    animationName={rise}
    animationTimingFunction="ease-out"
    animationFillMode="both"
    animationTimeline="view()"
    animationRange="entry 0% entry min(100%, 240px)"
    _motionReduce={{ animation: 'none' }}
    _focusWithin={{ animation: 'none' }}
    selectors={{
      '&[data-reveal-state="pending"]': { animationName: 'none', opacity: 0 },
      '&[data-reveal-state="in"]': { animationTimeline: 'auto', animationDuration: '400ms' },
    }}
  >
    …content…
  </Box>
</Box>
```

What each line is for:

- `animationTimeline="view()"` binds the keyframes to the block's own position
  in the viewport. There is no clock and no trigger: the state is a function
  of scroll position, so it cannot start late, replay, or be left half done by
  a fast scroll, a reload or back/forward.
- `animationRange="entry 0% entry min(100%, 240px)"` ends the entrance once
  the block is fully in view or 240px in, whichever comes first. Without a
  range (or with `cover`/`exit`) the block is still part-transparent in the
  middle of the screen and fades out again as it leaves; a plain
  `entry 100%` leaves a section taller than the screen half faded while it is
  being read.
- `animationFillMode="both"` holds the first frame before the range and the
  last one after it. The resting style has no `opacity: 0`: never put the
  hidden start on the element itself.
- `_motionReduce={{ animation: 'none' }}` shows the content in place for
  `prefers-reduced-motion`. `_focusWithin={{ animation: 'none' }}` shows it at
  once when a control inside it receives keyboard focus, so focus is never
  inside a part-transparent block.
- Where view timelines are unsupported the two timeline properties are
  dropped, the animation has no duration and the content is simply shown: the
  base style is safe everywhere, with or without JavaScript.
- The two `selectors` are the progressive enhancement for those browsers. The
  shared `MotionController` (`motion-runtime.ts`, a few lines with no
  animation code) sets `data-reveal-state="pending"` only on blocks that are
  still below the viewport when it attaches, and `"in"` once when a block
  enters (one `IntersectionObserver` that unobserves after firing). It never
  hides anything that is already on screen, never runs under reduced motion,
  and removes its marks when it unmounts. Bind it with
  `{ kind: 'section-entrance', target: '[data-reveal]' }`.

Layout for the revealed content goes on a Box inside the wrapper: Devup UI
extracts style props where they are written, so a shared `<Reveal>` component
takes plain element props, not style props.

### A group on a clock: staggered cards, a progress line

A stagger and a line that draws over time need one trigger and a clock, which
a view timeline does not have. Mark the group `data-reveal="timed"`: the same
controller sets its state once when it enters, in every browser, and the
items animate from that:

```tsx
<Box data-reveal="timed" display="flex" gap="16px">
  {cards.map((card, index) => (
    <Box
      key={card.id}
      style={{ '--reveal-index': index }}
      _motionReduce={{ animation: 'none' }}
      selectors={{
        '[data-reveal-state="pending"] &': { opacity: 0 },
        '[data-reveal-state="in"] &': {
          animationName: rise,
          animationDuration: '400ms',
          animationTimingFunction: 'ease-out',
          animationFillMode: 'both',
          animationDelay: 'calc(var(--reveal-index) * 60ms)',
        },
      }}
    >
      …
    </Box>
  ))}
</Box>
```

- Derive the delay from the item index (`--reveal-index`), never from a
  hardcoded list length, and keep the step at 40-80ms.
- A sequential group (section 0) is `<RevealGroup sequence="sequential">`:
  each item waits `index * (duration + gap)` (`--reveal-gap`, 0ms unless
  set), so it starts when the previous one has finished. For row by row,
  pass the row index at the current layout as `index`.
- A progress line or graph shares one variable with its items. The line draws
  over `--reveal-line` and step `i` of `n` waits
  `calc(var(--reveal-line) * var(--reveal-index) / var(--reveal-count))`, so
  the two cannot drift when either changes (`RevealLine` and `RevealStep` in
  `Reveal.tsx`).
- With no script the group has no state and every item is shown.

### State changes

A tab, accordion, hover or selected state is a `transition` on the properties
that change (`transition="opacity .2s, transform .2s"`), switched off with
`_motionReduce={{ transition: 'none' }}`. Do not animate layout properties.

## 3. Rules the implementation must keep

- **Visible when in view, once.** A scroll-linked entrance completes inside
  the entry and stays complete for as long as the block is on screen or has
  been passed. A timed one starts when the block enters (not at page load for
  content far below, and not after the reader is already looking at it) and
  never restarts: re-entering the viewport, scrolling back up, reload and
  back/forward must not replay or re-hide content.
- **The background stays still.** Put the animation on an inner wrapper so no
  band, image or colour fades or slides against the page.
- **Server markup is the content.** It is readable before, during and without
  hydration: nothing ships at `opacity: 0` or translated away waiting for
  JavaScript, and nothing visible is hidden on hydration to replay an
  entrance. Reload, direct load, client navigation, bfcache and a restored
  scroll position all start from visible content.
- **Fast scroll.** A jump past several sections leaves every passed section
  fully visible, not stuck mid-animation or still hidden.
- **Preferences and access.** `prefers-reduced-motion: reduce` shows content
  in place with no movement. Keyboard focus is never hidden or moved by an
  entrance, and never trapped in a block that has not revealed yet.
- **Images.** Images inside a revealed block reserve their size. A slow or
  failed image must not hold the block hidden or shift it when it arrives.

For timed scroll entrances, prepare only offscreen elements for motion. Once
an element is visible at its resting position, keep it there if hydration or
the observer is late. The first rendered frame in the viewport must already
be continuous with the entrance. Ready content stays visible with JavaScript
disabled or reduced motion enabled. A sticky header uses a short color
transition between states and a consistent height; it has no entrance
translation. Check the reverse scroll direction and the reduced-motion
variant.

## 4. Verify the motion, not the final screenshot

A correct final frame says nothing about the animation. For every motion you
added or changed, at one mobile and one desktop width:

- **Frames**: measure the start, a middle and the end state (opacity and
  transform values, not only pixels). The middle must really be intermediate
  and the end must match the design.
- **Trigger timing**: record where the block was relative to the viewport
  when it started. "Starts while still off screen" and "starts after the user
  is already reading it" both fail.
- **Re-entry**: scroll away and back; nothing replays or re-hides.
- **Fast scroll**: jump or fling to the bottom; every passed block is fully
  visible.
- **History**: go to another route and come back with back/forward (a new
  document, a bfcache restore and a client navigation are three different
  paths), and reload mid-page; no blank or flashing section at the restored
  position.
- **Images**: throttle images and block one; the block still reveals, at the
  reserved size.
- **Preferences and access**: reduced motion, JavaScript disabled, and
  Tab/Shift+Tab through the block's controls before and during its entrance.
- **Groups**: the stagger step, the stagger span and the total time of a card
  group; each item of a progress line against the moment the line reaches it.

All of this is measured by a `devup_runtime_audit` motion check with
`kind: "reveal"`. `target` is the element that carries the entrance (the
inner wrapper, not the painted section); `items` names the animated children
of a group. The check always measures the three frames (and keeps a
screenshot of each), the trigger position and re-entry, and then runs every
scenario below from a fresh load unless `scenarios` narrows the list:

| Scenario | Fails when |
|----------|------------|
| `fast-scroll` | after a fling to the bottom the block is not fully shown |
| `reload`, `history` | the block is hidden or displaced at the restored scroll position |
| `bfcache` | the block flashes when the page is restored from the back/forward cache |
| `client-nav` | the block flashes after leaving by `navigate` (a link) and going back in the same document |
| `image-delay`, `image-failure` | a stalled or aborted image keeps the block hidden or changes its height |
| `focus` | a focused control inside the block is part-transparent, off screen or keeps focus trapped (`focus` selects the control) |
| `reduced-motion` | the block is hidden or moves while entering under `prefers-reduced-motion` |
| `no-script` | the block is missing or hidden in the page served without JavaScript |
| `stagger` | a step between `items` exceeds 150ms, the stagger span 450ms or the whole group 1000ms (`maxStepMs`, `maxSpanMs`, `maxTotalMs`) |
| `progress-sync` | an item appears more than 200ms before or after the line reaches it (`progress` and `items` selectors) |
| `reduced-motion-toggle` | reduced motion is switched on while the block is entering, and an animation keeps running or the content stays hidden or displaced |

What the request fixed is part of the check. On a group with `items`, set
`sequence` (`sequential`: each unit starts only after the previous one has
finished, and the group element itself must not animate; `together`; or
`overlap`, the default with the stagger bounds above), `unit` (`row` groups
the items by the rows actually laid out at the audited width; `item`, `card`,
`step` and `section` are one item each), `order` (`document` or `reverse`)
and `direction` (`from-right`, `from-left`, `from-bottom`, `from-top`, or one
per unit in play order). The `stagger` scenario then reports each unit's
start and end and fails a unit that starts before the previous one finished,
a row whose cards do not start together, the wrong order or the wrong
direction; a direction that could not be seen is unverified.

A dropdown or accordion is a motion check of `kind: "disclosure"`: `target`
is the control that toggles it, `panel` the collapsing region, `field`
optionally a form field inside it and `after` optionally the element below
it. The check opens and closes it straight through and interrupted halfway,
and fails a collapsed panel that keeps height or keyboard focus, an open
panel that is not its content height, content below that does not follow,
an interruption that jumps instead of continuing, or a typed value lost on
closing and reopening.

Write these checks from the record made before implementing (section 0),
and run them at a desktop and a mobile width, with slow loading, on a
revisit, by keyboard and with reduced motion. Still frames confirm the final
layout; order and timing are confirmed only from the browser playing them.
When shared motion code and page changes land in separate pull requests,
run the main checks again on the combined result.

Results are never rounded up. A scenario with nothing to observe in the block
(no image, no control, no items) is `not-applicable`. One that could not be
observed — no link named for `client-nav`, a page the browser will not keep in
bfcache, a scroll position that was not restored — is `unverified`, and the
check is then `inconclusive`, not passed; a scenario you list explicitly and
that cannot be observed fails. `devup_runtime_audit` ingest folds this into
`motionEvidence`: a candidate is `verified` only by a passing check at a
mobile and a desktop width with nothing left unverified.

`devup_ui_validate` reports what the source alone proves, for keyframes and
for a motion library alike: `ssr-hidden-reveal`, `reveal-replays`,
`reveal-moves-background`, `stagger-too-long`, `motion-without-reduced-motion`
(for entrances and for repeating emphasis loops) and, as information,
`entrance-uses-motion-library`. Inside a `data-reveal-sequence="sequential"`
group it reports `sequence-overlaps` (a per-item delay shorter than the
item's duration) and `sequence-animates-container` (the group itself
animates). For a disclosure it reports `disclosure-collapsed-focusable`,
`disclosure-fixed-max-height` and, as information, `disclosure-unmounts-form`.

Still a judgement, not a measurement: whether motion suits the block at all.
Report each item as verified or explicitly unverified, with the width it was
checked at; never report motion as done from a final screenshot.
