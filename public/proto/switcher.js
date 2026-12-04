// PROTOTYPE SWITCHER — throwaway. Floating bar + ←/→ keys cycle the dealt directions.
// "M" (or the pause button) freezes every animation so the static composition can be compared.
(function () {
    const files = [
        ['flat', 'Flat', 'True-black base · accent on data only'],
        ['flat-spring', 'Flat · Spring', 'Magnetic buttons · rubber press · counters'],
        ['flat-spring-pro', 'Flat · Spring Deluxe', 'Vinyl mark · now playing immersion · highlights'],
        ['flat-ink', 'Flat · Ink', 'Fill sweeps · sliding tabs · ripple'],
        ['flat-cinematic', 'Flat · Cinematic', 'Big stage · scroll reveals · cover crossfade'],
        ['flat-mosaic', 'Flat · Mosaic', 'Art wall · hover overlays · crossfade'],
        ['terminal', 'Data terminal', '1px accent selection · tabular figures'],
        ['framed', 'Framed sheet', 'Tinted chrome frame · white work sheet'],
    ];
    const here = (document.body.dataset.variant || 'flat').toLowerCase();
    const idx = Math.max(0, files.findIndex((f) => f[0] === here));
    const [key, name, desc] = files[idx];

    const bar = document.createElement('div');
    bar.id = 'proto-switcher';
    bar.innerHTML = `
      <button data-go="-1" aria-label="Previous direction">←</button>
      <span class="proto-label"><b>${name}</b><i>${desc}</i></span>
      <button data-go="1" aria-label="Next direction">→</button>
      <span class="proto-sep"></span>
      <button data-motion aria-pressed="false" aria-label="Freeze motion" title="Freeze motion (M)">
        <svg width="13" height="13" viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/></svg>
      </button>`;
    const style = document.createElement('style');
    style.textContent = `
      #proto-switcher{position:fixed;left:50%;bottom:96px;transform:translateX(-50%);z-index:99999;
        display:flex;align-items:center;gap:6px;padding:6px;border-radius:999px;
        background:#0b0b0e;color:#f4f4f5;border:1px solid #ffffff22;
        box-shadow:0 14px 40px #000000aa;font:12px/1.2 'Inter',system-ui,sans-serif;
        letter-spacing:.01em;user-select:none}
      #proto-switcher button{all:unset;cursor:pointer;width:34px;height:34px;border-radius:50%;
        display:grid;place-items:center;font-size:16px;color:#f4f4f5}
      #proto-switcher button:hover{background:#ffffff1a}
      #proto-switcher button[aria-pressed="true"]{background:#ffffff26}
      #proto-switcher .proto-label{display:flex;flex-direction:column;align-items:center;min-width:196px;line-height:1.25}
      #proto-switcher b{font-weight:600;font-size:12.5px}
      #proto-switcher i{font-style:normal;font-size:10.5px;color:#a1a1aa}
      #proto-switcher .proto-sep{width:1px;height:20px;background:#ffffff1f;margin:0 2px}
      body.motion-off *,body.motion-off *::before,body.motion-off *::after{animation-play-state:paused !important}
      body.motion-off .reveal{animation:none !important;opacity:1 !important;transform:none !important}
      @media (max-width:820px){#proto-switcher{bottom:78px}#proto-switcher .proto-label{min-width:150px}}`;
    document.head.appendChild(style);
    document.body.appendChild(bar);

    function go(dir) {
        const next = files[(idx + dir + files.length) % files.length][0];
        location.href = next + '.html';
    }
    bar.addEventListener('click', (e) => {
        const b = e.target.closest('button[data-go]');
        if (b) go(Number(b.dataset.go));
        const m = e.target.closest('button[data-motion]');
        if (m) toggleMotion(m);
    });
    function toggleMotion(btn) {
        const off = document.body.classList.toggle('motion-off');
        const b = btn || bar.querySelector('[data-motion]');
        b.setAttribute('aria-pressed', String(off));
        b.style.background = off ? '#ffffff26' : '';
        b.innerHTML = off
            ? '<svg width="13" height="13" viewBox="0 0 24 24" fill="currentColor"><path d="M7 4v16l13-8z"/></svg>'
            : '<svg width="13" height="13" viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="5" width="4" height="14" rx="1"/></svg>';
    }
    window.addEventListener('keydown', (e) => {
        const t = e.target;
        if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)) return;
        if (e.key === 'ArrowLeft') go(-1);
        if (e.key === 'ArrowRight') go(1);
        if (e.key === 'm' || e.key === 'M') toggleMotion();
    });
    void key;
})();
