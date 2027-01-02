'use strict';
const $ = selector => document.querySelector(selector);
const langKey = 'kurotify-docs-lang';
const isRu = () => document.documentElement.lang === 'ru';
const local = (en, ru) => isRu() ? ru : en;

function language() {
  const query = new URLSearchParams(location.search).get('lang');
  if (['ru','en'].includes(query)) return query;
  try {
    const saved = localStorage.getItem(langKey);
    if (['ru','en'].includes(saved)) return saved;
  } catch {}
  return navigator.language.startsWith('ru') ? 'ru' : 'en';
}
function setLanguage(lang) {
  document.documentElement.lang = lang;
  try { localStorage.setItem(langKey, lang); } catch {}
  for (const link of document.querySelectorAll('a[href^="index.html"], a[href^="terms.html"], a[href^="privacy.html"]')) {
    const url = new URL(link.href);
    url.searchParams.set('lang',lang);
    link.href = url;
  }
  if ($('.screen')) {
    const description = $('.switches [aria-pressed=true]').dataset[lang];
    $('.screen img').alt = description;
    $('.shot-caption').textContent = description;
    $('.features .more').href = 'https://github.com/kurozu-z/kurotify/' + local('#readme','blob/main/README_RU.md');
    document.title = local('Kurotify — Spotify client for Windows, macOS, Linux and iOS','Kurotify — клиент Spotify для Windows, macOS, Linux и iOS');
  }
}
setLanguage(language());
$('.language').addEventListener('click', () => {
  setLanguage(isRu() ? 'en' : 'ru');
  const url = new URL(location.href);
  url.searchParams.set('lang', document.documentElement.lang);
  try { history.replaceState(null, '', url); } catch {}
});

const menu = $('.menu-toggle');
function showMenu(open) {
  menu.setAttribute('aria-expanded', String(open));
  $('nav').classList.toggle('open', open);
}
menu.addEventListener('click', () => {
  const open = !$('nav').classList.contains('open');
  showMenu(open);
  if (open) $('nav a').focus();
});
document.addEventListener('click', event => {
  if (!menu.contains(event.target)) showMenu(false);
});
document.addEventListener('focusin', event => {
  if (!event.target.closest('.topbar')) showMenu(false);
});
document.addEventListener('keydown', event => {
  if (event.key === 'Escape' && $('nav').classList.contains('open')) {
    showMenu(false);
    menu.focus();
  }
});

function setupAudio() {
  const audio = $('audio');
  const seek = $('.waveform input');
  const play = $('.toggle');
  const wave = $('.waveform');
  const update = () => {
    const now = Number(seek.value);
    const position = now / Number(seek.max);
    wave.style.setProperty('--pos', position * 100 + '%');
    wave.style.setProperty('--seek', position * wave.clientWidth + 'px');
    seek.setAttribute('aria-valuetext', '0:' + String(Math.floor(now)).padStart(2, '0'));
    $('time').textContent = '0:' + String(Math.ceil(seek.max - now)).padStart(2, '0');
  };
  if ('ResizeObserver' in window) new ResizeObserver(update).observe(wave);
  update();
  function syncPlayer() {
    $('.turntable').classList.toggle('playing', !audio.paused);
    play.setAttribute('aria-label', audio.paused ? 'Play / Воспроизвести' : 'Pause / Пауза');
  }
  play.addEventListener('click', async () => {
    $('.audio-error').textContent = '';
    if (!audio.paused) return audio.pause();
    try {
      await audio.play();
    } catch {
      $('.audio-error').textContent = local('Audio unavailable','Не удалось воспроизвести демо');
    }
  });
  audio.addEventListener('play', syncPlayer);
  audio.addEventListener('pause', syncPlayer);
  audio.addEventListener('timeupdate', () => {
    seek.value = audio.currentTime;
    update();
  });
  audio.addEventListener('ended', () => { audio.currentTime = 0; seek.value = 0; update(); });
  seek.addEventListener('input', () => {
    if (audio.readyState === 0 && audio.networkState === 1) audio.load();
    audio.currentTime = Number(seek.value);
    update();
  });
  $('.speaker').addEventListener('click', () => {
    audio.muted = !audio.muted;
    $('.speaker').setAttribute('aria-pressed', String(audio.muted));
  });
}

