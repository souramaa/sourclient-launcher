(function () {
  var pid = Number(new URLSearchParams(location.search).get('pid')) || 0;
  var box = document.getElementById('log'), empty = document.getElementById('empty'), st = document.getElementById('st');
  var find = document.getElementById('find'), follow = document.getElementById('follow');
  var from = 0, tail = '', all = [], following = true, stopped = false, MAX = 20000;
  var kind = function (l) { return /\b(ERROR|FATAL|SEVERE)\b|Exception|^\s+at /.test(l) ? 'e' : /\bWARN(ING)?\b/.test(l) ? 'w' : ''; };
  var matches = function (l) { var q = find.value.trim().toLowerCase(); return !q || l.toLowerCase().indexOf(q) >= 0; };
  function add(lines) {
    if (!lines.length) return;
    empty.style.display = 'none';
    var frag = document.createDocumentFragment();
    lines.forEach(function (l) {
      var d = document.createElement('div'); d.textContent = l; d.className = kind(l) + (matches(l) ? '' : ' hide');
      frag.appendChild(d); all.push(l);
    });
    box.appendChild(frag);
    while (box.childNodes.length > MAX) { box.removeChild(box.firstChild); all.shift(); }
    if (following) box.scrollTop = box.scrollHeight;
  }
  function tick() {
    if (stopped) return;
    window.sour.call('gamelog.read', { pid: pid, from: from }).then(function (r) {
      if (r && r.profile) { document.getElementById('name').textContent = 'Game log · ' + r.profile; document.title = 'Game log · ' + r.profile; }
      if (!r || r.ok === false) { if (r && r.error) { empty.textContent = r.error; } setTimeout(tick, 2000); return; }
      var more = r.next > from && r.text.length > 0;
      from = r.next;
      var text = tail + r.text, parts = text.split(/\r?\n/);
      tail = parts.pop();
      add(parts);
      if (!r.alive && !more) {
        if (tail) { add([tail]); tail = ''; }
        st.className = 'st off'; st.lastChild.textContent = 'Closed';
        stopped = true; return;
      }
      setTimeout(tick, more ? 50 : 400);
    }, function () { setTimeout(tick, 2000); });
  }
  find.addEventListener('input', function () {
    var kids = box.childNodes;
    for (var i = 0; i < kids.length; i++) kids[i].classList.toggle('hide', !matches(kids[i].textContent));
  });
  follow.addEventListener('click', function () { following = !following; follow.classList.toggle('on', following); if (following) box.scrollTop = box.scrollHeight; });
  box.addEventListener('wheel', function (e) { if (e.deltaY < 0 && following) { following = false; follow.classList.remove('on'); } });
  document.getElementById('copy').addEventListener('click', function () {
    navigator.clipboard.writeText(all.join('\n')).then(function () { var b = document.getElementById('copy'); b.textContent = 'Copied'; setTimeout(function () { b.textContent = 'Copy'; }, 1400); });
  });
  tick();
})();
