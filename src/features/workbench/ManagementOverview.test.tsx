import {cleanup,fireEvent,render,screen,waitFor,within} from '@testing-library/react';
import {afterEach,expect,it,vi} from 'vitest';
import {ManagementZones} from './ManagementZones';
import {groupZones,overviewMap,ring} from './managementOverviewModel';
import type {ManagedConversation,ManagementApi,ManagementSnapshot,ManagementZone} from './managementZoneApi';

afterEach(()=>{cleanup();sessionStorage.clear();localStorage.clear();});
const row=(id:string,label:string,state='IDLE'):ManagedConversation=>({threadId:id,label,provider:'CODEX',cwd:'D:/project',generation:3,state,checkedAt:Date.now(),available:true,watchEnabled:true});
const zone=(id:string,name:string,members:ManagedConversation[],target?:string):ManagementZone=>({id,name,managerId:`${id}-pm`,manager:row(`${id}-pm`,`${name}经理`),revision:4,updatedAt:1,members:members.map(conversation=>({threadId:conversation.threadId,generation:3,conversation})),reporting:target?{mode:'IMPORTANT',state:'ON',targetZoneId:target,sourceId:`${id}-pm`,receiverId:`${target}-pm`}:undefined} as ManagementZone);
function setup(){
 const data:ManagementSnapshot={zones:[zone('lead','总管理',[]),zone('eng','工程区',[row('run','渲染修复','RUNNING'),row('ask','接线确认','ACTION_REQUIRED')],'lead'),zone('art','美术区',[row('idle','立绘')],'lead'),zone('solo','数值设计',[])],candidates:[],legacyAssignments:[]};
 const api:ManagementApi={read:vi.fn(async()=>structuredClone(data)),change:vi.fn(async()=>({}))};
 render(<ManagementZones api={api} onOpenWatch={vi.fn()}/>);return {api,data};
}
it('starts with one star map of every area and says who reports to whom',async()=>{
 const {api}=setup();
 expect(await screen.findByRole('listitem',{name:'工程区 · 向 总管理 汇报'})).toBeVisible();
 expect(screen.getByRole('listitem',{name:'数值设计'})).toBeVisible();
 expect(document.querySelectorAll('.mm-lines line')).toHaveLength(2);
 expect(screen.getByRole('button',{name:/执行对话.*渲染修复/})).toBeVisible();
 expect(api.change).not.toHaveBeenCalled();
});
it('dims what does not match a filter instead of rearranging the map',async()=>{
 setup();await screen.findByRole('listitem',{name:'总管理'});
 fireEvent.click(within(screen.getByRole('group',{name:'筛选执行对话'})).getByRole('button',{name:/要处理/}));
 expect(screen.getByRole('button',{name:/执行对话.*接线确认/})).not.toHaveAttribute('data-dim');
 expect(screen.getByRole('button',{name:/执行对话.*渲染修复/})).toHaveAttribute('data-dim');
});
it('opens one area from the map and comes back to all areas',async()=>{
 setup();fireEvent.click(await screen.findByRole('button',{name:'工程区'}));
 fireEvent.click(await screen.findByRole('button',{name:'全部管理区'}));
 expect(await screen.findByRole('listitem',{name:'工程区 · 向 总管理 汇报'})).toBeVisible();
});
it('asks before moving a member that was dropped on another area',async()=>{
 const {api}=setup();const member=await screen.findByRole('button',{name:/执行对话.*渲染修复/});
 const dataTransfer={effectAllowed:'',dropEffect:'',setData:vi.fn()};
 fireEvent.dragStart(member,{dataTransfer});const target=screen.getByRole('listitem',{name:/^美术区/});
 fireEvent.dragOver(target,{dataTransfer});fireEvent.drop(target,{dataTransfer});
 const dialog=await screen.findByRole('dialog');expect(api.change).not.toHaveBeenCalled();
 fireEvent.click(within(dialog).getByRole('button',{name:/转移|确认/}));
 await waitFor(()=>expect(api.change).toHaveBeenCalledWith(expect.objectContaining({action:'MOVE',threadId:'run',fromZoneId:'eng',zoneId:'art'})));
});
it('remembers the card layout on this device',async()=>{
 setup();await screen.findByRole('listitem',{name:'总管理'});fireEvent.click(screen.getByRole('button',{name:'卡片'}));
 expect(document.querySelector('.mm-map')).toBeNull();expect(document.querySelectorAll('.mo-zone')).toHaveLength(4);
 expect(localStorage.getItem('agbrio.management.overview')).toBe('CARDS');
});
it('never overlaps areas and survives a reporting loop',()=>{
 for(const [followers,width] of [1,2,3,4,5,6,7,8,10].flatMap(n=>[1200,960,840,700,358].map(w=>[n,w]))){
  const zones=[zone('lead','总',[]),...Array.from({length:followers},(_,i)=>zone(`f${i}`,`区${i}`,[],'lead')),zone('s1','单',[]),zone('s2','独',[])];
  const small=width<680?168:206,{nodes,height}=overviewMap(zones,Date.now(),width);
  expect(nodes).toHaveLength(zones.length);
  nodes.forEach((a,i)=>{expect(a.y).toBeGreaterThan(0);expect(a.y).toBeLessThan(height);for(const b of nodes.slice(i+1)){const need=((a.lead?282:small)+(b.lead?282:small))/2-8;expect(Math.hypot((a.x-b.x)*width/100,a.y-b.y),`${followers}/${width} ${a.zone.id}-${b.zone.id}`).toBeGreaterThan(need);}});
 }
 const loop=[zone('a','甲',[],'b'),zone('b','乙',[],'a')];expect(groupZones(loop).groups.length+groupZones(loop).standalone.length).toBeGreaterThan(0);expect(overviewMap(loop,Date.now(),1000).nodes).toHaveLength(2);
 expect(ring(20,14)).toMatchObject({shown:13,extra:7});
});
