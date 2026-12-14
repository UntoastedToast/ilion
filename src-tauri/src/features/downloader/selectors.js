// Unverified against logged-in pages. Selectors follow PFERD (https://github.com/Garmelon/PFERD, PFERD/crawl/ilias/kit_ilias_html.py). Adapt markup changes here only.
(() => {
  ((globalThis.Ilion = globalThis.Ilion || {}).downloader = globalThis.Ilion.downloader || {}).SEL = {
    row: '[id^="item_row_"], .ilContainerListItemOuter, .il-std-item',
    title: '.il-item-title a, a.il_ContainerItemTitle',
    fileIcon: 'img[src*="icon_file"]',
    crumbLinks: 'div.breadcrumb span.crumb a',
    courseHref: /goto\.php\/(?:crs|grp)\/\d+|[?&]target=(?:crs|grp)_\d+/,
    pageRefId: /goto\.php\/[a-z]+\/(\d+)|[?&]ref_id=(\d+)/,
  };
})();
