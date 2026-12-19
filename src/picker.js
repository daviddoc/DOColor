/* DOColor · lupa de pantalla.
   Recibe una imagen (captura de la pantalla) y deja elegir un píxel con zoom, cuadrícula y teclado.
   Devuelve el HEX elegido o null si se cancela.
   Con varias pantallas (multi) cada ventana oculta su lupa mientras el puntero está en otra. */
function runLoupe(bitmap, host, multi = false) {
  return new Promise(resolve => {
    const W = bitmap.width, H = bitmap.height;
    const src = document.createElement('canvas'); src.width = W; src.height = H;
    const sctx = src.getContext('2d', { willReadFrequently: true });
    sctx.drawImage(bitmap, 0, 0);
    const bg = el('canvas', { class: 'lp-bg' }); bg.width = W; bg.height = H;
    bg.getContext('2d').drawImage(src, 0, 0);
    const SIZE = 176, dpr = window.devicePixelRatio || 1;
    const lens = el('canvas', { class: 'lp-lens' });
    lens.width = SIZE * dpr; lens.height = SIZE * dpr;
    lens.style.width = lens.style.height = SIZE + 'px';
    const hx = el('div', { class: 'lp-hex' }), rgb = el('div', { class: 'lp-sub' }), pos = el('div', { class: 'lp-sub' });
    const info = el('div', { class: 'lp-info' }, [hx, rgb, pos]);
    const box = el('div', { class: 'lp-box' }, [lens, info]);
    const ring = el('div', { class: 'lp-ring' });
    const hint = el('div', { class: 'lp-hint', text: 'Clic o Intro: elegir · Flechas: 1 píxel (con Mayús, 10) · Rueda: zoom · Esc: cancelar' });
    host.replaceChildren(bg, ring, box, hint); host.hidden = false;
    const show = v => { const d = v ? '' : 'none'; ring.style.display = box.style.display = hint.style.display = d; };
    if (multi) show(false);
    const ch = multi && typeof BroadcastChannel !== 'undefined' ? new BroadcastChannel('docolor-lupa') : null, me = Math.random().toString(36).slice(2);
    if (ch) ch.onmessage = m => { if (m.data && m.data !== me) show(false); };
    let N = 15, px = Math.floor(W / 2), py = Math.floor(H / 2), cur = '#000000';

    const fit = () => {
      const vw = host.clientWidth, vh = host.clientHeight, s = Math.min(vw / W, vh / H);
      return { x: (vw - W * s) / 2, y: (vh - H * s) / 2, s };
    };
    function draw() {
      const f = fit();
      bg.style.cssText = `left:${f.x}px;top:${f.y}px;width:${W * f.s}px;height:${H * f.s}px`;
      const ctx = lens.getContext('2d'), L = lens.width, half = (N - 1) / 2, cell = L / N;
      ctx.imageSmoothingEnabled = false; ctx.fillStyle = '#111'; ctx.fillRect(0, 0, L, L);
      ctx.drawImage(src, px - half, py - half, N, N, 0, 0, L, L);
      if (cell >= 7 * dpr) {
        ctx.fillStyle = 'rgba(0,0,0,.28)';
        for (let i = 1; i < N; i++) { ctx.fillRect(Math.round(i * cell), 0, 1, L); ctx.fillRect(0, Math.round(i * cell), L, 1); }
      }
      const c0 = half * cell;
      ctx.lineWidth = 3 * dpr; ctx.strokeStyle = '#000'; ctx.strokeRect(c0, c0, cell, cell);
      ctx.lineWidth = 1.5 * dpr; ctx.strokeStyle = '#fff'; ctx.strokeRect(c0, c0, cell, cell);
      const d = sctx.getImageData(px, py, 1, 1).data;
      cur = '#' + [d[0], d[1], d[2]].map(v => v.toString(16).padStart(2, '0')).join('');
      const col = parseColor(cur);
      info.style.background = cur; info.style.color = onColor(col);
      hx.textContent = cur; rgb.textContent = `rgb(${d[0]} ${d[1]} ${d[2]})`; pos.textContent = `x ${px}, y ${py} · zoom ${N}×${N}`;
      const cx = f.x + (px + 0.5) * f.s, cy = f.y + (py + 0.5) * f.s, vw = host.clientWidth, vh = host.clientHeight;
      ring.style.left = cx + 'px'; ring.style.top = cy + 'px';
      const bh = box.offsetHeight || SIZE + 76;
      box.style.left = (cx + 24 + SIZE > vw ? cx - 24 - SIZE : cx + 24) + 'px';
      box.style.top = (cy + 24 + bh > vh ? cy - 24 - bh : cy + 24) + 'px';
    }
    const toPix = e => {
      const r = host.getBoundingClientRect(), f = fit();
      px = clamp(Math.floor((e.clientX - r.left - f.x) / f.s), 0, W - 1);
      py = clamp(Math.floor((e.clientY - r.top - f.y) / f.s), 0, H - 1);
    };
    const finish = v => {
      if (ch) ch.close();
      host.removeEventListener('pointermove', onMove); host.removeEventListener('pointerdown', onDown); host.removeEventListener('pointerleave', onLeave);
      host.removeEventListener('contextmenu', onCtx); host.removeEventListener('wheel', onWheel);
      window.removeEventListener('keydown', onKey, true); window.removeEventListener('resize', draw);
      host.hidden = true; host.replaceChildren(); resolve(v);
    };
    const onMove = e => { if (multi) { show(true); if (ch) ch.postMessage(me); } toPix(e); draw(); };
    const onLeave = () => { if (multi) show(false); };
    const onDown = e => { if (e.button === 0) { toPix(e); draw(); finish(cur); } };
    const onCtx = e => { e.preventDefault(); finish(null); };
    const onWheel = e => { e.preventDefault(); N = clamp(N + (e.deltaY < 0 ? -2 : 2), 5, 45); draw(); };
    const onKey = e => {
      const k = e.key, st = e.shiftKey ? 10 : 1;
      if (k === 'Escape') { e.preventDefault(); finish(null); }
      else if (k === 'Enter' || k === ' ') { e.preventDefault(); finish(cur); }
      else if (k.startsWith('Arrow')) {
        e.preventDefault();
        if (k === 'ArrowLeft') px -= st; if (k === 'ArrowRight') px += st;
        if (k === 'ArrowUp') py -= st; if (k === 'ArrowDown') py += st;
        if (multi) { show(true); if (ch) ch.postMessage(me); }
        px = clamp(px, 0, W - 1); py = clamp(py, 0, H - 1); draw();
      } else if (k === '+' || k === '=') { N = clamp(N - 2, 5, 45); draw(); }
      else if (k === '-') { N = clamp(N + 2, 5, 45); draw(); }
    };
    host.addEventListener('pointermove', onMove); host.addEventListener('pointerdown', onDown); host.addEventListener('pointerleave', onLeave);
    host.addEventListener('contextmenu', onCtx); host.addEventListener('wheel', onWheel, { passive: false });
    window.addEventListener('keydown', onKey, true); window.addEventListener('resize', draw);
    draw();
  });
}

/* Captura de pantalla desde el navegador (cuando no hay app de escritorio) */
async function captureWeb() {
  const stream = await navigator.mediaDevices.getDisplayMedia({ video: true, audio: false });
  const v = document.createElement('video'); v.srcObject = stream; v.muted = true;
  await v.play(); await new Promise(r => setTimeout(r, 300));
  const bmp = await createImageBitmap(v);
  stream.getTracks().forEach(t => t.stop());
  return bmp;
}
