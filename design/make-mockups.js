// Generates the floating-bar UI option mockups (HTML -> PNG with headless Edge).
// Run: node make-mockups.js   (writes floating-options/*.png)
const fs = require('fs'), path = require('path'), cp = require('child_process');
const out = path.join(__dirname, 'floating-options');
const { pathToFileURL } = require('url');
const fontDir = pathToFileURL(path.join(__dirname, '..', 'assets', 'fonts')).href;

const ICON = {
  down: '<path d="M12 4v11M7 11l5 5 5-5M5 20h14"/>',
  play: '<path d="M8 5.5v13l11-6.5z" fill="currentColor"/>',
  pause: '<path d="M8 5v14M16 5v14"/>',
  list: '<path d="M9 7h11M9 12h11M9 17h11M4.5 7h.01M4.5 12h.01M4.5 17h.01"/>',
  clock: '<circle cx="12" cy="12" r="8"/><path d="M12 7.5V12l3 2"/>',
  warn: '<path d="M12 4 3.5 19h17z" fill="currentColor"/>',
  film: '<rect x="3.5" y="6" width="17" height="12" rx="3"/><path d="M10.5 9.5v5l4-2.5z" fill="currentColor"/>',
  note: '<circle cx="8.5" cy="17" r="2.6" fill="currentColor"/><path d="M11 17V5l7 2.5"/>',
  doc: '<rect x="6" y="3.5" width="12" height="17" rx="2.5"/><path d="M9 9h6M9 13h6M9 17h3"/>',
  archive: '<rect x="3.5" y="5" width="17" height="4.5" rx="1.5"/><path d="M5.5 9.5V18a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2V9.5M10 13h4"/>',
  grid: '<rect x="4.5" y="4.5" width="6" height="6" rx="1.6" fill="currentColor"/><rect x="13.5" y="4.5" width="6" height="6" rx="1.6" fill="currentColor"/><rect x="4.5" y="13.5" width="6" height="6" rx="1.6" fill="currentColor"/><rect x="13.5" y="13.5" width="6" height="6" rx="1.6" fill="currentColor"/>',
  photo: '<rect x="3.5" y="5.5" width="17" height="13" rx="3"/><circle cx="9" cy="10.5" r="1.4" fill="currentColor"/><path d="M5 17l4.5-4.5 3 3 2.5-2.5 4 4"/>',
  gear: '<circle cx="12" cy="12" r="3.2"/><path d="M12 3.5v2.6M12 17.9v2.6M3.5 12h2.6M17.9 12h2.6M6 6l1.8 1.8M16.2 16.2 18 18M18 6l-1.8 1.8M7.8 16.2 6 18"/>',
  search: '<circle cx="11" cy="11" r="6.5"/><path d="m16 16 4 4"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  folder: '<path d="M3.5 8a2 2 0 0 1 2-2h4l2 2.2h7a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>',
  x: '<path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/>',
  sun: '<circle cx="12" cy="12" r="4"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6 7 7M17 17l1.4 1.4M18.4 5.6 17 7M7 17l-1.4 1.4"/>',
  moon: '<path d="M19 14.5A7.5 7.5 0 0 1 9.5 5a7.5 7.5 0 1 0 9.5 9.5z" fill="currentColor"/>',
  wifi: '<path d="M3.5 9.5a12 12 0 0 1 17 0M6.5 12.8a8 8 0 0 1 11 0M9.5 16a4 4 0 0 1 5 0"/><circle cx="12" cy="19" r="1" fill="currentColor"/>',
  phone: '<rect x="7.5" y="3" width="9" height="18" rx="2.4"/><path d="M11 18h2"/>',
};
const ic = (n, s = 18, w = 1.9) => `<svg width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round">${ICON[n]}</svg>`;
const tile = (n, c, s = 22) => `<span class="tile" style="width:${s}px;height:${s}px"><span style="color:${c};display:grid">${ic(n, Math.round(s * 0.62), 2.1)}</span></span>`;

const ROWS = [
  { n: 'Big Buck Bunny 60fps 4K.mp4', ext: 'MP4', c: '#af52de', p: 62, sub: '1.4 GB of 2.3 GB · 14.2 MB/s · 1 min left', combo: true },
  { n: 'ubuntu-26.04-desktop-amd64.iso', ext: 'ISO', c: '#5e5ce6', p: 38, sub: '1.9 GB of 5.1 GB · 8.1 MB/s · 6 min left' },
  { n: 'Project-Files-Final.zip', ext: 'ZIP', c: '#ff9f0a', p: 71, sub: 'Paused · 71% · 412 MB of 580 MB', paused: true },
  { n: 'Podcast #212 - Rust in 2026.mp3', ext: 'MP3', c: '#ff375f', done: true, sub: '48.2 MB · Today, 11:02' },
  { n: 'SetupFoo-2.4.1.exe', ext: 'EXE', c: '#30b0c7', done: true, sub: '96.4 MB · Today, 10:41' },
  { n: 'Holiday-photos-2026.zip', ext: 'ZIP', c: '#ff9f0a', done: true, sub: '1.1 GB · Yesterday, 21:15' },
];

