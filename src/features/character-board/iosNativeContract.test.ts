import {expect,it} from 'vitest';
import presentation from '../../../clients/ios/native/AGPresentation.m?raw';
import rich from '../../../clients/ios/native/AGRichContent.m?raw';
import core from '../../../clients/ios/native/AGCore.m?raw';
import chat from '../../../clients/ios/native/AGChat.m?raw';
import workbench from '../../../clients/ios/native/AGWorkbench.m?raw';
import settings from '../../../clients/ios/native/AGSettings.m?raw';
import document from '../../../clients/ios/native/AGBoardContent.m?raw';
import entry from '../../../clients/ios/Agbrio.m?raw';
import commandSchema from '../../../src-tauri/src/watch_chat.rs?raw';
import deliverySchema from '../../../src-tauri/src/watch_notifications.rs?raw';
import managementSchema from '../../../crates/router-core/src/store/management_zones.rs?raw';
import english from '../../../clients/ios/native/NativeEnglish.json';

it('uses operations present in the actual shared native chat protocol',()=>{
 const schema=commandSchema.split('pub(crate) enum ChatCommand {')[1].split('\n}')[0];
 const variants=[...schema.matchAll(/^\s*(\w+)\s*\{/gm)].map(m=>m[1].replace(/[A-Z]/g,(c,i)=>`${i?'_':''}${c}`).toUpperCase());
 const used=[...chat.matchAll(/command:\s*@"([A-Z_]+)"/g)].map(m=>m[1]);
 expect(used).toContain('SEND');expect(used).toContain('RECEIPT');expect(used).toContain('CANCEL');
 for(const action of used)expect(variants,action).toContain(action);
 expect(used).not.toContain('ACKNOWLEDGE_UNKNOWN');
});
it('keeps management actions aligned with the real CAS owner protocol',()=>{
 const actions=[...settings.matchAll(/@"action"\s*:\s*@"([A-Z_]+)"/g)].map(m=>m[1]);
 for(const action of actions.filter(a=>['CREATE','APPOINT','ADD','REMOVE','RENAME','DELETE','REPORTING','MEMBER_REPORTING','MOVE'].includes(a)))expect(managementSchema).toContain(`"${action}"`);
 expect(settings).not.toContain('@"MEMBER_NOTIFICATIONS"');
 expect(settings).toContain('@"fromRevision"');expect(settings).toContain('@"generation"');
});
it('retains delivery controls using the actual notification command protocol',()=>{
 const schema=deliverySchema.split('pub enum DeliveryCommand {')[1].split('\n}')[0];
 const variants=[...schema.matchAll(/^\s*(\w+)(?:\s*\{|,)/gm)].map(m=>m[1].replace(/[A-Z]/g,(c,i)=>`${i?'_':''}${c}`).toUpperCase());
 const page=settings.split('@implementation AGNotifications')[1].split('\n@end')[0];
 const used=[...page.matchAll(/@"action"\s*:\s*@"([A-Z_]+)"/g)].map(m=>m[1]);
 for(const action of ['CHANNEL','NOTIFICATION_TYPES','EMAIL','TEST','FORGET_PASSWORD']) {
  expect(used,action).toContain(action);expect(variants,action).toContain(action);
 }
});
it('packages the native entry in dependency order rather than a web workbench root',()=>{
 const paths=['AGCore','AGPresentation','AGRichContent','AGChat','AGBoardContent','AGWorkbench','AGSettings'];let previous=-1;
 for(const path of paths){const index=entry.indexOf(`#import "native/${path}.m"`);expect(index).toBeGreaterThan(previous);previous=index;}
 expect(entry).toMatch(/rootViewController\s*=\s*AGNativeRoot\(\)/);
 expect(settings).toContain('[AGTabs new]');
});
it('has English copy for every marked native UI literal and preserves format arguments',()=>{
 const dictionary=english as Record<string,string>;let count=0;
 for(const source of [core,presentation,rich,chat,workbench,settings,document,entry]){
  for(const match of source.matchAll(/AGT\(\s*((?:@"(?:[^"\\]|\\.)*"\s*)+)\)/g)){
   const key=[...match[1].matchAll(/@("(?:[^"\\]|\\.)*")/g)].map(m=>JSON.parse(m[1])).join('');
   if(!/[\u3400-\u9fff]/.test(key))continue;count++;
   expect(dictionary[key],key).toBeDefined();
   const slots=(s:string)=>s.match(/%(?:\.[0-9]+)?(?:lu|lld|@|f|d|%)/g)??[];
   expect(slots(dictionary[key]),key).toEqual(slots(key));
  }
 }
 expect(count).toBeGreaterThan(400);
});
