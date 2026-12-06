// Free, device-bound hosted access. No activation codes, machine fingerprint or expiry.
export const FREE_EXPIRES_AT=8640000000000000; // Legacy wire field; not a subscription deadline.
export async function freeRequest(control,req,input,p,{validId,validKey,hash,hostToken,json,fail}){
 const s=control.ctx.storage,env=control.env;
 if(p==='/admin/status')return json({free:true,slots:[...(await s.list({prefix:'p:'})).values()].map(t=>({tenantId:t.id,ready:t.ready,used:t.used}))});
 if(p.startsWith('/admin/free/')||p.startsWith('/admin/trials/')){
  if(p.endsWith('/revoke')){if(!validId(input.tenantId))return fail('INVALID_TENANT');const t=await s.get('t:'+input.tenantId);if(!t)return fail('CONNECTION_NOT_FOUND',404);const revoked={...t,revoked:true};await s.put('t:'+t.id,revoked);await env.TENANTS.get(env.TENANTS.idFromName(t.id)).configure(revoked);return json({revoked:true});}
  if(!Array.isArray(input.tenantIds)||!input.tenantIds.length||input.tenantIds.length>20||new Set(input.tenantIds).size!==input.tenantIds.length||input.tenantIds.some(id=>!validId(id)))return fail('INVALID_BATCH');
  for(const id of input.tenantIds){const allocation=await s.get('a:'+id);if(allocation&&!['FREE','TRIAL'].includes(allocation))return fail('ALLOCATION_CONFLICT',409);if(p.endsWith('/ready')&&!await s.get('p:'+id))return fail('ADDRESS_NOT_PREPARED',409);}
  for(const id of input.tenantIds){const old=await s.get('p:'+id);await s.put({['a:'+id]:'FREE',['p:'+id]:old?{...old,ready:old.ready||p.endsWith('/ready')}:{id,ready:false,used:false}});}
  return json({prepared:input.tenantIds.length,ready:p.endsWith('/ready')});
 }
 if(!validKey(input.deviceKey))return fail('INVALID_DEVICE');
 const deviceHash=await hash(input.deviceKey),existingId=await s.get('d:'+deviceHash),existing=existingId?await s.get('t:'+existingId):null;
 if(existingId&&!existing)return fail('CONNECTION_STATE_UNAVAILABLE',503);
 if(existing?.revoked)return fail('CONNECTION_REVOKED',403);
 let id=existingId,slot=null,allocation={};
 if(!id){
  // Only deployment-owned, HTTPS-verified names may enter the address pool.
  // No public caller supplies a domain or scans arbitrary hostnames.
  for(const prepared of (env.FREE_READY_TENANTS??'').split(',').filter(validId)){
   if(!await s.get('a:'+prepared)&&!await s.get('t:'+prepared))await s.put({['a:'+prepared]:'FREE',['p:'+prepared]:{id:prepared,ready:true,used:false}});
  }
  const day=Math.floor(Date.now()/86400000),globalKey='free-q:'+day,ipKey=globalKey+':'+await hash(env.ADMIN_TOKEN+':'+(req.headers.get('CF-Connecting-IP')??'unknown'));
  const count=await s.get(globalKey)??0,ipCount=await s.get(ipKey)??0;
  // Creation abuse bounds only; existing devices are never rate-limited by these counters.
  if(count>=Math.max(1,Number(env.FREE_DAILY_LIMIT)||100)||ipCount>=Math.max(1,Number(env.FREE_IP_DAILY_LIMIT)||10))return fail('FREE_LIMIT_REACHED',429);
  slot=[...(await s.list({prefix:'p:'})).values()].find(t=>t.ready&&!t.used);
  if(!slot)return fail('FREE_CAPACITY_REACHED',503);id=slot.id;
  allocation={['d:'+deviceHash]:id,['p:'+id]:{...slot,used:true},[globalKey]:count+1,[ipKey]:ipCount+1};
 }
 const token=await hostToken(env,id,input.deviceKey),t={...existing,id,origin:`https://ag-${id}.${env.ZONE_ROOT}`,expiresAt:FREE_EXPIRES_AT,kind:'FREE',tokenHash:await hash(token),revoked:false};
 // Durable mapping is committed before RPC; retry reuses the same isolated address.
 await s.put({...allocation,['t:'+id]:t});await env.TENANTS.get(env.TENANTS.idFromName(id)).configure(t);
 return json({tenantId:id,origin:t.origin,expiresAt:t.expiresAt,kind:'FREE',serverNow:Date.now(),hostToken:token});
}
