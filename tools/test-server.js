// Local HTTP server used to test the download engine.
//   node tools/test-server.js [port]
// /big.bin        48 MiB, supports ranges
// /norange.bin    6 MiB, ignores Range (200 only)
// /named          Content-Disposition: attachment; filename="report final.pdf"
// /slow.bin       8 MiB, ranges, throttled to ~2 MiB/s per connection
// /flaky.bin      16 MiB, ranges, every 3rd response is cut off half-way
// /limited.bin    12 MiB, ranges, at most 2 parallel connections (others get 503)
// /versioned.bin  ranges, throttled; content depends on /version?v=1|2 (10 / 11 MiB)
// /stall-once.bin 6 MiB, the first response stalls half-way (recovers on retry)
// /hang.bin       6 MiB, stalls mid-body, then never answers again
const http = require('http');
const crypto = require('crypto');
const port = +process.argv[2] || 8765;
function data(size, seed) {
  const b = Buffer.alloc(size);
  let x = seed >>> 0;
  for (let i = 0; i < size; i += 4) { x ^= x << 13; x ^= x >>> 17; x ^= x << 5; x >>>= 0; b.writeUInt32LE(x, i); }
  return b;
}
const files = {
  '/big.bin': data(48 << 20, 1), '/norange.bin': data(6 << 20, 2), '/named': data(3 << 20, 3),
  '/slow.bin': data(8 << 20, 4), '/flaky.bin': data(16 << 20, 5), '/limited.bin': data(12 << 20, 6),
  '/stall-once.bin': data(6 << 20, 9), '/hang.bin': data(6 << 20, 10),
};
const versions = { 1: data(10 << 20, 7), 2: data(11 << 20, 8) };
let version = 1;
for (const [k, v] of Object.entries(files)) console.log(k, crypto.createHash('sha256').update(v).digest('hex'));
const peers = new Set();
let flakyCount = 0, reqs = 0, limitedActive = 0, stalledOnce = false, hangCount = 0;
function throttle(req, res, body, chunk, ms) {
  let off = 0;
  const t = setInterval(() => {
    if (res.destroyed) { clearInterval(t); return; }
    const n = Math.min(chunk, body.length - off);
    res.write(body.subarray(off, off + n)); off += n;
    if (off >= body.length) { clearInterval(t); res.end(); }
  }, ms);
  req.on('close', () => clearInterval(t));
  return t;
}
http.createServer((req, res) => {
  reqs++;
  const [path, query] = req.url.split('?');
  if (path === '/stats') { res.end(JSON.stringify({ reqs })); return; }
  if (path === '/peers') { res.end(JSON.stringify([...peers])); return; }
  if (path === '/peers-reset') { peers.clear(); res.end('ok'); return; }
  if (path === '/big.bin') peers.add(req.socket.remoteAddress);
  if (path === '/version') { version = +(new URLSearchParams(query).get('v')) || 1; res.end('v' + version); return; }
  if (path === '/hang.bin' && ++hangCount > 1) return; // never answer after the first request
  const buf = path === '/versioned.bin' ? versions[version] : files[path];
  if (!buf) { res.writeHead(404); res.end(); return; }
  if (path === '/limited.bin') {
    if (limitedActive >= 2) { res.writeHead(503, { 'Retry-After': '1' }); res.end(); return; }
    limitedActive++;
    let released = false;
    const rel = () => { if (!released) { released = true; limitedActive--; } };
    res.on('close', rel); res.on('finish', rel);
  }
  const headers = { 'Content-Type': 'application/octet-stream' };
  if (path === '/named') headers['Content-Disposition'] = 'attachment; filename="report final.pdf"';
  let start = 0, end = buf.length - 1, status = 200;
  const m = /bytes=(\d+)-(\d*)/.exec(req.headers.range || '');
  if (m && path !== '/norange.bin') {
    start = +m[1]; end = m[2] ? Math.min(+m[2], buf.length - 1) : buf.length - 1; status = 206;
    if (start >= buf.length) { res.writeHead(416, { 'Content-Range': `bytes */${buf.length}` }); res.end(); return; }
    headers['Content-Range'] = `bytes ${start}-${end}/${buf.length}`;
  }
  if (path !== '/norange.bin') headers['Accept-Ranges'] = 'bytes';
  headers['Content-Length'] = end - start + 1;
  res.writeHead(status, headers);
  const body = buf.subarray(start, end + 1);
  if (path === '/hang.bin') { res.write(body.subarray(0, 1 << 20)); return; } // stall mid-body
  if (path === '/stall-once.bin' && !stalledOnce) {
    stalledOnce = true;
    res.write(body.subarray(0, body.length >> 1)); // then go silent forever
    return;
  }
  if (path === '/slow.bin') return void throttle(req, res, body, 64 << 10, 31);
  if (path === '/versioned.bin') return void throttle(req, res, body, 64 << 10, 40);
  if (path === '/limited.bin') return void throttle(req, res, body, 128 << 10, 20);
  if (path === '/flaky.bin' && (++flakyCount % 3 === 0) && body.length > 1 << 20) {
    res.write(body.subarray(0, body.length >> 1), () => res.destroy());
    return;
  }
  res.end(body);
}).listen(port, '127.0.0.1', () => console.log('listening on', port));
