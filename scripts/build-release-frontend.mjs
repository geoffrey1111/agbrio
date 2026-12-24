import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {build,loadConfigFromFile} from 'vite';
const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..');
const version=process.argv[2];
if(!/^\d+\.\d+\.\d+-rc\.\d+$/.test(version??''))throw Error('RELEASE_VERSION_REQUIRED');
process.env.VITE_AGBRIO_APP_VERSION=version;
const {config}=await loadConfigFromFile({command:'build',mode:'production'},path.join(root,'vite.config.ts'),undefined,undefined,undefined,'runner');
await build({...config,root,configFile:false,cacheDir:path.join(root,'.build-tmp/vite-cache'),build:{...config.build,outDir:path.join(root,'.build-tmp/frontend'),emptyOutDir:false}});
