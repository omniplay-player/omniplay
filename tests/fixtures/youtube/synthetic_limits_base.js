// Synthetic test fixture for Y-JSC, written by hand. It is not a copy of any
// service file. The functions loop forever or allocate without end for the
// inputs "loop" and "alloc", to test the time and memory limits.
var Kz={R:function(a){a.reverse()}};
var Grow=function(){var k=[];for(;;)k.push(new Array(100000).fill(0))};
var Qs=function(a){a=a.split("");if(a.join("")==="loop")for(;;){}if(a.join("")==="alloc")Grow();Kz.R(a);return a.join("")};
var Nn=function(a){if(a==="loop")while(1){}if(a==="alloc")Grow();return a+"!"};
var Na=[Nn];
function p(a,b){(b=a.get("n"))&&(b=Na[0](b))}
