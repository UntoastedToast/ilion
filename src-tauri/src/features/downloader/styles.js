// Stylesheet of the bar, the checkboxes and the manager.
(() => {
  const U = ((globalThis.Ilion = globalThis.Ilion || {}).downloader = globalThis.Ilion.downloader || {});

  const CHECK = "url(\"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 20 20'><path d='M5 10.5l3.2 3.2L15 6.8' fill='none' stroke='white' stroke-width='2.4' stroke-linecap='round' stroke-linejoin='round'/></svg>\")";
  const DASH = "url(\"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 20 20'><path d='M5 10h10' fill='none' stroke='white' stroke-width='2.4' stroke-linecap='round'/></svg>\")";
  const X = "url(\"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'><path d='M3.5 3.5l9 9m0-9l-9 9' fill='none' stroke='black' stroke-width='2' stroke-linecap='round'/></svg>\")";
  const DOWNLOAD = "url(\"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path d='M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4' fill='none' stroke='black' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'/></svg>\")";
  U.CSS = `
#ilion-bar,.ilion-pick,.ilion-pick-master{--ilion-blue:#00587c;--ilion-ink:#2b3640}
[data-ilion],.ilion-master{position:relative;box-sizing:border-box;padding-left:40px!important}
.ilion-pick,.ilion-pick-master{appearance:none;-webkit-appearance:none;position:absolute;left:10px;top:14px;margin:0;width:20px;height:20px;box-sizing:border-box;border:2px solid #6b7a86;border-radius:3px;background:#fff center/16px no-repeat;cursor:pointer}
.ilion-pick:hover,.ilion-pick-master:hover{border-color:var(--ilion-blue)}
.ilion-pick:checked,.ilion-pick-master:checked{background-color:var(--ilion-blue);border-color:var(--ilion-blue);background-image:${CHECK}}
.ilion-pick-master:indeterminate{background-color:var(--ilion-blue);border-color:var(--ilion-blue);background-image:${DASH}}
.ilion-pick:focus-visible,.ilion-pick-master:focus-visible{outline:2px solid var(--ilion-blue);outline-offset:2px}
.ilion-master{display:block;min-height:20px;line-height:20px;margin:8px 0;font-size:14px;color:#2b3640;cursor:pointer}
.ilion-master .ilion-pick-master{top:0}
#ilion-bar{position:fixed;top:0;left:0;right:0;z-index:99999;min-height:60px;box-sizing:border-box;display:flex;flex-wrap:wrap;align-items:center;gap:8px 16px;padding:8px 24px;--ilion-navy:#003f5a;background:var(--ilion-navy);color:#fff;--ilion-dim:#6f6f6f;font:inherit;font-size:14px;border-bottom:3px solid #42bce3;box-shadow:0 3px 10px rgba(0,35,55,.24)}
#ilion-bar[hidden]{display:none}
#ilion-bar[data-kind=warn]{background:#862525;border-bottom-color:#ffaba5}
#ilion-bar[data-kind=login]{background:#704800;border-bottom-color:#ffce66}
#ilion-count{font-weight:700}
#ilion-bar button{font:inherit;cursor:pointer}
#ilion-bar [hidden]{display:none!important}
#ilion-all,#ilion-close,#ilion-open{background:none;border:0;color:inherit;padding:4px 6px;border-radius:3px}
#ilion-all:hover,#ilion-open:hover,.ilion-folder:hover{text-decoration:underline}
#ilion-close{margin-left:-8px;line-height:0}
#ilion-close::before{content:"";display:block;width:16px;height:16px;background:currentColor;-webkit-mask:${X} center/16px no-repeat;mask:${X} center/16px no-repeat}
#ilion-close:hover{background:rgba(255,255,255,.16)}
#ilion-bar :is(#ilion-load,#ilion-details){font-weight:700;color:var(--ilion-navy);background:white;border:0;border-radius:3px;padding:8px 16px}
#ilion-bar :is(#ilion-load,#ilion-details):hover{background:#d6f1fc}
:is(#ilion-load,#ilion-details){display:inline-flex;align-items:center;gap:8px}
:is(#ilion-load,#ilion-details)::before{content:"";width:18px;height:18px;background:currentColor;mask:${DOWNLOAD} center/contain no-repeat}
#ilion-details::after{content:"";width:7px;height:7px;border:solid currentColor;border-width:0 2px 2px 0;transform:translateY(-2px) rotate(45deg)}
#ilion-details[aria-expanded=true]::after{transform:translateY(2px) rotate(225deg)}
#ilion-bar :is(button,#ilion-panel):focus-visible{outline:2px solid white;outline-offset:2px}
#ilion-bar .ilion-folder:focus-visible{outline-color:var(--ilion-blue);outline-offset:-3px}
#ilion-spacer{flex:1}
#ilion-status{font-weight:600;font-variant-numeric:tabular-nums;max-width:46ch;line-height:1.35}
#ilion-panel{flex:0 0 100%;max-height:40vh;overflow:auto;box-sizing:border-box;padding:2px 0}
.ilion-batch{border-radius:3px;overflow:hidden}
.ilion-batch+.ilion-batch{margin-top:10px}
#ilion-bar .ilion-folder{border:0;border-radius:0;color:var(--ilion-blue);display:block;width:100%;text-align:left;background:#e6f1f6;padding:8px 12px;font-weight:600;overflow-wrap:anywhere}
.ilion-jobs{list-style:none;margin:0;padding:0}
.ilion-job{display:grid;grid-template-columns:minmax(0,1fr) auto;align-items:center;gap:0 12px;padding:7px 12px;background:white;color:var(--ilion-ink)}
.ilion-t{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.ilion-s{white-space:nowrap;font-size:13px;font-weight:600;font-variant-numeric:tabular-nums;color:#545f68}
.ilion-active .ilion-s{color:var(--ilion-blue)}
.ilion-fin .ilion-s{color:#17643e}
.ilion-bad .ilion-s{color:#a12020}
.ilion-bad{background:#fff1ef}
.ilion-l{grid-column:1/-1;height:5px;margin-top:6px;background:#dce7ed;border-radius:2px;overflow:hidden}
.ilion-l i{display:block;height:100%;background:var(--ilion-blue)}
.ilion-fin{color:var(--ilion-dim)}
@media (prefers-reduced-motion:no-preference){.ilion-l i{transition:width .2s linear}#ilion-bar{animation:ilion-in .16s ease-out}@keyframes ilion-in{from{transform:translateY(-100%)}to{transform:none}}}
#ilion-broken{background:#fdecec;color:#8a1f1f;border-left:4px solid #b3261e;padding:10px 14px;font:inherit;margin:0 0 12px}`;
})();