const css = (dark) => `
@font-face{font-family:Inter;src:url('${fontDir}/Inter-Regular.ttf');font-weight:400}
@font-face{font-family:Inter;src:url('${fontDir}/Inter-SemiBold.ttf');font-weight:600 700}
*{box-sizing:border-box;margin:0;padding:0}
:root{
 --bg:${dark ? '#141415' : '#e9e9ef'}; --wall:${dark ? 'radial-gradient(1200px 700px at 15% 0%,#1d1d1f 0%,#121213 60%)' : 'radial-gradient(1200px 700px at 15% 0%,#ffffff 0%,#dcdce6 70%)'};
 --glass:${dark ? 'rgba(44,44,48,.82)' : 'rgba(255,255,255,.82)'};
 --label:${dark ? '#f5f5f7' : '#1c1c1e'}; --sec:${dark ? '#a1a1a8' : '#6c6c72'}; --ter:${dark ? '#6e6e76' : '#9a9aa2'};
 --fill:${dark ? 'rgba(255,255,255,.09)' : 'rgba(0,0,0,.06)'}; --sep:${dark ? 'rgba(255,255,255,.08)' : 'rgba(0,0,0,.07)'};
 --rim:${dark ? 'rgba(255,255,255,.12)' : 'rgba(255,255,255,.9)'}; --edge:${dark ? 'rgba(0,0,0,.5)' : 'rgba(0,0,0,.08)'};
 --shadow:${dark ? '0 18px 50px rgba(0,0,0,.55)' : '0 18px 50px rgba(40,40,70,.18)'}; --accent:#0a84ff;
 --tile-top:${dark ? '#56565e' : '#ffffff'}; --tile-bot:${dark ? '#323238' : '#e8e8ee'};
}
body{width:1400px;height:900px;background:var(--wall);font-family:Inter,system-ui,sans-serif;color:var(--label);font-size:13.5px;overflow:hidden;position:relative}
.glass{background:var(--glass);border-radius:20px;box-shadow:var(--shadow),inset 0 0 0 1px var(--rim),0 0 0 .5px var(--edge)}
.tile{display:inline-grid;place-items:center;border-radius:26%;background:linear-gradient(180deg,var(--tile-top),var(--tile-bot));box-shadow:inset 0 .5px 0 var(--rim),0 0 0 .5px var(--edge),0 1px 2px rgba(0,0,0,.18);flex:none}
.pill{display:inline-flex;align-items:center;gap:6px;height:30px;padding:0 14px;border-radius:15px;background:var(--fill);font-weight:600;font-size:12.5px;white-space:nowrap}
.pill.pri{background:var(--accent);color:#fff}
.ibtn{width:30px;height:30px;border-radius:50%;display:grid;place-items:center;color:var(--sec)}
.ibtn.on{background:rgba(10,132,255,.2);color:var(--accent)}
.badge{width:38px;height:38px;border-radius:10px;display:grid;place-items:center;font-weight:700;font-size:10px;flex:none}
.bar{height:5px;border-radius:3px;background:var(--fill);overflow:hidden}
.bar i{display:block;height:100%;border-radius:3px;background:var(--accent)}
.bar.pa i{background:var(--ter)}
.sec{color:var(--sec)}.small{font-size:11.5px}.semi{font-weight:600}
.chip{display:inline-flex;align-items:center;gap:5px;height:20px;padding:0 8px;border-radius:10px;background:rgba(10,132,255,.16);color:var(--accent);font-size:11px;font-weight:600}
.flow{letter-spacing:-1px;font-weight:700}
.title{font-size:26px;font-weight:700;letter-spacing:-.3px}
.label{position:absolute;left:24px;bottom:12px;font-size:12px;color:var(--ter)}
`;
const rowHtml = (r, opt = {}) => {
  const bar = r.done ? '' : `<div class="bar ${r.paused ? 'pa' : ''}" style="margin:6px 0 5px"><i style="width:${r.p}%"></i></div>`;
  const combo = r.combo ? ` <span class="chip"><span class="flow">›››</span> Combined</span>` : '';
  return `<div style="display:flex;align-items:center;gap:14px;padding:${opt.pad || 11}px 14px;border-bottom:1px solid var(--sep)">
   <div class="badge" style="background:${r.c}33;color:${r.c}">${r.ext}</div>
   <div style="flex:1;min-width:0"><div class="semi" style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${r.n}</div>${bar}<div class="sec small">${r.sub}${combo}</div></div>
   <div style="display:flex;gap:2px">${r.done ? `<span class="ibtn">${ic('folder', 16)}</span>` : `<span class="ibtn">${ic(r.paused ? 'play' : 'pause', 16)}</span>`}<span class="ibtn">${ic('x', 15)}</span></div></div>`;
};
const NAV = [['down', '#0a84ff', 'All Downloads', 26], ['play', '#30d158', 'Downloading', 2], ['list', '#ff9f0a', 'Queue', 0], ['clock', '#8e7cf0', 'History', 22], ['warn', '#ff453a', 'Unfinished', 4]];
const CATS = [['film', '#af52de', 'Video'], ['note', '#ff375f', 'Music'], ['doc', '#0a84ff', 'Documents'], ['archive', '#ff9f0a', 'Compressed'], ['grid', '#5e5ce6', 'Programs'], ['photo', '#30d158', 'Images']];
const speedPill = `<div class="pill">${ic('wifi', 14)} 8.1 MB/s <span class="sec">+</span> ${ic('phone', 14)} 6.1 MB/s <span class="chip"><span class="flow">›››</span> 14.2 MB/s</span></div>`;
let dark = false;

