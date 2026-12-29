'use strict';
// The screens. The program sends `show(...)`, and gets back what was pressed with `tell(...)`.
const $ = s => document.querySelector(s), main = $('#main');
const esc = s => String(s ?? '').replace(/[&<>"]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const tell = o => window.ipc?.postMessage(JSON.stringify(o));
const tick = (id, words, on, more = '') => `<label class="ck ${more}"><input type="checkbox" id="${id}" ${on ? 'checked' : ''}><span>${words}</span></label>`;
let from = {}, chosen = null, now = '', timer = 0;

const SCREENS = {
  start(s) {
    const it = s.installed, same = it && it.version === s.version;
    const go = !it ? 'Install' : same ? 'Install again' : 'Update';
    const lead = !it ? 'Pack and ship the orders from all your stores, by hand or by voice.'
      : it.newer ? `You have version ${esc(it.version)}, which is newer than this one (${esc(s.version)}).`
      : same ? `Version ${esc(it.version)} is installed. Installing it again repairs it. Your orders stay.`
      : `This puts version ${esc(s.version)} in place of ${esc(it.version)}. Your orders stay.`;
    return `<h1>OpenShip</h1><p class="lead">${lead}</p>
      ${s.old ? tick('old', 'Also remove Test 1, the older version. Its list is kept, and OpenShip copies it.', s.takeold, 'old') : ''}
      <div class="acts">${it?.newer ? `<button class="btn go" id="later">Keep it</button><button class="btn" id="go">Install ${esc(s.version)} anyway</button>` : `<button class="btn go" id="go">${go}</button>`}${it?.newer ? '' : `<button class="btn" id="more" aria-expanded="false" aria-controls="opts">Options<svg viewBox="0 0 12 8" aria-hidden="true"><path d="M1.500 1.500L6 6l4.500-4.500"/></svg></button>`}</div>
      <div class="opts" id="opts" hidden>
        <label class="t" for="folder">Folder</label>
        <div class="row"><input id="folder" value="${esc(s.folder)}" spellcheck="false" ${it ? 'readonly' : ''}>${it ? '' : '<button class="btn low" id="browse">Change</button>'}</div>
        ${tick('desktop', 'Put it on the desktop', s.desktop)}${tick('menu', 'Put it in the Start menu', s.menu)}${tick('boot', 'Open OpenShip when Windows starts', s.boot)}
      </div>
      <p class="dim sm foot">Version ${esc(s.version)}. Takes ${s.size} MB. Only for you on this PC.</p>`;
  },
  running: () => `<h1>OpenShip is open</h1><p class="lead">It has to close first. Finish what you are doing in it, then go on.</p>
    <div class="acts"><button class="btn go" id="close">Close it and go on</button><button class="btn" id="back">Back</button></div><p class="say" id="say" role="status"></p>`,
  work: s => `<h1>${s.update ? 'Updating' : 'Installing'}</h1>
    <div class="bar" id="bar" role="progressbar" aria-label="Installing OpenShip" aria-valuemin="0" aria-valuemax="100" aria-valuenow="0"><i style="transform:scaleX(0)"></i></div>
    <p class="under"><span id="doing" role="status">Getting ready</span><b id="much" aria-hidden="true">0%</b></p>`,
  done(s) {
    const where = [s.menu && 'in the Start menu', s.desktop && 'on your desktop'].filter(Boolean).join(' and ');
    return `<h1>OpenShip is ready</h1><p class="lead">${where ? `You find it ${where}.` : `It is in ${esc(s.folder)}.`}${s.note ? ` ${esc(s.note)}` : ''}</p>
      <div class="acts"><button class="btn go" id="open">Open OpenShip</button><button class="btn" id="later">Not now</button></div>
      <p class="dim sm foot" id="soon" aria-hidden="true">It opens by itself in ${s.wait} seconds.</p>`;
  },
  failed: s => `<h1>That didn't work</h1><p class="lead">${esc(s.what)}</p><p class="note">${esc(s.todo)}</p>
    <div class="acts"><button class="btn go" id="again">Try again</button><button class="btn" id="plain">Use the plain installer</button></div>`,
};

const reading = () => ({ folder: $('#folder').value.trim(), desktop: $('#desktop').checked, menu: $('#menu').checked, boot: $('#boot').checked, old: !!$('#old')?.checked });
// The first screen as it was left.
const again = () => { const { old, ...rest } = chosen || {}; return { ...from, ...rest, takeold: old }; };
function screen(name, s) {
  clearInterval(timer);
  now = name;
  document.body.className = name === 'work' ? 'busy' : '';
  main.className = '';
  main.innerHTML = SCREENS[name](s);
  void main.offsetWidth;
  main.className = 'in';
  // The keyboard and a screen reader go on from here. The button brings the words above it along.
  main.querySelectorAll('h1,.lead,.note').forEach((e, i) => { e.id = 'said' + i; });
  $('.btn.go')?.setAttribute('aria-describedby', 'said0 said1 said2');
  ($('.btn.go') || main).focus({ preventScroll: true });
}
const options = on => { $('#opts').hidden = !on; $('#more')?.setAttribute('aria-expanded', on); main.classList.toggle('open', on); $('#folder').scrollLeft = 9999; };

// What the program says.
const HEAR = {
  start(s) { from = s; screen('start', again()); },
  running() { screen('running', {}); },
  stuck() { $('#say') && ($('#say').textContent = "It didn't close. Look at its window, then press the button again."); if ($('#close')) $('#close').disabled = false; },
  folder(s) { if (now === 'start') $('#folder').value = s.folder; },
  bad(s) { screen('start', again()); options(true); main.insertAdjacentHTML('beforeend', `<p class="say" role="alert">${esc(s.what)}</p>`); $('#folder').focus(); },
  work(s) { screen('work', s); Box.start(); },
  step(s) {
    if (now !== 'work') return;
    const p = Math.floor(s.at * 100);
    $('#bar').setAttribute('aria-valuenow', p); $('#bar i').style.transform = `scaleX(${s.at})`; $('#much').textContent = p + '%';
    if ($('#doing').textContent !== s.doing) $('#doing').textContent = s.doing;
    Box.progress(s.at);
  },
  async done(s) {
    HEAR.step({ at: 1, doing: 'Closing the box' });
    await Box.finish();
    let left = 8;
    screen('done', { ...s, wait: left });
    timer = setInterval(() => { left--; if (left > 0) $('#soon').textContent = `It opens by itself in ${left} second${left > 1 ? 's' : ''}.`; else opening(); }, 1000);
  },
  failed(s) { Box.halt(); screen('failed', s); },
};
const show = o => HEAR[o.show](o);
function opening() {
  clearInterval(timer);
  $('#open').disabled = true; $('#soon').textContent = 'Opening.';
  tell({ do: 'open' });
}

const PRESS = {
  min: () => tell({ do: 'min' }),
  shut: () => tell({ do: 'quit' }),
  go() { chosen = reading(); tell({ do: 'install', ...chosen }); },
  more: () => options($('#opts').hidden),
  browse: () => tell({ do: 'browse', folder: $('#folder').value }),
  close(b) { b.disabled = true; $('#say').textContent = 'Closing it.'; tell({ do: 'close', ...chosen }); },
  back: () => HEAR.start(from),
  open: opening,
  later: () => tell({ do: 'quit' }),
  again: () => tell({ do: 'install', ...chosen }),
  plain: () => tell({ do: 'plain' }),
};
addEventListener('click', e => { const b = e.target.closest('button'); if (b && !b.disabled) PRESS[b.id]?.(b); });
addEventListener('keydown', e => {
  if (e.key === 'Escape' && now === 'start' && !$('#opts').hidden) { options(false); $('#more')?.focus(); }
  if (e.key === 'Enter' && e.target.id === 'folder') $('#go').click();
  // The browser's own keys, like reload and print, have no place here.
  if (e.key === 'F5' || e.ctrlKey && /^[rpfgjsuo+=-]$/i.test(e.key)) e.preventDefault();
});
// The window has no bar of its own, so any empty spot moves it.
addEventListener('mousedown', e => { if (e.button === 0 && !e.target.closest('button,input,label,#hit')) tell({ do: 'drag' }); });
addEventListener('contextmenu', e => { if (!e.target.closest('input')) e.preventDefault(); });
document.fonts.ready.then(() => tell({ do: 'ready' }));
