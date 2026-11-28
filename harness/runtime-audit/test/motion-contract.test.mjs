// Request-shaped motion in a real browser: a group played one unit after
// another (by item or by laid-out row, in either order and direction), reduced
// motion switched on mid-use, and a disclosure opened, closed and interrupted.
// Each correct page passes; each page that breaks one rule fails on it.
import assert from 'node:assert/strict';
import test from 'node:test';
import {createServer} from 'node:http';
import {chromium} from 'playwright';
import {runMotionCheck} from '../motion-checks.mjs';

const VIEWPORTS=[{width:390,height:844},{width:1440,height:900}];
const spacer='<div style="height:2200px"></div>';

// A card group on a clock. `step` is the wait per index; `rows` gives each
// card the index of the row it is laid out in; `reverse` plays the last card
// first; `container` animates the group itself; `reduce` is `css` (a media
// rule, live) or `load` (read once at load); `pulse` adds a looping emphasis.
const group=query=> {
 const step=Number(query.get('step')),duration=Number(query.get('duration')),count=Number(query.get('count')??4);
 const dx=Number(query.get('dx')??0),dy=Number(query.get('dy')??16),container=query.has('container'),pulse=query.has('pulse'),reduce=query.get('reduce')??'css';
 return `<!doctype html><style>
@keyframes rise{from{opacity:0;transform:translate(${dx}px,${dy}px)}to{opacity:1;transform:translate(0,0)}}
@keyframes pulse{50%{transform:scale(1.4)}}
#reveal{display:flex;flex-wrap:wrap;gap:8px}.item{width:160px;height:80px}.dot{display:block;width:8px;height:8px;background:red}
#reveal.pending ${container?'':'.item'}{opacity:0}
#reveal.in ${container?'':'.item'}{animation:rise ${duration}ms linear both;animation-delay:calc(var(--i) * ${step}ms)}
${pulse?'#reveal .dot{animation:pulse 600ms infinite}':''}
${reduce==='css'?'@media (prefers-reduced-motion: reduce){#reveal,#reveal .item,#reveal .dot{animation:none!important}}':'.still .item,.still .dot,.still{animation:none!important}'}
</style><body style="margin:0">${spacer}
<section id="reveal">${pulse?'<i class="dot"></i>':''}${Array.from({length:count},(_,index)=>`<div class="item">Card ${index+1}</div>`).join('')}</section>
${spacer}<script>
const node=document.querySelector('#reveal'),items=[...node.querySelectorAll('.item')];
${reduce==='load'?"if(matchMedia('(prefers-reduced-motion: reduce)').matches)node.classList.add('still');":''}
const tops=[...new Set(items.map(item=>item.offsetTop))].sort((a,b)=>a-b);
items.forEach((item,index)=>item.style.setProperty('--i',${query.has('rows')?'tops.indexOf(item.offsetTop)':query.has('reverse')?'items.length-1-index':'index'}));
if(node.getBoundingClientRect().top>=innerHeight){node.classList.add('pending');const observer=new IntersectionObserver(entries=>entries.forEach(entry=>{if(!entry.isIntersecting)return;node.classList.replace('pending','in');observer.disconnect();}));observer.observe(node);}
</script></body>`;
};

// An accordion. `good` animates grid-template-rows to the content height,
// is inert while closed and keeps its field mounted. Every other mode breaks
// exactly one of those.
const accordion=mode=>`<!doctype html><style>
#panel{display:grid;grid-template-rows:0fr;transition:grid-template-rows 300ms linear${mode==='padded'?';padding:12px 0':''}}
#panel.open{grid-template-rows:1fr}
#panel>div{overflow:hidden;min-height:0${mode==='capped'?';max-height:100px':''}}
</style><body style="margin:0"><button id="toggle" aria-expanded="false">Question</button>
<div id="panel"${mode==='focusable'?'':' inert'}><div><p style="margin:0;height:200px">Answer</p><input id="field"></div></div>
<p id="after" style="margin:0">After</p><script>
const panel=document.querySelector('#panel'),toggle=document.querySelector('#toggle'),inner=panel.firstElementChild;let open=false;
const field='<input id="field">';
toggle.addEventListener('click',()=> {
 open=!open;toggle.setAttribute('aria-expanded',String(open));
 if(${JSON.stringify(mode)}!=='focusable')panel.inert=!open;
 if(${JSON.stringify(mode)}==='unmount'){if(open&&!panel.querySelector('#field'))inner.insertAdjacentHTML('beforeend',field);if(!open)panel.querySelector('#field')?.remove();}
 if(${JSON.stringify(mode)}==='jump'){
  // Restarts from an end on every click instead of the current height.
  panel.style.transition='none';panel.style.gridTemplateRows=open?'0fr':'1fr';panel.offsetHeight;panel.style.transition='';panel.style.gridTemplateRows='';
 }
 panel.classList.toggle('open',open);
});
</script></body>`;