const A = () => `
<div class="glass" style="position:absolute;left:24px;top:24px;bottom:34px;width:250px;padding:16px 12px;display:flex;flex-direction:column">
  <div style="display:flex;align-items:center;gap:10px;padding:2px 6px 14px">${tile('down', '#0a84ff', 28)}<b style="font-size:14px">Fast Download Manager</b></div>
  <div class="pill" style="width:100%;color:var(--sec);font-weight:400;margin-bottom:14px">${ic('search', 15)} Search</div>
  <div class="sec small semi" style="padding:0 8px 6px">Library</div>
  ${NAV.map((n, i) => `<div style="display:flex;align-items:center;gap:10px;height:32px;padding:0 8px;border-radius:9px;${i == 0 ? 'background:var(--fill)' : ''}">${tile(n[0], n[1])}<span>${n[2]}</span><span class="sec small" style="margin-left:auto">${n[3] || ''}</span></div>`).join('')}
  <div class="sec small semi" style="padding:14px 8px 6px">Categories</div>
  ${CATS.map(n => `<div style="display:flex;align-items:center;gap:10px;height:32px;padding:0 8px">${tile(n[0], n[1])}<span>${n[2]}</span></div>`).join('')}
  <div style="margin-top:auto;padding:0 8px"><div class="semi">↓ 14.2 MB/s</div><div class="sec small" style="margin:2px 0 10px">Wi-Fi 8.1 · iPhone 6.1 MB/s</div>
  <div style="display:flex;align-items:center;gap:10px;height:32px">${tile('gear', '#8e8e93')}<span>Settings</span></div></div>
</div>
<div style="position:absolute;left:300px;right:24px;top:24px;display:flex;align-items:flex-start;justify-content:space-between">
  <div><div class="title">All Downloads</div><div class="sec small" style="margin-top:2px">26 items · 2 downloading</div></div>
  <div style="display:flex;gap:12px;align-items:center"><div class="glass" style="border-radius:20px;padding:5px;display:flex;gap:2px"><span class="ibtn">${ic(dark ? 'moon' : 'sun', 17)}</span><span class="ibtn on">${ic('list', 17)}</span><span class="ibtn">${ic('play', 15)}</span><span class="ibtn">${ic('pause', 15)}</span></div><span class="pill pri" style="height:40px;padding:0 20px">${ic('plus', 14, 2.4)} New Download</span></div>
</div>
<div style="position:absolute;left:300px;right:24px;top:108px">${ROWS.map(r => rowHtml(r, { pad: 13 })).join('')}</div>
<div class="label">Option A · Floating sidebar + capsule toolbar</div>`;

const B = () => `
<div class="glass" style="position:absolute;left:50%;transform:translateX(-50%);top:22px;border-radius:30px;padding:8px 10px;display:flex;align-items:center;gap:6px">
  <div style="display:flex;align-items:center;gap:8px;padding:0 10px 0 6px">${tile('down', '#0a84ff', 26)}<b>FDM</b></div>
  ${['All', 'Active', 'Queue', 'History', 'Video', 'Music', 'Docs', 'Apps'].map((t, i) => `<span class="pill" style="${i == 0 ? 'background:var(--label);color:var(--bg)' : 'background:transparent;color:var(--sec)'}">${t}</span>`).join('')}
  <span style="width:1px;height:20px;background:var(--sep);margin:0 6px"></span>
  <span class="pill" style="width:170px;color:var(--sec);font-weight:400">${ic('search', 14)} Search</span>
  <span class="pill pri">${ic('plus', 13, 2.4)} New</span><span class="ibtn">${ic('gear', 17)}</span>
</div>
<div style="position:absolute;left:90px;right:90px;top:104px;display:grid;grid-template-columns:1fr 1fr;gap:16px">
${ROWS.slice(0, 4).map(r => `<div class="glass" style="padding:16px;border-radius:18px"><div style="display:flex;gap:12px;align-items:center"><div class="badge" style="background:${r.c}33;color:${r.c}">${r.ext}</div><div style="flex:1;min-width:0"><div class="semi" style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${r.n}</div><div class="sec small">${r.sub}</div></div></div>
 ${r.done ? '<div style="height:6px"></div>' : `<div class="bar ${r.paused ? 'pa' : ''}" style="margin:14px 0 8px;height:7px"><i style="width:${r.p}%"></i></div><div style="display:flex;justify-content:space-between;align-items:center"><span class="semi">${r.p}%</span>${r.combo ? '<span class="chip"><span class="flow">›››</span> Combined</span>' : ''}</div>`}</div>`).join('')}
</div>
<div class="glass" style="position:absolute;left:90px;right:90px;top:430px"><div style="padding:6px 0">${ROWS.slice(3).map(r => rowHtml(r, { pad: 10 })).join('')}</div></div>
<div class="glass" style="position:absolute;left:50%;transform:translateX(-50%);bottom:30px;border-radius:26px;padding:8px 12px;display:flex;gap:10px;align-items:center">${speedPill}<span class="pill">${ic('pause', 14)} Pause all</span></div>
<div class="label">Option B · Top dock + floating cards + bottom speed pill</div>`;

const C = () => `
<div style="position:absolute;left:80px;top:50px;width:560px">
  <div class="sec small semi" style="margin:0 0 10px 6px">COMPACT: always-on-top mini bar</div>
  <div class="glass" style="border-radius:28px;padding:10px 12px 10px 14px;display:flex;align-items:center;gap:12px">
    ${tile('down', '#0a84ff', 30)}
    <div style="flex:1;min-width:0"><div style="display:flex;justify-content:space-between"><span class="semi">Big Buck Bunny 60fps 4K.mp4</span><span class="semi">62%</span></div>
    <div class="bar" style="margin:6px 0 4px"><i style="width:62%"></i></div><div class="sec small">14.2 MB/s · 1 min left <span class="chip" style="margin-left:6px"><span class="flow">›››</span> Wi-Fi + iPhone</span></div></div>
    <span class="ibtn">${ic('pause', 16)}</span><span class="ibtn">${ic('plus', 17)}</span>
  </div>
  <div class="sec small semi" style="margin:40px 0 10px 6px">EXPANDED: pulls down from the bar</div>
  <div class="glass" style="border-radius:26px;overflow:hidden">
    <div style="display:flex;align-items:center;gap:12px;padding:12px 14px 10px">${tile('down', '#0a84ff', 30)}<b style="flex:1">2 downloading · 14.2 MB/s</b><span class="pill">Pause all</span><span class="pill pri">${ic('plus', 13, 2.4)} New</span></div>
    ${ROWS.slice(0, 5).map(r => rowHtml(r, { pad: 9 })).join('')}
    <div style="display:flex;gap:8px;padding:10px 14px"><span class="pill" style="flex:1;justify-content:center">All</span><span class="pill" style="flex:1;justify-content:center;background:transparent;color:var(--sec)">Queue</span><span class="pill" style="flex:1;justify-content:center;background:transparent;color:var(--sec)">History</span><span class="ibtn">${ic('gear', 17)}</span></div>
  </div>
</div>
<div style="position:absolute;left:700px;top:50px;width:620px">
  <div class="sec small semi" style="margin:0 0 10px 6px">NETWORKS: combined speed card</div>
  <div class="glass" style="padding:18px 20px;border-radius:24px">
    <div style="display:flex;align-items:baseline;gap:10px"><span style="font-size:40px;font-weight:700;letter-spacing:-1px">14.2</span><span class="sec">MB/s combined</span><span class="chip" style="margin-left:auto"><span class="flow">›››</span> Boosting</span></div>
    <div style="display:flex;gap:6px;margin:16px 0 8px;height:10px"><div style="flex:57;background:#0a84ff;border-radius:5px"></div><div style="flex:43;background:#30d158;border-radius:5px"></div></div>
    <div style="display:flex;justify-content:space-between" class="small"><span>Wi-Fi · 8.1 MB/s · 57%</span><span>iPhone · 6.1 MB/s · 43%</span></div>
  </div>
  <div class="sec small semi" style="margin:28px 0 10px 6px">THEME TOGGLE</div>
  <div class="glass" style="padding:14px 16px;border-radius:22px;display:flex;align-items:center;gap:12px">${tile('down', '#0a84ff', 26)}<span class="semi" style="flex:1">Fast Download Manager</span><span class="ibtn on">${ic(dark ? 'moon' : 'sun', 17)}</span></div>
</div>
<div class="label">Option C · Compact mini bar that expands, with a combined-network card</div>`;

