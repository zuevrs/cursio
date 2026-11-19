(function(){var count=0,last='-',pending=false;
var send=function(){var b=document.body,r=document.documentElement,h=0;
try{if(b){var box=b.getBoundingClientRect();h=Math.ceil(box.bottom+(window.scrollY||0)+(parseFloat(getComputedStyle(b).marginBottom)||0));}
if(r&&r.scrollHeight>window.innerHeight){h=Math.max(h,r.scrollHeight);}}catch(e){}
try{window.webkit.messageHandlers.cursio.postMessage('b '+h+' '+count+' '+last);}catch(e){}};
document.addEventListener('securitypolicyviolation',function(e){count++;last=String(e.violatedDirective||'-').split(' ')[0].replace(/[^a-z-]/g,'').slice(0,32)||'-';},true);
var soon=function(){if(!pending){pending=true;setTimeout(function(){pending=false;send();},100);}};
try{new ResizeObserver(soon).observe(document.documentElement);}catch(e){}
document.addEventListener('DOMContentLoaded',soon);window.addEventListener('load',soon);
setInterval(send,500);send();
})();