function setupGallery() {
  let preview = $('.screen img');
  const dialog = $('dialog');
  const tabs = document.querySelectorAll('.switches button');
  bindScrollSteps($('.tour'), tabs, tab => {
    $('.image-error').textContent = '';
    const next = new Image(1188,816);
    next.alt = tab.dataset[document.documentElement.lang];
    next.src = 'screenshots/' + tab.dataset.shot + '.png';
    next.decode().then(() => {
      if (tab.getAttribute('aria-pressed') !== 'true') return;
      next.alt = tab.dataset[document.documentElement.lang];
      $('.shot-caption').textContent = next.alt;
      const previous = preview;
      preview = next;
      revealShot(previous, next, Array.from(tabs).indexOf(tab));
    }).catch(() => {
      if (tab.getAttribute('aria-pressed') === 'true') {
        $('.image-error').textContent = local('Image unavailable','Не удалось загрузить скриншот');
      }
    });
  });
  function enlarge(src, alt) {
    $('dialog img').src = src;
    $('dialog img').alt = alt;
    dialog.classList.remove('zoomed');
    dialog.showModal();
  }
  $('.screen').addEventListener('click', () => enlarge(preview.src, preview.alt));
  for (const button of document.querySelectorAll('[data-zoom]')) {
    button.addEventListener('click', () => enlarge('screenshots/' + button.dataset.zoom + '.png', button.innerText));
  }
  $('dialog img').addEventListener('click', event => {
    if (!matchMedia('(max-width: 760px)').matches) return;
    const frame = $('.zoom-frame');
    const rect = event.target.getBoundingClientRect();
    const fraction = (event.clientX - rect.left) / rect.width;
    const zoom = dialog.classList.toggle('zoomed');
    frame.scrollLeft = zoom ? fraction * frame.scrollWidth - frame.clientWidth / 2 : 0;
  });
  dialog.addEventListener('click', event => {
    if (event.target === dialog || event.target.closest('.dismiss')) dialog.close();
  });
}

function selectOS() {
  const system = navigator.userAgentData?.platform || navigator.platform;
  const primary = $('#primary');
  const isIOS = /iPhone|iPod/.test(navigator.userAgent);
  const mobile = /Android|iPhone|iPad|iPod/.test(navigator.userAgent) ||
    (/Mac/.test(system) && navigator.maxTouchPoints > 1);
  if (isIOS && $('#ios-ipa')) {
    primary.href = $('#ios-ipa').href;
    primary.querySelector('[data-lang=en]').textContent = 'Download for iOS (IPA)';
    primary.querySelector('[data-lang=ru]').textContent = 'Скачать для iOS (IPA)';
    return;
  }
  const target = mobile ? null : /Win/.test(system) ? 'win' : /Mac/.test(system) ? 'mac' : /Linux/.test(system) ? 'linux' : null;
  if (!target) {
    primary.href = '#download';
    primary.querySelector('[data-lang=en]').textContent = 'Download Kurotify';
    primary.querySelector('[data-lang=ru]').textContent = 'Скачать Kurotify';
    $('.secondary').remove();
    return;
  }
  primary.href = $('#' + target).href;
  const name = { win:'Windows', mac:'macOS', linux:'Linux' }[target];
  for (const text of primary.querySelectorAll('span')) text.textContent = text.textContent.replace('Windows',name);
}

