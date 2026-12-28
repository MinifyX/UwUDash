// Written by hand from bootScript("uwudash-appearance"): the theme before the first paint.
(function () {
  try {
    var s = JSON.parse(localStorage.getItem('uwudash-appearance') || '{}');
    var m = function (q) {
      return matchMedia(q).matches;
    };
    var r = document.documentElement;
    var t = s.theme || 'system';
    r.dataset.theme = t === 'system' ? (m('(prefers-color-scheme: dark)') ? 'dark' : 'light') : t;
    var c = s.contrast || 'system';
    r.dataset.contrast = c === 'system' ? (m('(prefers-contrast: more)') ? 'high' : 'normal') : c;
    var o = s.motion || 'system';
    r.dataset.motion =
      o === 'system'
        ? m('(prefers-reduced-motion: reduce)')
          ? 'reduced'
          : 'full'
        : o === 'on'
          ? 'full'
          : 'reduced';
  } catch (e) {}
})();
(function () {
  try {
    var s = JSON.parse(localStorage.getItem('uwudash-appearance') || '{}');
    document.documentElement.dataset.look = s.look === 'glass' ? 'glass' : 'uwu';
  } catch (e) {}
})();
