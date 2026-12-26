import {readFileSync as get,writeFileSync as put} from 'node:fs'
const read=path=>get(path,'utf8')
const code=['catalog','fleet','combat','cpu','draw','bay','modes','training','systems','app'].map(name=>read('src/'+name+'.mjs').replace(/^export /gm,'').replace(/^import .*$/gm,'')).join('\n;\n')
const art=Array.from({length:29},(_,i)=>i<6||i===12?null:'data:image/png;base64,'+get('art/'+i+'.png').toString('base64'))
put('Star_Skirmishers_1.11.html',read('shell.html').replace('//ART',()=>JSON.stringify(art)).replace('//PROGRAM',()=>code))
