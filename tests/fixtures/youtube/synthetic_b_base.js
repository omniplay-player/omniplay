// Synthetic test fixture for Y-JSC, written by hand. It is not a copy of any
// service file. Structure: no IIFE, function declarations, `n` reached through
// a variable alias, signature found from its decodeURIComponent call site.
// Top-level code sets flags and ends in an endless loop; it must never run.
__fx_top_ran=1;
function Wq(a){return a.split("")}
var Lm=["A",'x',"y"];
function Hn(a){var b=Wq(a);b.push(Lm[1]);b.unshift(Lm[0]);return b.join("")}
var nAlias=Hn;
function Yd(a,b){return a.slice(b)+a.slice(0,b)}
function Sg(s){return Yd(s,2).toUpperCase()}
function player(a,b){globalThis.__fx_player_ran=1;(b=a.get("n"))&&(b=nAlias(b),a.set("n",b));var c=a.get("s");c&&(c=Sg(decodeURIComponent(c)))}
var cfg={sts:19876};
if(cfg.sts){globalThis.__fx_b_ran=1}
player(new Map,null);
for(;;){}
