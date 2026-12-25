// Synthetic test fixture for Y-JSC-EJS, written by hand. It is not a copy of any
// service file. Same shape as synthetic_a_base.js. The functions loop forever
// or allocate without end for the inputs "loop" and "alloc", to test the time
// and memory limits.
var _fx_player={};
(function(g){
var window=this;
var Grow=function(){var k=[];for(;;)k.push(new Array(100000).fill(0))};
var Qs=function(a){if(a==="loop")for(;;){}if(a==="alloc")Grow();return a.split("").reverse().join("")};
var Nn=function(a){if(a==="loop")while(1){}if(a==="alloc")Grow();return a+"-"};
var Uq=function(h){this.h=h;this.q={}};
Uq.prototype.set=function(k,v){this.q[k]=v};
Uq.prototype.get=function(k){return this.q[k]};
Uq.prototype.run=function(){
var n=this.q.n,s=this.q.s;
if(n!==undefined)this.q.n=Nn(n);
if(s!==undefined)this.q.s=encodeURIComponent(Qs(decodeURIComponent(s)))};
Uq.prototype.mark=function(a,b){this.f=a+b};
var Mk=function(a,b,c){var u=new Uq(a);if(c!==undefined)u.set(b,c);u.mark("alr","yes");return u};
})(_fx_player);
