// PROTOTYPE PLAYER — throwaway shared engine for the flat motion variants.
// Wires [data-play] [data-prev] [data-next] [data-row] [data-addq], paints [data-art] [data-title]
// [data-sub] [data-fill] [data-cur] [data-dur], ticks progress while playing.
(function () {
    const D = window.__DP, A = window.__dpArt;
    const reduce = window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches;

    const queue = D.queue.slice();
    let qi = 0, playing = false, cur = 0, dur = 0, timer = null;

    const secs = (t) => { const [m, s] = t.split(':').map(Number); return m * 60 + s; };
    const fmt = (s) => { s = Math.max(0, Math.floor(s)); return Math.floor(s / 60) + ':' + String(s % 60).padStart(2, '0'); };
    const artCss = (i) => A(D.albums[i].art);

    function swapArt(el, css) {
        if (reduce || !el.animate) { el.style.cssText = css; return; }
        const a = el.animate([{ opacity: 1 }, { opacity: 0.15 }], { duration: 110, easing: 'ease-out', fill: 'forwards' });
        a.onfinish = () => {
            el.style.cssText = css;
            a.cancel();
            el.animate([{ opacity: 0.15 }, { opacity: 1 }], { duration: 240, easing: 'ease-out' });
        };
    }

    function renderTrack(animate) {
        const t = queue[qi];
        if (!t) return;
        dur = secs(t.time); cur = Math.min(cur, dur);
        document.querySelectorAll('[data-art]').forEach((el) => {
            if (animate) swapArt(el, artCss(t.album)); else el.style.cssText = artCss(t.album);
        });
        document.querySelectorAll('[data-title]').forEach((el) => (el.textContent = t.title));
        document.querySelectorAll('[data-sub]').forEach((el) => (el.textContent = t.artist + ' — ' + D.albums[t.album].title));
        document.querySelectorAll('[data-row]').forEach((el) => el.classList.toggle('on', Number(el.dataset.row) === qi));
        document.querySelectorAll('[data-playrow]').forEach((el) => el.classList.toggle('playing', Number(el.dataset.playrow) === qi));
        window.dispatchEvent(new CustomEvent('proto:track', { detail: { track: t, index: qi } }));
        paint();
    }

    function paint() {
        const p = dur ? cur / dur : 0;
        document.querySelectorAll('[data-fill]').forEach((el) => (el.style.transform = 'scaleX(' + p + ')'));
        document.querySelectorAll('[data-cur]').forEach((el) => (el.textContent = fmt(cur)));
        document.querySelectorAll('[data-dur]').forEach((el) => (el.textContent = fmt(dur)));
    }

    function setPlaying(p) {
        playing = p;
        document.body.classList.toggle('playing', playing);
        if (timer) { clearInterval(timer); timer = null; }
        if (playing) {
            timer = setInterval(() => {
                cur += 0.25;
                if (cur >= dur) { skip(1); return; }
                paint();
            }, 250);
        }
    }

    function skip(d) {
        qi = (qi + d + queue.length) % queue.length;
        cur = 0;
        renderTrack(true);
    }

    function seek(frac) { cur = Math.max(0, Math.min(dur, dur * frac)); paint(); }

    function emitQueue() {
        window.dispatchEvent(new CustomEvent('proto:queue', { detail: queue.slice() }));
    }

    function pushTrack(track, play) {
        queue.push(track);
        emitQueue();
        if (play) {
            qi = queue.length - 1; cur = 0;
            renderTrack(true);
            setPlaying(true);
        }
    }

    document.addEventListener('click', (e) => {
        if (e.target.closest('[data-play]')) { setPlaying(!playing); return; }
        if (e.target.closest('[data-next]')) { skip(1); return; }
        if (e.target.closest('[data-prev]')) { skip(-1); return; }
        const row = e.target.closest('[data-row]');
        if (row) { qi = Number(row.dataset.row); cur = 0; renderTrack(true); setPlaying(true); return; }
        const bar = e.target.closest('.pbar');
        if (bar) { const r = bar.getBoundingClientRect(); seek((e.clientX - r.left) / r.width); }
    });

    window.__proto = {
        setPlaying, skip, seek, pushTrack,
        get qi() { return qi; },
        get playing() { return playing; },
    };

    renderTrack(false);
    setPlaying(true); // start alive so the motion is visible without a first click
})();