const D = () => `
<div style="position:absolute;left:40px;top:34px;display:flex;align-items:center;gap:14px"><div class="title">Downloads</div><span class="chip"><span class="flow">›››</span> Combined 14.2 MB/s</span></div>
<div style="position:absolute;right:40px;top:30px;display:flex;gap:10px"><span class="pill" style="width:210px;color:var(--sec);font-weight:400;height:36px">${ic('search', 14)} Search</span><span class="pill pri" style="height:36px;padding:0 18px">${ic('plus', 14, 2.4)} New Download</span></div>
<div class="glass" style="position:absolute;left:40px;top:94px;width:820px;border-radius:22px;padding:4px 0">${ROWS.map(r => rowHtml(r, { pad: 13 })).join('')}</div>
<div class="glass" style="position:absolute;right:40px;top:94px;width:440px;border-radius:22px;padding:20px">
  <div style="display:flex;gap:12px;align-items:center"><div class="badge" style="background:#af52de33;color:#af52de;width:46px;height:46px">MP4</div><div><div class="semi">Big Buck Bunny 60fps 4K.mp4</div><div class="sec small">youtube.com · 2160p 60fps</div></div></div>
  <div style="font-size:44px;font-weight:700;letter-spacing:-1.5px;margin:18px 0 2px">62%</div>
  <div class="bar" style="height:8px"><i style="width:62%"></i></div>
  <div class="sec small" style="margin:8px 0 16px">1.4 GB of 2.3 GB · 1 min left</div>
  <div style="display:grid;grid-template-columns:1fr 1fr;gap:10px 16px"><div><div class="sec small">Speed</div><div class="semi">14.2 MB/s</div></div><div><div class="sec small">Connections</div><div class="semi">16 active</div></div><div><div class="sec small">Wi-Fi</div><div class="semi">8.1 MB/s</div></div><div><div class="sec small">iPhone</div><div class="semi">6.1 MB/s</div></div></div>
  <div style="display:flex;gap:8px;margin-top:18px"><span class="pill">${ic('pause', 14)} Pause</span><span class="pill">${ic('folder', 14)} Show</span><span class="pill">Copy Link</span></div>
</div>
<div class="glass" style="position:absolute;left:50%;transform:translateX(-50%);bottom:34px;border-radius:30px;padding:10px 14px;display:flex;gap:10px;align-items:center">
  ${[...NAV.slice(0, 5), ...CATS.slice(0, 4)].map((n, i) => `<div style="position:relative;${i == 5 ? 'margin-left:10px' : ''}">${tile(n[0], n[1], 44)}${i == 0 ? '<div style="position:absolute;left:50%;bottom:-8px;width:4px;height:4px;border-radius:2px;background:var(--label);transform:translateX(-50%)"></div>' : ''}</div>`).join('')}
  <span style="width:1px;height:34px;background:var(--sep);margin:0 6px"></span>${tile('gear', '#8e8e93', 44)}
</div>
<div class="label">Option D · Bottom dock of tiles + floating inspector</div>`;

// ---------- E: command bar (Spotlight style) ----------
const E = () => `
<div class="glass" style="position:absolute;left:50%;transform:translateX(-50%);top:70px;width:860px;border-radius:26px;overflow:hidden">
  <div style="display:flex;align-items:center;gap:12px;padding:18px 22px;border-bottom:1px solid var(--sep)">
    <span style="color:var(--sec)">${ic('search', 22)}</span>
    <span style="font-size:20px;color:var(--ter);flex:1">Paste a link or search downloads</span>
    <span class="pill">Ctrl V</span><span class="pill pri">${ic('plus', 13, 2.4)} New</span>
  </div>
  <div style="display:flex;gap:8px;padding:12px 22px">${['All', 'Active 2', 'Queue', 'History', 'Video', 'Music', 'Docs'].map((t, i) => `<span class="pill" style="${i == 0 ? 'background:var(--label);color:var(--bg)' : ''}">${t}</span>`).join('')}</div>
  ${ROWS.map(r => rowHtml(r, { pad: 12 })).join('')}
  <div style="display:flex;align-items:center;gap:12px;padding:12px 22px">${speedPill}<span style="flex:1"></span><span class="ibtn">${ic(dark ? 'moon' : 'sun', 17)}</span><span class="ibtn">${ic('gear', 17)}</span></div>
</div>
<div class="label">Option E · Command bar: one floating panel in the middle, paste-first</div>`;

