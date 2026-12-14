// Wires the downloader UI to the app: top frame on ILIAS only.
if (location.host === Ilion.instance.host && window.top === window) {
  const go = () => {
    Ilion.downloader.start(
      document,
      {
        enqueue: (refIds, course) => Ilion.invoke('plugin:downloader|enqueue', { refIds, course }),
        openFolder: (batch) => Ilion.invoke('plugin:downloader|open_folder', { batch }),
      },
      location.href,
    );
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', go, { once: true });
  else go();
}
