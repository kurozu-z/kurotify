'use strict';

const hasMotion = () => document.documentElement.classList.contains('motion');

// Wipe from one screen to the next in a travelling bank of equalizer bars.
let previousShot = 0;
function revealShot(previous, next, index) {
  const reverse = index < previousShot;
  previousShot = index;
  const screen = previous.parentElement;
  screen.querySelector('.outgoing')?.remove();
  previous.getAnimations?.().forEach(animation => animation.finish());
  previous.className = 'outgoing';
  previous.alt = '';
  screen.prepend(next);
  if (!hasMotion() || !next.animate) {
    previous.remove();
    return;
  }
  const bands = 40;
  function shape(time) {
    const points = ['0% 100%'];
    for (let i = 0; i < bands; i++) {
      const phase = (reverse ? bands - 1 - i : i) / bands;
      const delay = .32 * phase + .03 * Math.sin(i * 1.61) + .03;
      const t = Math.max(0, Math.min(1, (time - delay) / .62));
      const y = (100 * (1 - t * t * (3 - 2 * t))).toFixed(2) + '%';
      points.push(i * 100 / bands + '% ' + y, (i + 1) * 100 / bands + '% ' + y);
    }
    return 'polygon(' + points.join(',') + ',100% 100%)';
  }
  const frames = Array.from({ length: 17 }, (_, i) => ({clipPath: shape(i / 16)}));
  const wipe = next.animate(frames, {duration: 440, easing: 'cubic-bezier(.22,1,.36,1)'});
  wipe.onfinish = wipe.oncancel = () => previous.remove();
}