// ---------- F: slim icon rail + wide list + speed widget ----------
const F = () => `
<div class="glass" style="position:absolute;left:24px;top:24px;bottom:34px;width:72px;border-radius:26px;padding:14px 0;display:flex;flex-direction:column;align-items:center;gap:12px">
  ${tile('down', '#0a84ff', 36)}<div style="height:6px"></div>
  ${[...NAV, ...CATS.slice(0, 3)].map((n, i) => `<div style="position:relative">${tile(n[0], n[1], 36)}${i == 0 ? '<div style="position:absolute;left:-12px;top:10px;width:4px;height:16px;border-radius:2px;background:var(--accent)"></div>' : ''}</div>`).join('')}
  <div style="margin-top:auto;display:flex;flex-direction:column;gap:12px;align-items:center">${tile(dark ? 'moon' : 'sun', '#ff9f0a', 36)}${tile('gear', '#8e8e93', 36)}</div>
</div>
<div style="position:absolute;left:124px;right:30px;top:26px;display:flex;align-items:center;gap:14px"><div class="title">All Downloads</div><span class="sec small">26 items</span>
  <span style="flex:1"></span><span class="pill" style="width:240px;color:var(--sec);font-weight:400;height:36px">${ic('search', 14)} Search</span><span class="pill pri" style="height:36px;padding:0 18px">${ic('plus', 14, 2.4)} New Download</span></div>
<div class="glass" style="position:absolute;left:124px;right:30px;top:86px;border-radius:22px;padding:4px 0">${ROWS.map(r => rowHtml(r, { pad: 14 })).join('')}</div>
<div class="glass" style="position:absolute;right:46px;bottom:46px;width:300px;border-radius:24px;padding:16px 18px">
  <div style="display:flex;justify-content:space-between;align-items:baseline"><span class="sec small semi">LIVE SPEED</span><span class="chip"><span class="flow">›››</span> Combined</span></div>
  <div style="font-size:34px;font-weight:700;letter-spacing:-1px;margin:4px 0 8px">14.2 <span class="sec" style="font-size:14px;font-weight:400">MB/s</span></div>
  <svg width="264" height="46" viewBox="0 0 264 46"><path d="M0 38 L20 30 L40 34 L60 22 L80 26 L100 14 L120 20 L140 10 L160 16 L180 8 L200 14 L220 6 L240 12 L264 8" fill="none" stroke="#0a84ff" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/><path d="M0 42 L40 38 L80 40 L120 30 L160 34 L200 26 L264 28" fill="none" stroke="#30d158" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/></svg>
  <div class="small" style="display:flex;justify-content:space-between;margin-top:6px"><span style="color:#0a84ff">● Wi-Fi 8.1</span><span style="color:#30d158">● iPhone 6.1</span></div>
</div>
<div class="label">Option F · Slim icon rail + wide list + floating live-speed widget</div>`;

// ---------- G: media cards with progress rings + floating filter + FAB ----------
const ring = (p, c, s = 64) => { const r = s / 2 - 5, L = 2 * Math.PI * r; return `<svg width="${s}" height="${s}" viewBox="0 0 ${s} ${s}"><circle cx="${s / 2}" cy="${s / 2}" r="${r}" fill="none" stroke="var(--fill)" stroke-width="6"/><circle cx="${s / 2}" cy="${s / 2}" r="${r}" fill="none" stroke="${c}" stroke-width="6" stroke-linecap="round" stroke-dasharray="${(L * p / 100).toFixed(1)} ${L.toFixed(1)}" transform="rotate(-90 ${s / 2} ${s / 2})"/><text x="50%" y="54%" text-anchor="middle" dominant-baseline="middle" font-size="14" font-weight="700" fill="var(--label)" font-family="Inter">${p}%</text></svg>`; };
const G = () => `
<div class="glass" style="position:absolute;left:50%;transform:translateX(-50%);top:24px;border-radius:24px;padding:5px;display:flex;gap:2px">${['All', 'Downloading', 'Queue', 'History', 'Failed'].map((t, i) => `<span class="pill" style="height:34px;padding:0 20px;${i == 0 ? 'background:var(--label);color:var(--bg)' : 'background:transparent;color:var(--sec)'}">${t}</span>`).join('')}</div>
<div style="position:absolute;left:60px;right:60px;top:96px;display:grid;grid-template-columns:repeat(3,1fr);gap:18px">
${ROWS.map(r => `<div class="glass" style="padding:18px;border-radius:22px;height:190px;display:flex;flex-direction:column">
  <div style="display:flex;justify-content:space-between;align-items:flex-start"><div class="badge" style="background:${r.c}33;color:${r.c};width:46px;height:46px;font-size:11px">${r.ext}</div>${r.done ? `<span style="color:#30d158">${ic('down', 22)}</span>` : ring(r.p, r.paused ? 'var(--ter)' : 'var(--accent)')}</div>
  <div class="semi" style="margin-top:14px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${r.n}</div>
  <div class="sec small" style="margin-top:3px">${r.sub}</div>
  <div style="margin-top:auto;display:flex;gap:6px;align-items:center">${r.combo ? '<span class="chip"><span class="flow">›››</span> Combined</span>' : ''}<span style="flex:1"></span><span class="ibtn" style="background:var(--fill)">${ic(r.done ? 'folder' : (r.paused ? 'play' : 'pause'), 15)}</span><span class="ibtn" style="background:var(--fill)">${ic('x', 14)}</span></div></div>`).join('')}
</div>
<div class="glass" style="position:absolute;left:60px;bottom:34px;border-radius:26px;padding:8px 14px;display:flex;gap:10px;align-items:center">${speedPill}</div>
<div style="position:absolute;right:60px;bottom:34px;display:flex;gap:12px;align-items:center"><div class="glass" style="border-radius:50%;width:48px;height:48px;display:grid;place-items:center">${ic('gear', 20)}</div><div style="width:56px;height:56px;border-radius:50%;background:var(--accent);color:#fff;display:grid;place-items:center;box-shadow:0 10px 26px rgba(10,132,255,.5)">${ic('plus', 26, 2.4)}</div></div>
<div class="label">Option G · Progress-ring cards + floating filter, speed pill and add button</div>`;

