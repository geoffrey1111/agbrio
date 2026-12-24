import type {ManagedConversation} from './managementZoneApi';
export type Tier='ATTENTION'|'RUNNING'|'QUIET';
const ATTENTION=['ACTION_REQUIRED','WAITING_DECISION','FAILED','INTERRUPTED','INCOMPLETE','UNKNOWN','CANCELLED'];
export const tierOf=(row:ManagedConversation):Tier=>!row.available?'QUIET':ATTENTION.includes(row.state)?'ATTENTION':['RUNNING','THINKING'].includes(row.state)?'RUNNING':'QUIET';
export function constellation(members:ManagedConversation[],compact=false){
 const rank={ATTENTION:0,RUNNING:1,QUIET:2} as const;
 const sorted=[...members].sort((a,b)=>rank[tierOf(a)]-rank[tierOf(b)]);
 const n=sorted.length,rings=n<=7?1:n<=20?2:3;
 const radii=compact?(rings===1?[[36,36]]:rings===2?[[27,24],[40,44]]:[[22,17],[32,31],[41,45]]):rings===1?[[36,35]]:rings===2?[[25,28],[45,44]]:[[19,20],[33,32],[46,45]];
 const weight=radii.reduce((sum,[x])=>sum+x,0);
 const counts=radii.map(([x])=>Math.round(n*x/weight));
 if(rings>1)counts[0]=Math.max(Math.min(n,5),counts[0]);
 counts[rings-1]+=n-counts.reduce((a,b)=>a+b,0);
 const placed:{row:ManagedConversation;x:number;y:number;ring:number}[]=[];let index=0;
 counts.forEach((count,ring)=>{const [rx,ry]=radii[ring];// Mirror each ring around the vertical axis: two sit left and right, three form a triangle.
  const offset=-Math.PI/2+(count%2?0:Math.PI/Math.max(count,1));for(let i=0;i<count&&index<n;i++,index++){const angle=offset+i*2*Math.PI/count;placed.push({row:sorted[index],x:50+rx*Math.cos(angle),y:50+ry*Math.sin(angle),ring});}});
 return {placed,rings,orbits:radii.filter((_,ring)=>counts[ring]>0)};
}
