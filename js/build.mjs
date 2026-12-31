import {readdirSync,readFileSync as get,writeFileSync as put} from 'node:fs'
import {createHash} from 'node:crypto'
import {build} from 'esbuild'
const read=path=>get(path,'utf8')
// The browser and the server play the same rules, so they must have the same copy of them. Both know this version of
// those files, and the server refuses players who have another one.
const shared=['catalog','fleet','combat','protocol'].map(name=>read('src/'+name+'.mjs').replace(/\r\n/g,'\n')).join('\n')
const version=createHash('sha256').update(shared).digest().readUInt32LE()
put('src/version.mjs','// Written by build.mjs. Commit it together with the rules, because the server module reads it too.\nexport const version='+version+'\n')
// Online play connects here. The main server is the default.
const server={uri:process.env.SS_SERVER||'wss://maincloud.spacetimedb.com',database:process.env.SS_DATABASE||'star-skirmishers'}
const net=await build({entryPoints:['net/server.mjs'],bundle:true,minify:true,write:false,format:'iife',globalName:'spacetime',platform:'browser',target:'es2022',legalComments:'none'})
const network=net.outputFiles[0].text.replace(/<\/script/gi,'<\\/script')+'\nconst onlineServer='+JSON.stringify(server)
const code=[network,...['catalog','protocol','version','fleet','combat','cpu','draw','bay','modes','training','systems','feedback','online','app'].map(name=>read('src/'+name+'.mjs').replace(/^export /gm,'').replace(/^import .*$/gm,''))].join('\n;\n')
const art=Array.from({length:43},(_,i)=>i<6||i===12?null:'data:image/png;base64,'+get('art/'+i+'.png').toString('base64'))
const sounds=Object.fromEntries(readdirSync('sound').map(name=>[name.replace('.wav',''),get('sound/'+name).toString('base64')]))
// Reports and debug logs say which copy of the game they are from.
const program='const build='+JSON.stringify(createHash('sha256').update(code).digest('hex').slice(0,8))+'\n'+code
put('Star_Skirmishers_1.13.html',read('shell.html').replace('//ART',()=>JSON.stringify(art)).replace('//SOUND',()=>JSON.stringify(sounds)).replace('//PROGRAM',()=>program))