function setupMix() {
  const section = $('.mix');
  const stage = $('.mix-stage');
  const decks = [...section.querySelectorAll('.deck')];
  const modes = section.querySelectorAll('.mix-options button');
  const notes = section.querySelectorAll('.mix-note p');
  const canvas = section.querySelector('canvas');
  const ctx = canvas.getContext('2d');
  const slider = section.querySelector('input');
  const replay = section.querySelector('.replay');
  const examples = [
    ['Afterglow', '120 BPM · 7A', 'afterglow'],
    ['Late Shift', '119 BPM · 8A', 'towers'],
    ['Poppy', '118 BPM · 11B', 'ember'],
    ['Far Away', '87 BPM · 5A', 'hills'],
    ['Last Ferry', '76 BPM · 4A', 'ferry']
  ];
  const cover = decks[1].querySelector('img');
  const palette = getComputedStyle(section);
  const colors = ['--a','--b'].map(name => palette.getPropertyValue(name).trim());
  let mode = 0;
  let progress = .4;
  let frame;
  let scrollFrame;
  const bound = value => Math.max(0, Math.min(1, value));
  const smooth = t => t * t * (3 - 2 * t);

  // These are visual envelopes, not playback DSP. The app chooses the style itself.
  function levels(t) {
    const u = smooth(bound(t));
    if (mode === 1) return [1 - smooth(bound((t - .36) / .3)), smooth(bound((t - .29) / .3))];
    if (mode === 2) return [1 - smooth(bound(t / .57)), smooth(bound((t - .43) / .57))];
    if (mode === 3) return [1 - u + Math.sin(t * 10 * Math.PI) * u * (1 - u) * .65, u];
    if (mode === 4) return [Math.sqrt(1 - u), u * u];
    return [Math.cos(u * Math.PI / 2), Math.sin(u * Math.PI / 2)];
  }

  function draw(t) {
    const w = canvas.width, h = canvas.height;
    if (!ctx || !w || !h) return;
    ctx.clearRect(0, 0, w, h);
    ctx.lineCap = 'butt';
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = '#ffffff19';
    ctx.beginPath();
    for (let i = 0; i <= 16; i++) {
      const x = i * w / 16;
      ctx.moveTo(x, h * .1); ctx.lineTo(x, h * .9);
    }
    ctx.stroke();
    const count = Math.max(64, Math.round(w / 10));
    for (let channel = 0; channel < 2; channel++) {
      const baseline = h * (channel ? .68 : .32);

      ctx.strokeStyle = colors[channel];
      ctx.lineWidth = w / count * .57;
      for (let i = 0; i < count; i++) {
        const pos = (i + .5) / count;
        const envelope = levels(pos)[channel];
        const phase = (pos + t * .115) * (channel ? 21 : 19);
        const pulse = Math.pow(Math.cos(phase * Math.PI), 8);
        const noise = Math.sin(phase * 13 + channel) * Math.cos(phase * 3.7);
        const amplitude = (.48 + .38 * pulse + .26 * noise) * (.15 + envelope * .85);
        const x = pos * w;
        const size = Math.max(1,h * .23 * amplitude);
        ctx.globalAlpha = (.35 + envelope * .6) * (.44 + .56 * Math.exp(-Math.abs(pos - t) * 4));
        ctx.beginPath(); ctx.moveTo(x,baseline - size); ctx.lineTo(x,baseline + size); ctx.stroke();
      }
      // The two levels share the same vertical scale.
      ctx.lineWidth = 3.5;
      ctx.globalAlpha = .9;
      const y = p => h * (.81 - .62 * levels(p)[channel]);
      ctx.beginPath();
      for (let i = 0; i <= 160; i++) {
        const v = i / 160;
        ctx.lineTo(v * w, y(v));
      }
      ctx.stroke();
      ctx.fillStyle = colors[channel];
      ctx.beginPath(); ctx.arc(t * w, y(t), 7, 0, Math.PI * 2); ctx.fill();
    }
    ctx.globalAlpha = 1;
  }
  function render(value) {
    progress = bound(value);
    const gains = levels(progress);
    decks.forEach((deck,i) => {
      deck.style.setProperty('--size', .92 + gains[i] * .08);
      deck.style.setProperty('--dim', (1 - gains[i]) * .38);
    });
    stage.style.setProperty('--cue', progress * canvas.width / 2 + 'px');
    slider.value = Math.round(progress * 1000);
    slider.setAttribute('aria-valuetext', Math.round(progress * 100) + '%');
    draw(progress);
  }
  function stop() {
    cancelAnimationFrame(frame);
    cancelAnimationFrame(scrollFrame);
  }
  function preview() {
    stop();
    if (!hasMotion()) return render(.46);
    const start = performance.now();
    function tick(now) {
      const t = bound((now - start) / 4200);
      render(t);
      if (t < 1 && hasMotion()) frame = requestAnimationFrame(tick);
    }
    frame = requestAnimationFrame(tick);
  }
  modes.forEach((button, i) => button.addEventListener('click', () => {
    mode = i;
    modes.forEach((item,j) => {
      item.setAttribute('aria-pressed', String(i === j));
      notes[j].hidden = i !== j;
    });
    const [title, detail, art] = examples[i];
    decks[1].querySelector('small').textContent = detail;
    decks[1].querySelector('strong').textContent = title;
    const src = 'media/' + art + '.jpg';
    if (cover.getAttribute('src') !== src) {
      cover.src = src;
      if (hasMotion() && cover.animate) {
        cover.getAnimations().forEach(animation => animation.cancel());
        cover.animate([{opacity: .25, transform: 'translateX(8px)'},{opacity: 1, transform: 'none'}],
          {duration: 320, easing: 'cubic-bezier(.22,1,.36,1)'});
      }
    }
    preview();
  }));
  replay.addEventListener('click', preview);
  slider.addEventListener('input', () => { stop(); render(slider.valueAsNumber / 1000); });
  function resize() {
    canvas.width = Math.round(canvas.clientWidth * 2);
    canvas.height = Math.round(canvas.clientHeight * 2);
    render(progress);
  }
  if ('ResizeObserver' in window) new ResizeObserver(resize).observe(canvas);
  resize();
  bindScrollProgress(section, target => {
    stop();
    const from = progress;
    const start = performance.now();
    function scrub(now) {
      const time = bound((now - start) / 160);
      render(target + (from - target) * (1 - time) ** 3);
      if (time < 1 && hasMotion()) scrollFrame = requestAnimationFrame(scrub);
    }
    scrub(start);
  });
}

setupMix();
