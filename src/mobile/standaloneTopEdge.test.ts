import {readFileSync} from 'node:fs';
import {afterEach,expect,it,vi} from 'vitest';
import {installStandaloneTopEdge} from './standaloneTopEdge';
afterEach(()=>{document.getElementById('aiwr-standalone-top-edge')?.remove();vi.unstubAllGlobals();});
function platform(userAgent:string,standalone:boolean){
 vi.stubGlobal('navigator',{userAgent,standalone,platform:'iPhone',maxTouchPoints:5});
}
it('installs one noninteractive body sibling only for installed Apple mobile pages',()=>{
 platform('iPhone',true);installStandaloneTopEdge();installStandaloneTopEdge();
 const edges=document.querySelectorAll('#aiwr-standalone-top-edge');expect(edges).toHaveLength(1);
 expect(edges[0].parentElement).toBe(document.body);expect(edges[0].getAttribute('aria-hidden')).toBe('true');
 expect(edges[0].childNodes).toHaveLength(0);expect(edges[0].hasAttribute('tabindex')).toBe(false);
});
it('leaves desktop and normal Safari tabs untouched',()=>{
 platform('Windows',true);installStandaloneTopEdge();expect(document.getElementById('aiwr-standalone-top-edge')).toBeNull();
 platform('iPhone',false);installStandaloneTopEdge();expect(document.getElementById('aiwr-standalone-top-edge')).toBeNull();
});
it('is really painted, no taller than the status bar, and stays under full-screen sheets',()=>{
 const rule=readFileSync('index.html','utf8').match(/#aiwr-standalone-top-edge\{([^}]*)\}/)![1];
 expect(rule).toContain('height:max(11px,env(safe-area-inset-top,0px))');expect(rule).toContain('z-index:1;');
 expect(rule).toContain("background:var(--v7-bg,#f5f3ef)");expect(rule).not.toContain('background-clip');
});
