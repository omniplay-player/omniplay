// Synthetic test fixture for Y-JSC-EJS, written by hand. It is not a copy of any
// service file. It has the shape that the yt-dlp/ejs solver looks for (player
// IIFE, URL class with a prototype method, a function that calls
// `x.m("alr","yes")`), and like the real player it keeps every string in one
// global table and reads it with an index that is computed at run time (XOR).
// A solver that copies only the functions has no table and fails.
var _fx_player={};
(function(g){
var window=this;
var T="set;get;n;s;split;join;reverse;length;push;Z;replace;q;brace;splice;run;mark;xx;yy".split(";"),Kx=T.length^21;
var Kc="}{";
var Kz={
Rv:function(a){a.reverse()},
Sp:function(a,b){a.splice(0,b)},
Sw:function(a,b){var c=a[0];a[0]=a[b%a.length];a[b%a.length]=c}
};
var Qb=function(a){a={}[0]===undefined?a[T[3^Kx]](""):a;Kz.Sw(a,3);Kz.Rv(a,0);Kz.Sp(a,2);Kz.Sw(a,5);return a[T[2^Kx]]("")};
var Tx=function(a){if(a===Kc)return T[11^Kx];a=a[T[13^Kx]](/[}{]/g,"");var b=a[T[3^Kx]](""),c=[1,"abc",b,function(d,e){d[T[15^Kx]](e)},null];c[3](b,T[14^Kx]+a.length);b[T[1^Kx]]();return b[T[2^Kx]]("")};
var Uq=function(h){this.h=h;this[T[12^Kx]]={}};
Uq.prototype[T[7^Kx]]=function(k,v){this[T[12^Kx]][k]=v};
Uq.prototype[T[6^Kx]]=function(k){return this[T[12^Kx]][k]};
Uq.prototype[T[9^Kx]]=function(){
var q=this[T[12^Kx]],n=q[T[5^Kx]],s=q[T[4^Kx]];
if(n!==undefined)q[T[5^Kx]]=Tx(n);
if(s!==undefined)q[T[4^Kx]]=encodeURIComponent(Qb(decodeURIComponent(s)))};
Uq.prototype[T[8^Kx]]=function(a,b){this.f=a+b};
var Mk=function(a,b,c){var u=new Uq(a);if(c!==undefined)u[T[7^Kx]](b,c);u[T[8^Kx]]("alr","yes");return u};
g.Cfg={signatureTimestamp:20114,label:'it\'s } here'};
})(_fx_player);
