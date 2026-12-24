import {readFileSync,readdirSync} from "node:fs";
import {join} from "node:path";
import {expect,it} from "vitest";

const sheets=(readdirSync("src",{recursive:true}) as string[]).filter(f=>f.endsWith(".css")).map(f=>({file:f.replace(/\\/g,"/"),css:readFileSync(join("src",f),"utf8").replace(/\/\*[\s\S]*?\*\//g,"")}));
const rules=sheets.flatMap(({file,css})=>[...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map(m=>({file,selector:m[1].trim(),body:m[2]})));

// Area members are placed by `transform`. A press style that sets `transform` moved them away
// from under the pointer, so the click never landed. Press feedback uses `scale` instead.
it("never moves a pressed button by overwriting its transform",()=>{
 const pressed=rules.filter(r=>/:active(?![^,]*\ssvg)/.test(r.selector));
 expect(pressed.length).toBeGreaterThan(5);
 expect(pressed.filter(r=>/(^|[;\s])transform\s*:/.test(r.body)).map(r=>`${r.file}: ${r.selector}`)).toEqual([]);
});

// One element with scrollbar-width/color, or a second set of thumbs, brings back mismatched bars.
it("draws scrollbars in one place only",()=>{
 const strays=rules.filter(r=>!r.file.endsWith("styles/scrollbars.css")&&(/scrollbar-color\s*:|scrollbar-width\s*:\s*(?!none)/.test(r.body)||/::-webkit-scrollbar/.test(r.selector)&&!/display\s*:\s*none/.test(r.body)));
 expect(strays.map(r=>`${r.file}: ${r.selector}`)).toEqual([]);
});
