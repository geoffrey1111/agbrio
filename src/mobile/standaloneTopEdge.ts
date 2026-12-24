/** Newer iOS blurs whatever lies under the status bar of an installed page unless a fixed
 * element holds that edge. This one is painted for real: a transparent stand-in depends on how
 * iOS counts it. It is exactly as tall as the status bar, where the page draws nothing, and
 * lies below every full-screen sheet. Report: https://qiita.com/na-trium-144/items/0add98a80ca2391e3f17
 */
export function installStandaloneTopEdge(){
 const ios=/iPhone|iPad|iPod/.test(navigator.userAgent)||
  (navigator.platform==="MacIntel"&&navigator.maxTouchPoints>1);
 const standalone=Boolean((navigator as Navigator&{standalone?:boolean}).standalone)||
  Boolean(window.matchMedia?.("(display-mode: standalone),(display-mode: fullscreen)").matches);
 if(!ios||!standalone)return;
 if(document.getElementById("aiwr-standalone-top-edge"))return;
 const edge=document.createElement("div");
 edge.id="aiwr-standalone-top-edge";
 edge.setAttribute("aria-hidden","true");
 document.body.append(edge);
}