// ---------- H: bento dashboard + menu-bar popover ----------
const H = () => `
<div style="position:absolute;left:40px;top:34px;display:flex;align-items:center;gap:12px">${tile('down', '#0a84ff', 30)}<div class="title">Fast Download Manager</div></div>
<div style="position:absolute;right:40px;top:30px;display:flex;gap:10px"><span class="pill pri" style="height:36px;padding:0 18px">${ic('plus', 14, 2.4)} New Download</span><span class="ibtn glass" style="width:36px;height:36px;border-radius:50%">${ic(dark ? 'moon' : 'sun', 17)}</span></div>
<div style="position:absolute;left:40px;top:92px;width:900px;display:grid;grid-template-columns:1.2fr 1fr;grid-template-rows:200px 190px 260px;gap:16px">
  <div class="glass" style="padding:20px;grid-row:span 1">
    <div class="sec small semi">COMBINED SPEED</div><div style="font-size:52px;font-weight:700;letter-spacing:-2px;margin:2px 0">14.2 <span class="sec" style="font-size:16px;font-weight:400;letter-spacing:0">MB/s</span></div>
    <svg width="400" height="64" viewBox="0 0 400 64"><path d="M0 52 L40 42 L80 48 L120 30 L160 36 L200 18 L240 28 L280 12 L320 22 L360 8 L400 14 L400 64 L0 64z" fill="rgba(10,132,255,.16)"/><path d="M0 52 L40 42 L80 48 L120 30 L160 36 L200 18 L240 28 L280 12 L320 22 L360 8 L400 14" fill="none" stroke="#0a84ff" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/></svg></div>
  <div class="glass" style="padding:20px"><div class="sec small semi">NETWORKS</div>
    <div style="display:flex;align-items:center;gap:10px;margin-top:14px">${tile('wifi', '#0a84ff', 30)}<div style="flex:1"><div class="semi">Wi-Fi</div><div class="bar" style="margin-top:5px"><i style="width:57%"></i></div></div><b>8.1</b></div>
    <div style="display:flex;align-items:center;gap:10px;margin-top:16px">${tile('phone', '#30d158', 30)}<div style="flex:1"><div class="semi">iPhone (USB)</div><div class="bar" style="margin-top:5px"><i style="width:43%;background:#30d158"></i></div></div><b>6.1</b></div></div>
  <div class="glass" style="padding:18px;grid-column:span 2;display:flex;gap:16px;align-items:center">
    <div class="badge" style="background:#af52de33;color:#af52de;width:56px;height:56px;font-size:12px">MP4</div>
    <div style="flex:1"><div class="semi" style="font-size:15px">Big Buck Bunny 60fps 4K.mp4 <span class="chip" style="margin-left:6px"><span class="flow">›››</span> Combined</span></div><div class="bar" style="height:8px;margin:10px 0 6px"><i style="width:62%"></i></div><div class="sec small">1.4 GB of 2.3 GB · 1 min left</div></div>
    <div style="font-size:34px;font-weight:700;letter-spacing:-1px">62%</div></div>
  <div class="glass" style="padding:6px 0;grid-column:span 2;overflow:hidden">${ROWS.slice(1, 5).map(r => rowHtml(r, { pad: 9 })).join('')}</div>
</div>
<div style="position:absolute;right:60px;top:110px;width:330px">
  <div class="sec small semi" style="margin:0 0 8px 6px">MENU-BAR / TRAY POPOVER</div>
  <div class="glass" style="border-radius:22px;padding:14px">
    <div style="display:flex;align-items:center;gap:10px;margin-bottom:10px">${tile('down', '#0a84ff', 24)}<b style="flex:1">2 downloading</b><span class="semi">14.2 MB/s</span></div>
    ${ROWS.slice(0, 2).map(r => `<div style="margin:10px 0"><div style="display:flex;justify-content:space-between" class="small"><span class="semi" style="max-width:210px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis">${r.n}</span><span>${r.p}%</span></div><div class="bar" style="margin-top:5px"><i style="width:${r.p}%"></i></div></div>`).join('')}
    <div style="display:flex;gap:8px;margin-top:14px"><span class="pill" style="flex:1;justify-content:center">Pause all</span><span class="pill pri" style="flex:1;justify-content:center">Open</span></div></div>
</div>
<div class="label">Option H · Bento dashboard + tray popover</div>`;

