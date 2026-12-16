// Synthetic test fixture for Y-JSC, written by hand. It is not a copy of any
// service file. Structure: player IIFE, `n` function stored in an array,
// signature function with a helper object. Top-level code sets flags and must
// never run in the sandbox.
var _fx_player={};
__fx_top_ran=1;
(function(g){
var window=this;
globalThis.__fx_iife_ran=1;
var Kc="}{", ratio=10/2/1;
/* braces in comments: } { */
var Kz={
Rv:function(a){a.reverse()},
Sp:function(a,b){a.splice(0,b)},
Sw:function(a,b){var c=a[0];a[0]=a[b%a.length];a[b%a.length]=c}
};
var Qb=function(a){a=a.split("");Kz.Sw(a,3);Kz.Rv(a,0);Kz.Sp(a,2);Kz.Sw(a,5);return a.join("")};
var unrelated=function(){globalThis.__fx_unrelated_ran=1;for(;;){}};
var Tx=function(a){if(a===Kc)return"brace";a=a.replace(/[}{]/g,"");var b=a.split(""),c=[1,"abc",b,function(d,e){d.push(e)},null];c[3](b,`Z${c[1].length}`);b.reverse();return b.join("")};
var Npa=[Tx];
g.Ld=function(a){var b;(b=a.get("n"))&&(b=Npa[0](b),a.set("n",b))};
g.Cfg={signatureTimestamp:20114,label:'it\'s } here'};
unrelated();
throw Error("top level must not run");
})(_fx_player);
