const fs=require('fs'),vm=require('vm'),assert=require('node:assert/strict');
const code=fs.readFileSync(__dirname+'/claim.js','utf8');
const request={platform:'Steam',title:'DLC · Example Express',url:'https://store.steampowered.com/app/123/'};
function run(text, path='/app/123/Example_Express/?l=english',hidden=false){
 const banner={innerText:text,getClientRects:()=>hidden?[]:[1],getAttribute:()=>null,closest:()=>null};
 const document={title:'Example Express on Steam',querySelectorAll:sel=>sel.includes('.game_area_already_owned')?[banner]:[]};
 return vm.runInNewContext(code.replace('/*REQUEST*/',JSON.stringify(request)),{URL,location:{href:new URL(path,request.url).href},document});
}
const owned='IN LIBRARY\nExample Express is already in your Steam library';
assert.equal(run(owned),'owned');
assert.equal(run(owned,'/app/123/'),'owned');
assert.equal(run(owned,'/app/1234/'),'waiting');
assert.equal(run(owned,undefined,true),'waiting');
assert.equal(run(owned.replace('Example Express','Another Game')),'waiting');
assert.equal(run('Add to library'),'waiting');

assert.equal(run('IN LIBRARY\nAlready in your Steam library.'),'owned');
function trySteam(action,price='$0.00',label='Get Example Express',duplicate=false) {
 let sent=0;
 const text=innerText=>({innerText,getClientRects:()=>[1],getAttribute:()=>null});
 const panel={...text('Free to keep'),
  querySelector:s=>text(s==='h1,h2'?label:s==='.discount_pct'?'-100%':price),
  querySelectorAll:s=>s==='form'?[form]:[text('Add to Account')]};
 const form={getAttribute:k=>({name:'add_to_cart_22',method:'post',action})[k],
  querySelector:()=>({value:'22'}),closest:()=>panel};
 const document={title:'Example Express on Steam',querySelectorAll:s=>s.startsWith('form')?(duplicate?[form,form]:[form]):[]};
 const result=vm.runInNewContext(code.replace('/*REQUEST*/',JSON.stringify(request)),{URL,document,location:{href:request.url},
   HTMLFormElement:{prototype:{submit(){sent++;}}}});
 return [result,sent];
}
assert.deepEqual(trySteam('/freelicense/'),['submitted',1]);
for(const args of [['/cart/'],['https://example.org/freelicense/'],['/freelicense/','$1.99'],['/freelicense/','Free','Other Game'],['/freelicense/','Free',undefined,true]]){
 assert.deepEqual(trySteam(...args),['waiting',0]);
}
