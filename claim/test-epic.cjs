const fs=require('fs'),vm=require('vm'),assert=require('node:assert/strict');
const code=fs.readFileSync(__dirname+'/claim.js','utf8');
let clicks=0;
function run(text,opts={},host='store.epicgames.com'){
 const req={title:'Bunnyhop',url:'https://store.epicgames.com/en-US/p/bunnyhop',started:true,submitted:false,platform:'Epic',allowFree:true,...opts};
 const item={isConnected:true,getClientRects:()=>[1],getAttribute:()=>null};
 const btn={...item,innerText:'Add to library',click:()=>clicks++};
 const body={...item,innerText:text,querySelectorAll:()=>[btn]};
 return vm.runInNewContext(code.replace('/*REQUEST*/',JSON.stringify(req)),{URL,location:{href:'https://'+host+'/purchase/'},document:{body}});
}
const sample='Checkout\nBunnyhop\n$0.00\nThis is free. Add it to your library to get started.\nAdd to library';
assert.equal(run(sample),'submitted');
for(const bad of [sample.replace('$0.00','$0.99'),sample.replace('Bunnyhop','Bunnyhop DLC'),sample+'\nTotal $4.99',sample.replace('$0.00','')])assert.equal(run(bad),'waiting');
assert.equal(run(sample,{submitted:true}),'waiting');
assert.equal(run(sample,{allowFree:false}),'waiting');
assert.equal(run(sample,{},'example.org'),'waiting');
assert.equal(run('Is Epic Games Launcher installed?\nNo, get launcher'),'recheck');
assert.equal(clicks,1);