// ---------- AB: A's floating sidebar + B's floating cards, with speed + network tiles and a graph ----------
const AB = () => `
<div class="glass" style="position:absolute;left:24px;top:24px;bottom:34px;width:240px;padding:16px 12px;display:flex;flex-direction:column">
  <div style="display:flex;align-items:center;gap:10px;padding:2px 6px 14px">${tile('down', '#0a84ff', 28)}<b style="font-size:14px">Fast Download Manager</b></div>
  <div class="pill" style="width:100%;color:var(--sec);font-weight:400;margin-bottom:14px">${ic('search', 15)} Search</div>
  <div class="sec small semi" style="padding:0 8px 6px">Library</div>
  ${NAV.map((n, i) => `<div style="display:flex;align-items:center;gap:10px;height:32px;padding:0 8px;border-radius:9px;${i == 0 ? 'background:var(--fill)' : ''}">${tile(n[0], n[1])}<span>${n[2]}</span><span class="sec small" style="margin-left:auto">${n[3] || ''}</span></div>`).join('')}
  <div class="sec small semi" style="padding:14px 8px 6px">Categories</div>
  ${CATS.map(n => `<div style="display:flex;align-items:center;gap:10px;height:32px;padding:0 8px">${tile(n[0], n[1])}<span>${n[2]}</span></div>`).join('')}
  <div style="margin-top:auto;padding:0 8px"><div style="display:flex;align-items:center;gap:10px;height:32px">${tile('gear', '#8e8e93')}<span>Settings</span></div></div>
</div>
<div style="position:absolute;left:290px;right:24px;top:24px;display:flex;align-items:center;gap:12px">
  <div class="title">All Downloads</div><span class="sec small">26 items · 2 downloading</span><span style="flex:1"></span>
  <div class="glass" style="border-radius:20px;padding:5px;display:flex;gap:2px"><span class="ibtn">${ic(dark ? 'moon' : 'sun', 17)}</span><span class="ibtn on">${ic('list', 17)}</span><span class="ibtn">${ic('play', 15)}</span><span class="ibtn">${ic('pause', 15)}</span></div>
  <span class="pill pri" style="height:36px;padding:0 18px">${ic('plus', 14, 2.4)} New Download</span>
</div>
<div style="position:absolute;left:290px;right:24px;top:84px;display:grid;grid-template-columns:1.35fr 1fr;gap:16px;height:210px">
  <div class="glass" style="padding:18px 20px;border-radius:22px;position:relative;overflow:hidden">
    <div style="display:flex;align-items:center;gap:10px"><span class="sec small semi">COMBINED SPEED</span><span class="chip"><span class="flow">›››</span> Boosting</span><span style="flex:1"></span><span class="small sec">last 60 s</span></div>
    <div style="font-size:46px;font-weight:700;letter-spacing:-1.5px;margin-top:2px">14.2 <span class="sec" style="font-size:15px;font-weight:400;letter-spacing:0">MB/s</span><span class="small" style="color:#30d158;margin-left:10px;letter-spacing:0">▲ 38% faster than Wi-Fi alone</span></div>
    <svg viewBox="0 0 560 78" style="position:absolute;left:20px;right:20px;bottom:12px;width:calc(100% - 40px);height:78px" preserveAspectRatio="none">
      <path d="M0 62 L40 54 L80 58 L120 44 L160 50 L200 34 L240 40 L280 26 L320 32 L360 20 L400 28 L440 14 L480 22 L520 10 L560 16 L560 78 L0 78z" fill="rgba(10,132,255,.16)"/>
      <path d="M0 62 L40 54 L80 58 L120 44 L160 50 L200 34 L240 40 L280 26 L320 32 L360 20 L400 28 L440 14 L480 22 L520 10 L560 16" fill="none" stroke="#0a84ff" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" vector-effect="non-scaling-stroke"/>
      <path d="M0 72 L40 68 L80 70 L120 62 L160 64 L200 56 L240 60 L280 50 L320 54 L360 46 L400 52 L440 42 L480 48 L520 40 L560 44" fill="none" stroke="#30d158" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" vector-effect="non-scaling-stroke"/>
    </svg>
  </div>
  <div style="display:grid;grid-template-rows:1fr 1fr;gap:16px">
    <div class="glass" style="padding:14px 16px;border-radius:20px;display:flex;align-items:center;gap:12px">${tile('wifi', '#0a84ff', 36)}<div style="flex:1"><div style="display:flex;justify-content:space-between"><span class="semi">Wi-Fi</span><b>8.1 MB/s</b></div><div class="small sec">Airtel_Siddhants Artwork · 106.213.85.87</div><div class="bar" style="margin-top:7px"><i style="width:57%"></i></div></div></div>
    <div class="glass" style="padding:14px 16px;border-radius:20px;display:flex;align-items:center;gap:12px">${tile('phone', '#30d158', 36)}<div style="flex:1"><div style="display:flex;justify-content:space-between"><span class="semi">iPhone · USB</span><b>6.1 MB/s</b></div><div class="small sec">Personal Hotspot · 47.11.2.113</div><div class="bar" style="margin-top:7px"><i style="width:43%;background:#30d158"></i></div></div></div>
  </div>
</div>
<div style="position:absolute;left:290px;right:24px;top:314px;display:grid;grid-template-columns:1fr 1fr;gap:16px">
${ROWS.slice(0, 2).map(r => `<div class="glass" style="padding:16px;border-radius:20px"><div style="display:flex;gap:12px;align-items:center"><div class="badge" style="background:${r.c}33;color:${r.c}">${r.ext}</div><div style="flex:1;min-width:0"><div class="semi" style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${r.n}</div><div class="sec small">${r.sub}</div></div><span class="ibtn">${ic('pause', 16)}</span></div><div class="bar" style="margin:14px 0 8px;height:7px"><i style="width:${r.p}%"></i></div><div style="display:flex;justify-content:space-between;align-items:center"><span class="semi">${r.p}%</span>${r.combo ? '<span class="chip"><span class="flow">›››</span> Combined</span>' : ''}</div></div>`).join('')}
</div>
<div class="glass" style="position:absolute;left:290px;right:24px;top:452px;border-radius:20px"><div style="padding:4px 0">${ROWS.slice(2).map(r => rowHtml(r, { pad: 11 })).join('')}</div></div>
<div class="label">Option A+B · Floating sidebar + floating cards, with combined-speed graph and network tiles</div>`;

