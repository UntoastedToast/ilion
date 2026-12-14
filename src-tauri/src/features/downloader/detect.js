// File-row and course-name detection on ILIAS pages.
(() => {
  const U = ((globalThis.Ilion = globalThis.Ilion || {}).downloader = globalThis.Ilion.downloader || {});

  U.findFileRows = (root) => {
    const seen = new Set();
    const out = [];
    for (const a of root.querySelectorAll('a[href]')) {
      const refId = Ilion.refIdFromHref(a.getAttribute('href'));
      if (refId === null) continue;
      const row = a.closest(U.SEL.row);
      if (!row || seen.has(row)) continue;
      seen.add(row);
      const t = a.matches(U.SEL.title) ? a : row.querySelector(U.SEL.title);
      out.push({ row, refId, title: (t || a).textContent.trim() });
    }
    return out;
  };

  U.courseName = (doc, pageUrl) => {
    const { crumbLinks, courseHref, pageRefId } = U.SEL;
    const { titleSuffix } = Ilion.instance;
    const crumbs = [...doc.querySelectorAll(crumbLinks)];
    const text = (a) => a.textContent.trim();
    const course = crumbs.filter((a) => courseHref.test(a.getAttribute('href') || '')).pop();
    if (course && text(course)) return text(course);
    const last = crumbs[crumbs.length - 1];
    if (last && text(last)) return text(last);
    const t = doc.title || '';
    const i = t.indexOf(': ');
    const j = t.lastIndexOf(titleSuffix);
    if (i >= 0 && j > i + 2) return t.slice(i + 2, j).trim();
    const m = pageRefId.exec(pageUrl);
    const id = m && (m[1] || m[2]);
    return id ? `ILIAS-${id}` : 'ILIAS';
  };
})();