// The HTML provides working downloads even offline or when the public API is rate limited.
async function updateDownloads() {
  if (location.hostname !== 'kurozu-z.github.io') return;
  try {
    const response = await fetch('https://api.github.com/repos/kurozu-z/kurotify/releases/latest', { referrerPolicy:'no-referrer' });
    if (!response.ok) return;
    const { tag_name: tag, assets } = await response.json();
    if (!/^v\d+\.\d+\.\d+$/.test(tag)) return;
    const links = [...document.querySelectorAll('.platforms a:not([data-mobile-release])')];
    const names = links.map(link => link.href.split('/').pop().replace(/\d+\.\d+\.\d+/, tag.slice(1)));
    const available = new Set(assets.filter(asset => asset.state === 'uploaded').map(asset => asset.name));
    const releases = 'https://github.com/kurozu-z/kurotify/releases/';
    const selected = links.find(link => link.href === $('#primary').href);
    links.forEach((link, j) => {
      if (available.has(names[j])) link.href = releases + 'download/' + tag + '/' + names[j];
    });
    if (selected) $('#primary').href = selected.href;
    $('.release').href = releases + 'tag/' + tag;
    $('.release b').textContent = tag;
    // While the Mac runner is pending, offer the most recent complete universal pair.
    const mac = links.filter(link => ['mac', 'zip'].includes(link.id));
    if (mac.every(link => link.href.includes('/download/' + tag + '/'))) return;
    const history = await fetch('https://api.github.com/repos/kurozu-z/kurotify/releases', { referrerPolicy:'no-referrer' });
    if (!history.ok) return;
    for (const release of await history.json()) {
      if (release.draft || release.prerelease || !/^v\d+\.\d+\.\d+$/.test(release.tag_name)) continue;
      const files = ['dmg','zip'].map(ext => 'Kurotify-' + release.tag_name.slice(1) + '-macos-universal.' + ext);
      if (!files.every(file => release.assets.some(asset => asset.name === file && asset.state === 'uploaded'))) continue;
      mac.forEach((link, i) => { link.href = releases + 'download/' + release.tag_name + '/' + files[i]; });
      if (mac.includes(selected)) $('#primary').href = selected.href;
      mac[0].closest('.platforms > div').querySelector('small').append(' · ' + release.tag_name);
      break;
    }
  } catch { /* Keep the bundled release. */ }
}
const previewMotion = location.protocol === 'file:' && document.documentElement.hasAttribute('data-motion-preview');
const prefersReduced = matchMedia('(prefers-reduced-motion: reduce)');
function applyMotion() {
  document.documentElement.classList.toggle('motion', previewMotion || !prefersReduced.matches);
}
applyMotion();
prefersReduced.addEventListener('change', applyMotion);

if ($('.turntable')) {
  setupAudio();
  setupEqualizer();
  setupReveals();
  setupGallery();
  selectOS();
  updateDownloads();
}

function setupReveals() {
  if (!('IntersectionObserver' in window)) return;
  const observer = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      entry.target.classList.add('revealed');
      observer.unobserve(entry.target);
    }
  }, { threshold: .12 });
  document.querySelectorAll('.mix-title').forEach(element => observer.observe(element));
}