// ---------- AH: A (floating sidebar + capsule toolbar + list) + H's floating cards ----------
const AH = () => `
<div class="glass" style="position:absolute;left:24px;top:24px;bottom:34px;width:250px;padding:16px 12px;display:flex;flex-direction:column">
  <div style="display:flex;align-items:center;gap:10px;padding:2px 6px 14px">${tile('down', '#0a84ff', 28)}<b style="font-size:14px">Fast Download Manager</b></div>
  <div class="pill" style="width:100%;color:var(--sec);font-weight:400;margin-bottom:14px">${ic('search', 15)} Search</div>
  <div class="sec small semi" style="padding:0 8px 6px">Library</div>
  ${NAV.map((n, i) => `<div style="display:flex;align-items:center;gap:10px;height:32px;padding:0 8px;border-radius:9px;${i == 0 ? 'background:var(--fill)' : ''}">${tile(n[0], n[1])}<span>${n[2]}</span><span class="sec small" style="margin-left:auto">${n[3] || ''}</span></div>`).join('')}
  <div class="sec small semi" style="padding:14px 8px 6px">Categories</div>
  ${CATS.map(n => `<div style="display:flex;align-items:center;gap:10px;height:32px;padding:0 8px">${tile(n[0], n[1])}<span>${n[2]}</span></div>`).join('')}
  <div style="margin-top:auto;padding:0 8px"><div class="semi">↓ 14.2 MB/s</div><div class="sec small" style="margin:2px 0 10px">Wi-Fi 8.1 · iPhone 6.1 MB/s</div>
  <div style="display:flex;align-items:center;gap:10px;height:32px">${tile('gear', '#8e8e93')}<span>Settings</span></div></div>
</div>
<div style="position:absolute;left:300px;right:24px;top:24px;display:flex;align-items:flex-start;justify-content:space-between">
  <div><div class="title">All Downloads</div><div class="sec small" style="margin-top:2px">26 items · 2 downloading</div></div>
  <div style="display:flex;gap:12px;align-items:center"><div class="glass" style="border-radius:20px;padding:5px;display:flex;gap:2px"><span class="ibtn">${ic(dark ? 'moon' : 'sun', 17)}</span><span class="ibtn on">${ic('list', 17)}</span><span class="ibtn">${ic('play', 15)}</span><span class="ibtn">${ic('pause', 15)}</span></div><span class="pill pri" style="height:40px;padding:0 20px">${ic('plus', 14, 2.4)} New Download</span></div>
</div>
<div style="position:absolute;left:300px;right:24px;top:96px;display:grid;grid-template-columns:1.25fr 1fr;gap:16px">
  <div class="glass" style="padding:18px 20px;height:196px">
    <div style="display:flex;align-items:center;gap:10px"><span class="sec small semi">COMBINED SPEED</span><span class="chip"><span class="flow">›››</span> Boosting</span></div>
    <div style="font-size:50px;font-weight:700;letter-spacing:-2px;margin:2px 0">14.2 <span class="sec" style="font-size:16px;font-weight:400;letter-spacing:0">MB/s</span></div>
    <svg width="100%" height="62" viewBox="0 0 400 62" preserveAspectRatio="none"><path d="M0 50 L40 40 L80 46 L120 28 L160 34 L200 16 L240 26 L280 10 L320 20 L360 6 L400 12 L400 62 L0 62z" fill="rgba(10,132,255,.16)"/><path d="M0 50 L40 40 L80 46 L120 28 L160 34 L200 16 L240 26 L280 10 L320 20 L360 6 L400 12" fill="none" stroke="#0a84ff" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" vector-effect="non-scaling-stroke"/></svg>
  </div>
  <div class="glass" style="padding:18px 20px;height:196px"><div class="sec small semi">NETWORKS</div>
    <div style="display:flex;align-items:center;gap:10px;margin-top:16px">${tile('wifi', '#0a84ff', 32)}<div style="flex:1"><div class="semi">Wi-Fi</div><div class="bar" style="margin-top:6px"><i style="width:57%"></i></div></div><b>8.1</b><span class="sec small">MB/s</span></div>
    <div style="display:flex;align-items:center;gap:10px;margin-top:20px">${tile('phone', '#30d158', 32)}<div style="flex:1"><div class="semi">iPhone (USB)</div><div class="bar" style="margin-top:6px"><i style="width:43%;background:#30d158"></i></div></div><b>6.1</b><span class="sec small">MB/s</span></div>
    <div class="small sec" style="margin-top:16px">Two separate internet connections: speeds add up.</div></div>
  <div class="glass" style="padding:18px;grid-column:span 2;display:flex;gap:16px;align-items:center">
    <div class="badge" style="background:#af52de33;color:#af52de;width:56px;height:56px;font-size:12px">MP4</div>
    <div style="flex:1"><div class="semi" style="font-size:15px">Big Buck Bunny 60fps 4K.mp4 <span class="chip" style="margin-left:6px"><span class="flow">›››</span> Combined</span></div><div class="bar" style="height:8px;margin:10px 0 6px"><i style="width:62%"></i></div><div class="sec small">1.4 GB of 2.3 GB · 14.2 MB/s · 1 min left</div></div>
    <div style="font-size:34px;font-weight:700;letter-spacing:-1px">62%</div><span class="ibtn" style="background:var(--fill)">${ic('pause', 16)}</span></div>
</div>
<div style="position:absolute;left:300px;right:24px;top:424px">${ROWS.slice(1).map(r => rowHtml(r, { pad: 12 })).join('')}</div>
<div class="label">Option A + H · Floating sidebar and toolbar, with H's floating speed, network and active-download cards</div>`;

const OPTS = process.argv[2] === 'ah' ? { 'AH-final': AH } : process.argv[2] === 'ab' ? { 'AB-combined': AB } : process.argv[2] === 'more'
  ? { 'E-command-bar': E, 'F-icon-rail': F, 'G-ring-cards': G, 'H-bento': H }
  : { 'A-floating-sidebar': A, 'B-top-dock': B, 'C-mini-bar': C, 'D-bottom-dock': D };
const edge = ['C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', 'C:/Program Files/Microsoft/Edge/Application/msedge.exe'].find(fs.existsSync);
fs.mkdirSync(out, { recursive: true });
for (const [name, fn] of Object.entries(OPTS)) {
  for (const th of ['dark', 'light']) {
    dark = th === 'dark';
    const html = `<!doctype html><meta charset="utf-8"><style>${css(dark)}</style><body>${fn()}</body>`;
    const hp = path.join(out, `_${name}-${th}.html`);
    fs.writeFileSync(hp, html);
    const png = path.join(out, `${name}-${th}.png`);
    cp.spawnSync(edge, ['--headless=new', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1.5', '--window-size=1400,900', `--screenshot=${png}`, pathToFileURL(hp).href], { stdio: 'ignore', timeout: 60000 });
    fs.unlinkSync(hp);
    console.log(fs.existsSync(png) ? 'ok ' + png : 'FAILED ' + png);
  }
}
