import { loadFixture } from './test-helpers.js';

const P = 'https://www.ilias.uni-koeln.de/ilias/';
test('findFileRows: Infoseiten-Link und Sitzungsinhalt', () => {
  const rows = Ilion.downloader.findFileRows(loadFixture('course.html'));
  expect(rows.map(r => r.refId)).toEqual([111, 222, 333, 444]);
  expect(rows[0].title).toBe('Blatt 1');
});
test('findFileRows: kaputte Zeile ohne Datei-Link', () =>
  expect(Ilion.downloader.findFileRows(loadFixture('broken.html'))).toEqual([]));
test('courseName: Kurs-Crumb', () =>
  expect(Ilion.downloader.courseName(loadFixture('course.html'), `${P}goto.php/fold/9002`)).toBe('Analysis I (WiSe 26/27)'));
test('courseName: Titel-Fallback', () => {
  const doc = loadFixture('course.html'); doc.querySelector('.breadcrumb').remove();
  expect(Ilion.downloader.courseName(doc, `${P}goto.php/fold/9002`)).toBe('Übungen');
});
test('courseName: ref_id-Fallback', () => {
  const doc = loadFixture('course.html'); doc.querySelector('.breadcrumb').remove(); doc.title = 'ILIAS Uni Köln';
  expect(Ilion.downloader.courseName(doc, `${P}goto.php/fold/9002`)).toBe('ILIAS-9002');
});
test('findFileRows: mehrere Links in einer Zeile ergeben einen Eintrag', () => {
  const doc = loadFixture('course.html');
  doc.querySelector('#item_row_1').insertAdjacentHTML('beforeend', '<a href="goto.php/file/111/download">Nochmal</a>');
  expect(Ilion.downloader.findFileRows(doc).filter(r => r.refId === 111).length).toBe(1);
});
test('findFileRows: Element als Wurzel', () => {
  const doc = loadFixture('course.html');
  expect(Ilion.downloader.findFileRows(doc.querySelector('#item_row_1')).map(r => r.refId)).toEqual([111]);
});
test('findFileRows: aeussere Zeile ohne Wrapper liefert den Dateinamen, nicht den Sitzungstitel', () => {
  const doc = new DOMParser().parseFromString(
    '<div class="ilContainerListItemOuter"><a class="il_ContainerItemTitle" href="goto.php/sess/1">Sitzung</a>' +
    '<a class="il_ContainerItemTitle" href="goto.php/file/7/download">Datei</a></div>', 'text/html');
  expect(Ilion.downloader.findFileRows(doc)[0].title).toBe('Datei');
});