function setupEqualizer() {
  // Offsets in dB from kurotify_eq::color, in kurotify_audio::PRO_FREQ order.
  const profiles = {
    bass:  [.6, 1.3, .9, .3, -.4, -.4, 0, 0, .2, .5, .4, .1],
    rock:  [0, .4, .4, 0, -.3, -.4, 0, .5, .9, .5, .2, 0],
    pop:   [-.2, .3, .4, .2, 0, .2, .4, .6, .5, .4, .3, .2],
    jazz:  [0, 0, .1, .3, .3, 0, 0, .2, .4, .2, .3, .3],
    voice: [-1.5, -1.3, -.9, -.4, -.4, 0, .3, .7, 1.2, .5, 0, -.2]
  };
  const hz = [30,60,95,150,250,400,630,1000,2400,4800,8000,15000];
  const x = hz.map((_,i) => 52 + i * 42.5);
  const chart = $('.chart');
  const reduce = () => !previewMotion && prefersReduced.matches;
  const controls = document.querySelectorAll('[data-genre]');
  const dots = hz.map((freq, i) => {
    const circle = document.createElementNS('http://www.w3.org/2000/svg','circle');
    circle.setAttribute('cx', x[i]);
    circle.setAttribute('r', 4);
    $('.knots').append(circle);
    if (i % 2 === 1 || !i) {
      const text = document.createElementNS(circle.namespaceURI, 'text');
      text.setAttribute('x', x[i]);
      text.setAttribute('y', 222);
      text.textContent = freq < 1000 ? freq : (freq / 1000) + 'k';
      $('.ticks').append(text);
    }
    return circle;
  });
  const area = $('.area');
  const line = $('.curve');
  let values = profiles.bass;
  let frame;
  function draw(gains) {
    values = gains;
    const y = gains.map(gain => 108 - gain * 56);
    let path = 'M' + x[0] + ' ' + y[0];
    dots.forEach((dot,i) => {
      dot.setAttribute('cy', y[i]);
      if (i === 0) return;
      const mid = (x[i - 1] + x[i]) / 2;
      path += ' C' + mid + ' ' + y[i - 1] + ' ' + mid + ' ' + y[i] + ' ' + x[i] + ' ' + y[i];
    });
    line.setAttribute('d', path);
    area.setAttribute('d', path + ' V108 H52 Z');
    const peak = gains.indexOf(Math.max(...gains));
    dots.forEach((dot, i) => dot.classList.toggle('peak', i === peak));
  }
  function animateTo(target) {
    cancelAnimationFrame(frame);
    if (reduce()) return draw(target);
    const from = values;
    const start = performance.now();
    function tick(now) {
      const t = Math.max(0, Math.min(1, (now - start) / 400));
      draw(target.map((gain, i) => gain + (from[i] - gain) * (1 - t) ** 3));
      if (t < 1 && !reduce()) frame = requestAnimationFrame(tick);
      else draw(target);
    }
    frame = requestAnimationFrame(tick);
  }
  function describe(profile) {
    const peak = Math.max(...profile);
    const frequency = hz[profile.indexOf(peak)];
    const delta = peak.toLocaleString(document.documentElement.lang);
    $('.scale text:first-child').textContent = local('+1.5', '+1,5');
    $('.scale text:last-child').textContent = local('−1.5', '−1,5');
    $('.ticks text:nth-last-child(2)').textContent = local('4.8k', '4,8k');
    $('.gain').textContent = local('Largest boost +' + delta + ' dB at ' + frequency + ' Hz',
      'Максимальное усиление +' + delta + ' дБ на ' + frequency + ' Гц');
  }
  let selected = profiles.bass;
  chart.hidden = false;
  bindScrollSteps($('.tuning'), controls, button => {
    selected = profiles[button.dataset.genre];
    animateTo(selected);
    describe(selected);
  });
  $('.language').addEventListener('click', () => describe(selected));
  describe(selected);
  draw(selected);
  if ('IntersectionObserver' in window && !reduce()) {
    const observer = new IntersectionObserver(entries => {
      if (!entries.some(entry => entry.isIntersecting)) return;
      draw(hz.map(() => 0));
      animateTo(selected);
      observer.disconnect();
    }, { threshold: .35 });
    observer.observe(chart);
  }
}

/* Use native page scrolling. A click overrides the current step until the next one. */
function bindScrollSteps(panel, buttons, show) {
  let last = 0;
  let active = buttons[0];
  function select(button) {
    if (button === active) return;
    active.setAttribute('aria-pressed', 'false');
    active = button;
    active.setAttribute('aria-pressed', 'true');
    show(active);
  }
  buttons.forEach(button => button.addEventListener('click', () => select(button)));
  bindScrollProgress(panel, progress => {
    const index = Math.min(buttons.length - 1, Math.floor(progress * buttons.length));
    if (index !== last) {
      last = index;
      select(buttons[index]);
    }
  });
}

function bindScrollProgress(panel, change) {
  let pending = false;
  let previous = -1;
  const track = document.createElement('div');
  track.id = panel.id;
  panel.removeAttribute('id');
  track.className = 'story';
  panel.before(track);
  track.append(panel);
  function update() {
    pending = false;
    if (!document.documentElement.classList.contains('motion') || document.querySelector('dialog[open]')) return;
    const distance = track.offsetHeight - panel.offsetHeight;
    if (distance <= 0) return;
    const start = parseFloat(getComputedStyle(panel).top);
    const offset = start - track.getBoundingClientRect().top;
    const progress = Math.min(1, Math.max(0, offset / distance));
    if (progress !== previous) {
      previous = progress;
      change(progress);
    }
  }
  function schedule() {
    if (pending) return;
    pending = true;
    requestAnimationFrame(update);
  }
  function measure() {
    const free = innerHeight - panel.offsetHeight;
    const top = free < 32 ? free - 16 : free / 2;
    track.style.setProperty('--pin', Math.round(top) + 'px');
    schedule();
  }
  if ('ResizeObserver' in window) new ResizeObserver(measure).observe(panel);
  window.addEventListener('resize', measure);
  window.addEventListener('scroll', schedule, { passive: true });
  prefersReduced.addEventListener('change', measure);
  measure();
}