async function withPages(run) {
 const server=createServer((request,response)=> {
  const url=new URL(request.url,'http://local');
  const body=url.searchParams.get('kind')==='accordion'?accordion(url.searchParams.get('mode')):group(url.searchParams);
  response.writeHead(200,{'content-type':'text/html','cache-control':'no-cache'});response.end(body);
 });
 await new Promise(done=>server.listen(0,'127.0.0.1',done));
 const browser=await chromium.launch();
 try {
  const check=async(query,options,viewport=VIEWPORTS[0])=> {
   const tab=await browser.newPage({viewport});
   await tab.goto(`http://127.0.0.1:${server.address().port}/?${query}`);
   const report=await runMotionCheck(tab,{candidateId:`motion:${query}`,durationMs:300,settleMs:150,...options});
   await tab.close();return report;
  };
  await run(check);
 } finally {await browser.close();await new Promise(done=>server.close(done));}
}

const reveal=(extra={})=>({kind:'reveal',target:'#reveal',items:'.item',durationMs:300,scenarios:['stagger'],...extra});
const stagger=report=>report.measured.scenarios.stagger;

test('a sequential group plays each card after the previous one finished', {timeout:600000}, async()=> {
 await withPages(async check=> {
  for(const viewport of VIEWPORTS) {
   const sequential=await check('step=300&duration=300',reveal({sequence:'sequential'}),viewport);
   assert.equal(sequential.status,'pass',JSON.stringify(stagger(sequential)));
   assert.equal(stagger(sequential).contract.units.length,4);
   // A 60ms stagger overlaps: card 2 starts while card 1 is still entering.
   const overlapped=stagger(await check('step=60&duration=300',reveal({sequence:'sequential'}),viewport));
   assert.equal(overlapped.status,'fail',JSON.stringify(overlapped));
   assert.match(overlapped.reason,/before unit 1 finished/);
  }
  // The group element animating moves every card at once.
  const container=stagger(await check('step=0&duration=300&container=1',reveal({sequence:'sequential'})));
  assert.equal(container.status,'fail',JSON.stringify(container));
  assert.match(container.contract.failures.join(';'),/group element itself animates/);
 });
});

test('rows are the rows laid out at each width, and order and direction are both kept', {timeout:600000}, async()=> {
 await withPages(async check=> {
  // Two rows of two at 390px, one row of four at 1440px.
  for(const [viewport,rows] of [[VIEWPORTS[0],2],[VIEWPORTS[1],1]]) {
   const byRow=await check('step=300&duration=300&rows=1',reveal({sequence:'sequential',unit:'row'}),viewport);
   assert.equal(byRow.status,'pass',JSON.stringify(stagger(byRow)));
   assert.equal(stagger(byRow).contract.units.length,rows);
  }
  // Card by card is not row by row on mobile.
  const cardByCard=stagger(await check('step=300&duration=300',reveal({sequence:'sequential',unit:'row'})));
  assert.equal(cardByCard.status,'fail',JSON.stringify(cardByCard));
  // "Right card first, moving from right to left".
  const options=reveal({sequence:'sequential',order:'reverse',direction:'from-right'});
  assert.equal((await check('step=300&duration=300&reverse=1&dx=24&dy=0',options,VIEWPORTS[1])).status,'pass');
  const wrongOrder=stagger(await check('step=300&duration=300&dx=24&dy=0',options,VIEWPORTS[1]));
  assert.match(wrongOrder.reason,/started before unit/);
  const wrongDirection=stagger(await check('step=300&duration=300&reverse=1&dx=-24&dy=0',options,VIEWPORTS[1]));
  assert.match(wrongDirection.reason,/did not enter from-right/);
 });
});

test('reduced motion switched on mid-use stops the entrance and the emphasis loop', {timeout:600000}, async()=> {
 await withPages(async check=> {
  const options=reveal({durationMs:800,scenarios:['reduced-motion-toggle']});
  const live=await check('step=0&duration=800&pulse=1&reduce=css',options);
  assert.equal(live.measured.scenarios['reduced-motion-toggle'].status,'pass',JSON.stringify(live.measured.scenarios['reduced-motion-toggle']));
  // Read once at load: switching it on later changes nothing.
  const once=(await check('step=0&duration=800&pulse=1&reduce=load',options)).measured.scenarios['reduced-motion-toggle'];
  assert.equal(once.status,'fail',JSON.stringify(once));
  assert.match(once.reason,/kept running/);
 });
});

test('an accordion collapses to nothing, opens to its content and continues when interrupted', {timeout:600000}, async()=> {
 await withPages(async check=> {
  const options={kind:'disclosure',target:'#toggle',panel:'#panel',field:'#field',after:'#after',durationMs:300};
  for(const viewport of VIEWPORTS) {
   const good=await check('kind=accordion&mode=good',options,viewport);
   assert.equal(good.status,'pass',JSON.stringify(good));
  }
  for(const [mode,reason] of [
   ['focusable',/take keyboard focus/],
   ['padded',/still takes 24px/],
   ['capped',/does not follow its content height/],
   ['jump',/jumped from/],
   ['unmount',/form value .* was lost/],
  ]) {
   const report=await check(`kind=accordion&mode=${mode}`,options);
   assert.equal(report.status,'fail',`${mode}: ${JSON.stringify(report.measured.disclosure)}`);
   assert.match(report.reason,reason,mode);
  }
 });
});
