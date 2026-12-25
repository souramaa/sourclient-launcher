(function () {
  var pid = Number(new URLSearchParams(location.search).get('pid')) || 0;
  var box = document.getElementById('log'), empty = document.getElementById('empty'), st = document.getElementById('st');
  var find = document.getElementById('find'), follow = document.getElementById('follow');
  var from = 0, tail = '', all = [], following = true, stopped = false, MAX = 20000;
  var kind = function (l) { return /\b(ERROR|FATAL|SEVERE)\b|Exception|^\s+at /.test(l) ? 'e' : /\bWARN(ING)?\b/.test(l) ? 'w' : ''; };
  var query = function () { return find.value.trim().toLowerCase(); };
  var matches = function (l, q) { return !q || l.toLowerCase().indexOf(q) >= 0; };
  // The line's text with every case-insensitive hit of q wrapped in <mark>. Text nodes only - a log line is never HTML.
  function paint(d, l, q) {
    var low = l.toLowerCase();
    d.textContent = '';
    if (!q || low.length !== l.length) { d.textContent = l; return; } // a case change that resizes the text: no marks
    var at = 0, i;
    while ((i = low.indexOf(q, at)) >= 0) {
      if (i > at) d.appendChild(document.createTextNode(l.slice(at, i)));
      var m = document.createElement('mark'); m.textContent = l.slice(i, i + q.length); d.appendChild(m);
      at = i + q.length;
    }
    if (at < l.length) d.appendChild(document.createTextNode(l.slice(at)));
  }
  function add(lines) {
    if (!lines.length) return;
    empty.style.display = 'none';
    var frag = document.createDocumentFragment(), q = query();
    lines.forEach(function (l) {
      var d = document.createElement('div'), hit = matches(l, q); d.sourLine = l; d.className = kind(l) + (hit ? '' : ' hide');
      if (hit && q) paint(d, l, q); else d.textContent = l;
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
  var painted = [];
  find.addEventListener('input', function () {
    var kids = box.childNodes, q = query(), now = [];
    // Clear the old marks first: only lines that matched the last query carry any.
    for (var j = 0; j < painted.length; j++) if (painted[j].parentNode) painted[j].textContent = painted[j].sourLine;
    for (var i = 0; i < kids.length; i++) {
      var d = kids[i], hit = matches(d.sourLine, q);
      d.classList.toggle('hide', !hit);
      if (hit && q) { paint(d, d.sourLine, q); now.push(d); }
    }
    painted = now;
  });
  follow.addEventListener('click', function () { following = !following; follow.classList.toggle('on', following); if (following) box.scrollTop = box.scrollHeight; });
  box.addEventListener('wheel', function (e) { if (e.deltaY < 0 && following) { following = false; follow.classList.remove('on'); } });
  document.getElementById('copy').addEventListener('click', function () {
    navigator.clipboard.writeText(all.join('\n')).then(function () { var b = document.getElementById('copy'); b.textContent = 'Copied'; setTimeout(function () { b.textContent = 'Copy'; }, 1400); });
  });
  tick();
})();
